use std::cmp::Ordering;

use crate::store::{Column, Kind};

use super::aggregate::{Bucket, Measure, Need, Source};
use super::pivot::{self, Codes, Grid};
use super::{absent, present, Aggregate, Periods, Request, Series, ShapeError, Shaped, Shaper};

pub const LIMIT: usize = 24;
const PARALLEL_ROWS: usize = 1 << 18;
const PARALLEL_WIDTH: usize = 1 << 16;

struct Groups(Vec<Bucket>);

impl Groups {
    fn new(width: usize) -> Self {
        Self(vec![Bucket::default(); width])
    }

    fn fill(
        mut self,
        codes: &[u32],
        labels: &Column,
        source: &Source<'_>,
        need: Need,
        offset: usize,
    ) -> Self {
        let present = labels.validity();
        let buckets = &mut self.0;
        match (need.plain(), source.numbers()) {
            (true, Some((numbers, valid))) => {
                for (i, code) in codes.iter().enumerate() {
                    let row = offset + i;
                    if present.get(row) {
                        buckets[*code as usize].tally(valid.get(row).then(|| numbers[row]));
                    }
                }
                return self;
            }
            (true, None) if !source.bound() => {
                for (i, code) in codes.iter().enumerate() {
                    if present.get(offset + i) {
                        buckets[*code as usize].tally(None);
                    }
                }
                return self;
            }
            _ => {}
        }
        for (i, code) in codes.iter().enumerate() {
            let row = offset + i;
            if present.get(row) {
                self.0[*code as usize].record(source.value(row), source.weight(row), need);
            }
        }
        self
    }

    fn merge(self, other: Groups) -> Self {
        Self(
            self.0
                .into_iter()
                .zip(other.0)
                .map(|(a, b)| a.merge(b))
                .collect(),
        )
    }
}

fn groups(labels: &Column, source: &Source<'_>, measure: Measure) -> Result<Groups, ShapeError> {
    let Column::Text(codes, dictionary, _) = labels else {
        return Err(ShapeError("labels needs a text column".into()));
    };
    let width = dictionary.len();
    let minimum = match width > PARALLEL_WIDTH {
        true => usize::MAX,
        false => PARALLEL_ROWS,
    };
    Ok(
        crate::pool::map(&crate::pool::split(codes, minimum), |(start, part)| {
            Groups::new(width).fill(part, labels, source, measure.need(), *start)
        })
        .into_iter()
        .reduce(Groups::merge)
        .unwrap_or_else(|| Groups::new(width)),
    )
}

fn keyed(rows: &[usize], starts: &[f64]) -> Vec<f64> {
    rows.iter()
        .enumerate()
        .map(|(at, row)| match starts.is_empty() {
            true => at as f64,
            false => starts[*row],
        })
        .collect()
}

