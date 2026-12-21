use crate::store::{date, Column};

use super::{Aggregate, Request, Series, ShapeError, Shaped, Shaper};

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

fn merge(points: &[(f64, f64)], aggregate: &Aggregate) -> Vec<(f64, f64)> {
    points
        .chunk_by(|a, b| a.0 == b.0)
        .map(|run| {
            let sum = run.iter().map(|p| p.1).sum();
            (run[0].0, aggregate.fold(sum, run.len()))
        })
        .collect()
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let (x, y) = (request.ordinals("x")?, request.numbers("y")?);
    let (xs, ys) = (
        x.ordinals().unwrap_or_default(),
        y.numbers().unwrap_or_default(),
    );
    let mut points: Vec<(f64, f64)> = (0..xs.len())
        .filter(|r| x.validity().get(*r) && y.validity().get(*r))
        .map(|r| (xs[r], ys[r]))
        .collect();
    if points.windows(2).any(|w| w[0].0 > w[1].0) {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    if points.windows(2).any(|w| w[0].0 == w[1].0) {
        points = merge(&points, Aggregate::find(request.aggregate));
    }
    let budget = if request.budget == 0 {
        BUDGET
    } else {
        request.budget
    };
    let reduced = request.detail.reduce(&points, budget);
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
}
