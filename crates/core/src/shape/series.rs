use crate::store::{date, Column};

use super::aggregate::{Bucket, Measure, Source};
use super::pivot::{self, Codes, Grid};
use super::{
    absent, present, stride, Aggregate, Periods, Request, Series, ShapeError, Shaped, Shaper,
};

pub const BUDGET: usize = 1_500;

fn named(x: f64, column: &Column, periods: Option<Periods>) -> String {
    match periods {
        Some(periods) => periods.label(x),
        None => label(x, column),
    }
}

fn keyed(x: &Column, periods: Option<Periods>) -> Vec<f64> {
    let moments = x.ordinals().unwrap_or_default();
    match periods {
        Some(periods) => periods.keys(moments),
        None => moments.to_vec(),
    }
}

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
    let periods = Periods::of(&request.calendar, x);
    let xs = keyed(x, periods);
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
    let starts: Vec<f64> = match (periods, domain.first(), domain.last()) {
        (Some(periods), Some(first), Some(last)) if periods.2 => periods.span(*first, *last),
        (Some(_), _, _) => domain,
        (None, _, _) => domain
            .iter()
            .step_by(stride(domain.len(), budget(request)))
            .copied()
            .collect(),
    };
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
    let zero = periods.is_some_and(|p| p.2);
    let mut series = match zero {
        true => grid.series(pivot::zeros),
        false => grid.series(absent),
    };
    let mut shown = starts;
    if let Some(calculation) = request.calculation() {
        let dated = x.precision().is_some();
        let (at, computed) =
            calculation.grid(&shown, series, periods, request.quick.span, dated)?;
        shown = at.iter().map(|i| shown[*i]).collect();
        series = computed;
    }
    let fill: fn(&[Option<f64>]) -> Vec<f64> = match zero {
        true => pivot::zeros,
        false => pivot::carried,
    };
    pivot::shaped(
        shown
            .iter()
            .map(|start| named(*start, x, periods))
            .collect(),
        kept.iter().map(|c| names[*c].clone()).collect(),
        series.iter().map(|values| fill(&present(values))).collect(),
    )
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let (x, y) = (request.ordinals("x")?, request.numbers("y")?);
    if let Some(group) = request.optional("group") {
        return grouped(request, x, y, group);
    }
    let measure = Aggregate::find(request.aggregate);
    let source = Source::new(Some(y), request.optional("weight"), measure);
    let periods = Periods::of(&request.calendar, x);
    let (xs, ys) = (keyed(x, periods), y.numbers().unwrap_or_default());
    let mut points: Vec<(f64, f64, f64)> = (0..xs.len())
        .filter(|r| x.validity().get(*r) && y.validity().get(*r))
        .map(|r| (xs[r], ys[r], source.weight(r)))
        .collect();
    if points.windows(2).any(|w| w[0].0 > w[1].0) {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let repeated = points.windows(2).any(|w| w[0].0 == w[1].0);
    let mut points: Vec<(f64, f64)> = match repeated || !measure.keeps_single_values() {
        true => merge(&points, measure),
        false => points.iter().map(|p| (p.0, p.1)).collect(),
    };
    if let Some(periods) = periods {
        points = periods.fill(points);
    }
    if let Some(calculation) = request.calculation() {
        let dated = x.precision().is_some();
        points = calculation.points(points, periods, request.quick.span, dated)?;
    }
    let reduced = request.detail.reduce(&points, budget(request));
    Ok(vec![
        (
            "labels".into(),
            Series::Labels(reduced.iter().map(|p| named(p.0, x, periods)).collect()),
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
            calendar: Default::default(),
            quick: Default::default(),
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
                calendar: Default::default(),
                quick: Default::default(),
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
            calendar: Default::default(),
            quick: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        assert_eq!(
            shaped[0].1,
            Series::Labels(vec!["1".into(), "1.5".into(), "3".into()])
        );
        assert_eq!(shaped[1].1, Series::Numbers(vec![10.0, 15.0, 30.0]));
    }

    fn daily(days: i64) -> crate::store::Table {
        let mut builder = TableBuilder::new(["day", "sales", "shop"]);
        let start = crate::store::date::days_from_civil(2023, 1, 1);
        (0..days).for_each(|i| {
            let (y, m, d) = crate::store::date::civil_from_days(start + i);
            builder.push_row([
                format!("{y:04}-{m:02}-{d:02}"),
                ((i * 37) % 101).to_string(),
                ["a", "b"][i as usize % 2].to_string(),
            ]);
        });
        builder.finish()
    }

    fn by_month(table: &crate::store::Table, grain: &str, zero: bool, group: bool) -> Shaped {
        calculated(table, grain, zero, group, Default::default())
    }

    fn calculated(
        table: &crate::store::Table,
        grain: &str,
        zero: bool,
        group: bool,
        quick: crate::shape::Quick<'_>,
    ) -> Shaped {
        let mut bindings = vec![("x", "day"), ("y", "sales")];
        if group {
            bindings.push(("group", "shop"));
        }
        shape(&Request {
            table,
            bindings,
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
            calendar: crate::shape::Calendar {
                grain,
                fiscal: 1,
                zero,
            },
            quick,
        })
        .unwrap()
    }

    #[test]
    fn daily_rows_over_two_years_give_calendar_months() {
        let table = daily(731);
        let shaped = by_month(&table, "month", false, false);
        let Series::Labels(labels) = &shaped[0].1 else {
            panic!()
        };
        assert_eq!(labels.len(), 24);
        assert_eq!(
            (labels[0].as_str(), labels[23].as_str()),
            ("2023-01", "2024-12")
        );
        let Series::Numbers(sums) = &shaped[1].1 else {
            panic!()
        };
        let expected: Vec<f64> = labels
            .iter()
            .map(|month| {
                (0..731i64)
                    .filter(|i| {
                        let start = crate::store::date::days_from_civil(2023, 1, 1);
                        let (y, m, _) = crate::store::date::civil_from_days(start + i);
                        format!("{y:04}-{m:02}") == *month
                    })
                    .map(|i| ((i * 37) % 101) as f64)
                    .sum()
            })
            .collect();
        assert_eq!(*sums, expected);
        assert_eq!(sums[0], 1_550.0);
        let quarters = by_month(&table, "quarter", false, true);
        assert_eq!(
            quarters[0].1,
            Series::Labels(
                ["Q1", "Q2", "Q3", "Q4", "Q1", "Q2", "Q3", "Q4"]
                    .iter()
                    .zip([2023, 2023, 2023, 2023, 2024, 2024, 2024, 2024])
                    .map(|(q, y)| format!("{q} {y}"))
                    .collect()
            )
        );
    }

    #[test]
    fn monthly_sales_compare_with_last_year_and_roll() {
        let table = daily(731);
        let months = by_month(&table, "month", false, false);
        let Series::Numbers(sums) = &months[1].1 else {
            panic!()
        };
        let quick = |id, span| crate::shape::Quick { id, span };
        let yoy = calculated(&table, "month", false, false, quick("yoy", 1));
        assert_eq!(
            yoy[0].1,
            Series::Labels((1..=12).map(|m| format!("2024-{m:02}")).collect())
        );
        let Series::Numbers(changes) = &yoy[1].1 else {
            panic!()
        };
        let expected: Vec<f64> = (0..12).map(|m| sums[m + 12] / sums[m] - 1.0).collect();
        assert_eq!(*changes, expected);
        let rolled = calculated(&table, "month", false, false, quick("rolling_mean", 3));
        let Series::Numbers(means) = &rolled[1].1 else {
            panic!()
        };
        assert_eq!(means.len(), 22);
        assert_eq!(means[0], (sums[0] + sums[1] + sums[2]) / 3.0);
        let running = calculated(&table, "quarter", false, true, quick("running_total", 1));
        let Series::Matrix(lines) = &running[1].1 else {
            panic!()
        };
        assert_eq!(lines.len(), 2);
        let total: f64 = (0..731i64).map(|i| ((i * 37) % 101) as f64).sum();
        assert_eq!(lines[0][7] + lines[1][7], total);
    }

    #[test]
    fn month_over_month_leaves_a_gap_after_a_missing_month() {
        let mut builder = TableBuilder::new(["day", "sales"]);
        [
            ["2025-01-10", "10"],
            ["2025-02-03", "20"],
            ["2025-04-02", "40"],
            ["2025-05-09", "10"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let quick = crate::shape::Quick {
            id: "change",
            span: 1,
        };
        let gaps = calculated(&table, "month", false, false, quick);
        assert_eq!(
            gaps[0].1,
            Series::Labels(vec!["2025-02".into(), "2025-05".into()])
        );
        assert_eq!(gaps[1].1, Series::Numbers(vec![1.0, -0.75]));
        let zeros = calculated(&table, "month", true, false, quick);
        assert_eq!(zeros[1].1, Series::Numbers(vec![1.0, -1.0, -0.75]));
    }

    #[test]
    fn missing_periods_show_as_zero_when_asked() {
        let mut builder = TableBuilder::new(["day", "sales"]);
        [["2025-01-10", "3"], ["2025-04-02", "5"]]
            .iter()
            .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        assert_eq!(
            by_month(&table, "month", true, false)[1].1,
            Series::Numbers(vec![3.0, 0.0, 0.0, 5.0])
        );
        assert_eq!(
            by_month(&table, "month", false, false)[1].1,
            Series::Numbers(vec![3.0, 5.0])
        );
        assert_eq!(
            by_month(&table, "", true, false)[0].1,
            Series::Labels(vec!["2025-01-10".into(), "2025-04-02".into()])
        );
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
            calendar: Default::default(),
            quick: Default::default(),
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
