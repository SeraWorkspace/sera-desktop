use crate::store::{date, Column};

use super::aggregate::{Bucket, Measure, Source};
use super::pivot::{self, Codes, Grid};
use super::{stride, Aggregate, Request, Series, ShapeError, Shaped, Shaper};

pub const BUDGET: usize = 1_500;

fn label(x: f64, column: &Column) -> String {
    if let Some(precision) = column.precision() {
        return date::format(x, precision);
    }
    match x.fract() == 0.0 && x.abs() < 1e15 {
        true => format!("{}", x as i64),
        false => format!("{}", (x * 1e4).round() / 1e4),
    }
}

fn merge(points: &[(f64, f64, f64)], measure: Measure) -> Vec<(f64, f64)> {
    let need = measure.need();
    let total = points.iter().map(|p| p.1).sum();
    points
        .chunk_by(|a, b| a.0 == b.0)
        .map(|run| {
            let mut bucket = Bucket::default();
            run.iter().for_each(|p| bucket.record(Some(p.1), p.2, need));
            (run[0].0, measure.fold(&mut bucket, total).unwrap_or(0.0))
        })
        .collect()
}

fn budget(request: &Request<'_>) -> usize {
    match request.budget {
        0 => BUDGET,
        budget => budget,
    }
}

fn grouped(
    request: &Request<'_>,
    x: &Column,
    y: &Column,
    group: &Column,
) -> Result<Shaped, ShapeError> {
    let measure = Aggregate::find(request.aggregate);
    let source = Source::new(Some(y), request.optional("weight"), measure);
    let xs = x.ordinals().unwrap_or_default();
    let columns = Codes::of(group);
    let names = columns.names();
    let kept = pivot::top(&columns.counts(), pivot::GROUPS);
    let at = pivot::index(&kept, names.len());
    let rows: Vec<(f64, usize, usize)> = (0..xs.len())
        .filter(|r| x.validity().get(*r) && y.validity().get(*r))
        .filter_map(|r| columns.code(r).and_then(|c| at[c]).map(|g| (xs[r], g, r)))
        .collect();
    let mut domain: Vec<f64> = rows.iter().map(|r| r.0).collect();
    domain.sort_by(f64::total_cmp);
    domain.dedup();
    let starts: Vec<f64> = domain
        .iter()
        .step_by(stride(domain.len(), budget(request)))
        .copied()
        .collect();
    let mut grid = Grid::new(starts.len(), kept.len(), measure);
    let at = |x: &f64| starts.partition_point(|s| s <= x) - 1;
    match (measure.need().plain(), y.numbers()) {
        (true, Some(ys)) => rows
            .iter()
            .for_each(|(x, g, r)| grid.tally(at(x), *g, Some(ys[*r]))),
        _ => rows
            .iter()
            .for_each(|(x, g, r)| grid.add(at(x), *g, source.value(*r), source.weight(*r))),
    }
    pivot::shaped(
        starts.iter().map(|start| label(*start, x)).collect(),
        kept.iter().map(|c| names[*c].clone()).collect(),
        grid.series(pivot::carried),
    )
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let (x, y) = (request.ordinals("x")?, request.numbers("y")?);
    if let Some(group) = request.optional("group") {
        return grouped(request, x, y, group);
    }
    let measure = Aggregate::find(request.aggregate);
    let source = Source::new(Some(y), request.optional("weight"), measure);
    let (xs, ys) = (
        x.ordinals().unwrap_or_default(),
        y.numbers().unwrap_or_default(),
    );
    let mut points: Vec<(f64, f64, f64)> = (0..xs.len())
        .filter(|r| x.validity().get(*r) && y.validity().get(*r))
        .map(|r| (xs[r], ys[r], source.weight(r)))
        .collect();
    if points.windows(2).any(|w| w[0].0 > w[1].0) {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let repeated = points.windows(2).any(|w| w[0].0 == w[1].0);
    let points: Vec<(f64, f64)> = match repeated || !measure.keeps_single_values() {
        true => merge(&points, measure),
        false => points.iter().map(|p| (p.0, p.1)).collect(),
    };
    let reduced = request.detail.reduce(&points, budget(request));
    Ok(vec![
        (
            "labels".into(),
            Series::Labels(reduced.iter().map(|p| label(p.0, x)).collect()),
        ),
        (
            "values".into(),
            Series::Numbers(reduced.iter().map(|p| p.1).collect()),
        ),
    ])
}

inventory::submit! { Shaper("series", shape) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn dates_on_x_are_sorted_by_time_and_labelled_as_dates() {
        let mut builder = TableBuilder::new(["day", "v"]);
        [
            ["2024-03-02", "2"],
            ["2024-02-29", "1"],
            ["2024-03-10", "3"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let request = Request {
            table: &table,
            bindings: vec![("x", "day"), ("y", "v")],
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        assert_eq!(
            shaped[0].1,
            Series::Labels(vec![
                "2024-02-29".into(),
                "2024-03-02".into(),
                "2024-03-10".into()
            ])
        );
        assert_eq!(shaped[1].1, Series::Numbers(vec![1.0, 2.0, 3.0]));
    }

    #[test]
    fn repeated_x_values_are_folded_with_the_aggregate() {
        let mut builder = TableBuilder::new(["month", "v"]);
        [
            ["2025-02", "4"],
            ["2025-01", "1"],
            ["2025-01", "3"],
            ["2025-02", "6"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let shaped = |aggregate| {
            shape(&Request {
                table: &table,
                bindings: vec![("x", "month"), ("y", "v")],
                aggregate,
                budget: 0,
                detail: Default::default(),
            })
            .unwrap()
        };
        assert_eq!(shaped("sum")[1].1, Series::Numbers(vec![4.0, 10.0]));
        assert_eq!(shaped("mean")[1].1, Series::Numbers(vec![2.0, 5.0]));
        assert_eq!(
            shaped("sum")[0].1,
            Series::Labels(vec!["2025-01".into(), "2025-02".into()])
        );
    }

    #[test]
    fn sorts_by_x_skips_nulls_and_formats_labels() {
        let mut builder = TableBuilder::new(["t", "v"]);
        [["3", "30"], ["1", "10"], ["2", ""], ["1.5", "15"]]
            .iter()
            .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let request = Request {
            table: &table,
            bindings: vec![("x", "t"), ("y", "v")],
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        assert_eq!(
            shaped[0].1,
            Series::Labels(vec!["1".into(), "1.5".into(), "3".into()])
        );
        assert_eq!(shaped[1].1, Series::Numbers(vec![10.0, 15.0, 30.0]));
    }

    #[test]
    fn pivots_lines_by_group_and_carries_gaps() {
        let mut builder = TableBuilder::new(["a", "b", "c"]);
        builder.push_row(["1".to_string(), "a".to_string(), "10".to_string()]);
        builder.push_row(["2".to_string(), "a".to_string(), "20".to_string()]);
        builder.push_row(["1".to_string(), "b".to_string(), "5".to_string()]);
        builder.push_row(["3".to_string(), "b".to_string(), "7".to_string()]);
        let table = builder.finish();
        let request = Request {
            table: &table,
            bindings: vec![("x", "a"), ("y", "c"), ("group", "b")],
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        assert_eq!(
            shaped[0].1,
            Series::Labels(vec!["1".into(), "2".into(), "3".into()])
        );
        assert_eq!(
            shaped[1].1,
            Series::Matrix(vec![vec![10.0, 20.0, 20.0], vec![5.0, 5.0, 7.0]])
        );
    }
}