fn grouped(
    request: &Request<'_>,
    labels: &Column,
    group: &Column,
    source: &Source<'_>,
    measure: Measure,
) -> Result<Shaped, ShapeError> {
    let periods = Periods::of(&request.calendar, request.column("labels")?);
    let starts = periods
        .map(|p| p.present(request.column("labels").expect("labels are bound")))
        .unwrap_or_default();
    let (rows, columns) = (Codes::of(labels), Codes::of(group));
    let (row_names, column_names) = (rows.names(), columns.names());
    let kept_rows = pivot::top(&rows.counts(), LIMIT);
    let kept_columns = pivot::top(&columns.counts(), pivot::GROUPS);
    let row_at = pivot::index(&kept_rows, row_names.len());
    let column_at = pivot::index(&kept_columns, column_names.len());
    let mut grid = Grid::new(kept_rows.len(), kept_columns.len(), measure);
    match (measure.need().plain(), source.numbers()) {
        (true, Some((numbers, valid))) => (0..labels.len()).for_each(|row| {
            let at = rows.code(row).and_then(|c| row_at[c]);
            let of = columns.code(row).and_then(|c| column_at[c]);
            if let (Some(at), Some(of)) = (at, of) {
                grid.tally(at, of, valid.get(row).then(|| numbers[row]));
            }
        }),
        _ => (0..labels.len()).for_each(|row| {
            let at = rows.code(row).and_then(|c| row_at[c]);
            let of = columns.code(row).and_then(|c| column_at[c]);
            if let (Some(at), Some(of)) = (at, of) {
                grid.add(at, of, source.value(row), source.weight(row));
            }
        }),
    }
    let (shown, series) = match request.calculation() {
        Some(calculation) => {
            let keys = keyed(&kept_rows, &starts);
            let (at, computed) = calculation.grid(
                &keys,
                grid.series(absent),
                periods,
                request.quick.span,
                periods.is_some(),
            )?;
            (at.iter().map(|i| kept_rows[*i]).collect(), computed)
        }
        None => (kept_rows, grid.series(absent)),
    };
    pivot::shaped(
        shown.iter().map(|r| row_names[*r].clone()).collect(),
        kept_columns
            .iter()
            .map(|c| column_names[*c].clone())
            .collect(),
        series
            .iter()
            .map(|values| pivot::zeros(&present(values)))
            .collect(),
    )
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let column = request.column("labels")?;
    let periods = Periods::of(&request.calendar, column);
    let text = match periods {
        Some(periods) => periods.column(column),
        None => column.precision().map(|_| column.cast(Kind::Categorical)),
    };
    let zero = periods.is_some_and(|p| p.2);
    let labels = text.as_ref().unwrap_or(column);
    let wanted = Aggregate::find(request.aggregate);
    let values = request.optional("values");
    let probe = Source::new(values, None, wanted);
    let measure = match probe.bound() {
        true => wanted,
        false => Aggregate::find("count"),
    };
    let source = Source::new(
        values.filter(|_| probe.bound()),
        request.optional("weight"),
        measure,
    );
    if let Some(group) = request.optional("group") {
        return grouped(request, labels, group, &source, measure);
    }
    let Groups(buckets) = groups(labels, &source, measure)?;
    let total = Measure::total(&buckets);
    let dictionary = labels.dictionary().expect("labels were checked to be text");
    let starts = periods.map(|p| p.present(column)).unwrap_or_default();
    let mut rows: Vec<(String, Bucket, f64, usize)> = dictionary
        .values()
        .zip(buckets)
        .enumerate()
        .filter(|(_, (_, bucket))| zero || bucket.rows() > 0)
        .map(|(at, (label, mut bucket))| {
            let value = measure.fold(&mut bucket, total).unwrap_or(0.0);
            (label.to_owned(), bucket, value, at)
        })
        .collect();
    if rows.len() > LIMIT && periods.is_none() {
        rows.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(Ordering::Equal));
        let rest = rows.split_off(LIMIT - 1);
        let count = rest.len();
        let mut other = rest
            .into_iter()
            .map(|r| r.1)
            .fold(Bucket::default(), Bucket::merge);
        let value = measure.fold(&mut other, total).unwrap_or(0.0);
        rows.push((format!("Other ({count})"), other, value, 0));
    }
    if let Some(calculation) = request.calculation() {
        let at: Vec<usize> = rows.iter().map(|r| r.3).collect();
        let keys = keyed(&at, &starts);
        let values: Vec<Option<f64>> = rows.iter().map(|r| Some(r.2)).collect();
        let computed = calculation.over(
            &keys,
            &values,
            periods,
            request.quick.span,
            periods.is_some(),
        )?;
        rows = rows
            .into_iter()
            .zip(computed)
            .filter_map(|(row, value)| value.map(|v| (row.0, row.1, v, row.3)))
            .collect();
    }
    Ok(vec![
        (
            "labels".into(),
            Series::Labels(rows.iter().map(|r| r.0.clone()).collect()),
        ),
        (
            "values".into(),
            Series::Numbers(rows.iter().map(|r| r.2).collect()),
        ),
    ])
}

inventory::submit! { Shaper("category", shape) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Table, TableBuilder};

    fn table(rows: usize, groups: usize) -> Table {
        let mut builder = TableBuilder::new(["group", "value"]);
        (0..rows).for_each(|i| {
            let value = if i % 10 == 9 {
                String::new()
            } else {
                (i % 7).to_string()
            };
            builder.push_row([format!("g{}", i % groups), value]);
        });
        builder.finish()
    }

    fn run(table: &Table, aggregate: &str, values: &str) -> Shaped {
        let request = Request {
            table,
            bindings: vec![("labels", "group"), ("values", values)],
            aggregate,
            budget: 0,
            detail: Default::default(),
            calendar: Default::default(),
            quick: Default::default(),
        };
        shape(&request).unwrap()
    }

    #[test]
    fn parallel_and_serial_grouping_agree() {
        let big = table(PARALLEL_ROWS * 3 + 17, 5);
        let numbers = big.column("value").unwrap().numbers().unwrap();
        let validity = big.column("value").unwrap().validity();
        let expected: f64 = (0..numbers.len())
            .filter(|r| r % 5 == 0 && validity.get(*r))
            .map(|r| numbers[r])
            .sum();
        let shaped = run(&big, "sum", "value");
        assert_eq!(
            shaped[0].1,
            Series::Labels((0..5).map(|g| format!("g{g}")).collect())
        );
        let Series::Numbers(sums) = &shaped[1].1 else {
            panic!()
        };
        assert_eq!(sums[0], expected);
    }

    #[test]
    fn keeps_first_seen_order_and_folds_the_long_tail() {
        let small = table(100, 4);
        assert_eq!(
            run(&small, "count", "value")[1].1,
            Series::Numbers(vec![25.0; 4])
        );
        let wide = table(300, 40);
        let shaped = run(&wide, "mean", "");
        let Series::Labels(labels) = &shaped[0].1 else {
            panic!()
        };
        assert_eq!(labels.len(), LIMIT);
        assert_eq!(labels.last().map(String::as_str), Some("Other (17)"));
        let Series::Numbers(counts) = &shaped[1].1 else {
            panic!()
        };
        assert_eq!(counts.iter().sum::<f64>(), 300.0);
    }

    #[test]
    fn bars_rank_share_and_pareto_in_display_order() {
        let mut builder = TableBuilder::new(["region", "sales", "day"]);
        [
            ["North", "40", "2024-01-05"],
            ["South", "10", "2024-02-05"],
            ["East", "30", "2025-01-05"],
            ["West", "20", "2025-02-05"],
            ["North", "20", "2025-02-07"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let quick = |id, labels| {
            shape(&Request {
                table: &table,
                bindings: vec![("labels", labels), ("values", "sales")],
                aggregate: "sum",
                budget: 0,
                detail: Default::default(),
                calendar: crate::shape::Calendar {
                    grain: "month",
                    ..Default::default()
                },
                quick: crate::shape::Quick { id, span: 1 },
            })
        };
        assert_eq!(
            quick("rank", "region").unwrap()[1].1,
            Series::Numbers(vec![1.0, 4.0, 2.0, 3.0])
        );
        assert_eq!(
            quick("pareto", "region").unwrap()[1].1,
            Series::Numbers(vec![0.5, 1.0, 0.75, 110.0 / 120.0])
        );
        assert_eq!(
            quick("share", "region").unwrap()[1].1,
            Series::Numbers(vec![0.5, 10.0 / 120.0, 0.25, 20.0 / 120.0])
        );
        assert!(quick("yoy", "region").is_err());
        let yearly = quick("yoy", "day").unwrap();
        assert_eq!(
            yearly[0].1,
            Series::Labels(vec!["2025-01".into(), "2025-02".into()])
        );
        assert_eq!(yearly[1].1, Series::Numbers(vec![-0.25, 3.0]));
    }

    #[test]
    fn pivots_values_by_group() {
        let mut builder = TableBuilder::new(["a", "b", "c"]);
        builder.push_row(["N".to_string(), "web".to_string(), "1".to_string()]);
        builder.push_row(["N".to_string(), "shop".to_string(), "2".to_string()]);
        builder.push_row(["S".to_string(), "web".to_string(), "3".to_string()]);
        builder.push_row(["N".to_string(), "web".to_string(), "4".to_string()]);
        let table = builder.finish();
        let request = Request {
            table: &table,
            bindings: vec![("labels", "a"), ("values", "c"), ("group", "b")],
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
            calendar: Default::default(),
            quick: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        assert_eq!(shaped[0].1, Series::Labels(vec!["N".into(), "S".into()]));
        assert_eq!(
            shaped[1].1,
            Series::Matrix(vec![vec![5.0, 3.0], vec![2.0, 0.0]])
        );
        assert_eq!(
            shaped[2].1,
            Series::Labels(vec!["web".into(), "shop".into()])
        );
    }
}
