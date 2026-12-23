use std::cmp::Ordering;

use crate::store::{Column, Kind};

use super::pivot::{self, Codes, Grid};
use super::{Aggregate, Periods, Request, Series, ShapeError, Shaped, Shaper};

pub const LIMIT: usize = 24;
const PARALLEL_ROWS: usize = 1 << 18;

struct Groups {
    sums: Vec<f64>,
    counts: Vec<usize>,
}

impl Groups {
    fn new(width: usize) -> Self {
        Self {
            sums: vec![0.0; width],
            counts: vec![0; width],
        }
    }

    fn fill(
        mut self,
        codes: &[u32],
        labels: &Column,
        values: Option<&Column>,
        offset: usize,
    ) -> Self {
        let present = labels.validity();
        let numbers = values.and_then(Column::numbers);
        for (i, code) in codes.iter().enumerate() {
            let row = offset + i;
            if !present.get(row) {
                continue;
            }
            let code = *code as usize;
            self.counts[code] += 1;
            if let (Some(numbers), Some(column)) = (numbers, values) {
                if column.validity().get(row) {
                    self.sums[code] += numbers[row];
                }
            }
        }
        self
    }

    fn merge(mut self, other: Groups) -> Self {
        self.sums
            .iter_mut()
            .zip(other.sums)
            .for_each(|(a, b)| *a += b);
        self.counts
            .iter_mut()
            .zip(other.counts)
            .for_each(|(a, b)| *a += b);
        self
    }
}

fn groups(labels: &Column, values: Option<&Column>) -> Result<Groups, ShapeError> {
    let Column::Text(codes, dictionary, _) = labels else {
        return Err(ShapeError("labels needs a text column".into()));
    };
    let width = dictionary.len();
    Ok(crate::pool::map(
        &crate::pool::split(codes, PARALLEL_ROWS),
        |(start, part)| Groups::new(width).fill(part, labels, values, *start),
    )
    .into_iter()
    .fold(Groups::new(width), Groups::merge))
}

fn grouped(
    labels: &Column,
    group: &Column,
    values: Option<&Column>,
    aggregate: &Aggregate,
) -> Result<Shaped, ShapeError> {
    let (rows, columns) = (Codes::of(labels), Codes::of(group));
    let (row_names, column_names) = (rows.names(), columns.names());
    let kept_rows = pivot::top(&rows.counts(), LIMIT);
    let kept_columns = pivot::top(&columns.counts(), pivot::GROUPS);
    let row_at = pivot::index(&kept_rows, row_names.len());
    let column_at = pivot::index(&kept_columns, column_names.len());
    let numbers = values.and_then(|column| column.numbers().map(|n| (n, column.validity())));
    let mut grid = Grid::new(kept_rows.len(), kept_columns.len());
    (0..labels.len()).for_each(|row| {
        let at = rows.code(row).and_then(|c| row_at[c]);
        let of = columns.code(row).and_then(|c| column_at[c]);
        let value = match numbers {
            Some((numbers, validity)) => validity.get(row).then(|| numbers[row]),
            None => Some(0.0),
        };
        if let (Some(at), Some(of), Some(value)) = (at, of, value) {
            grid.add(at, of, value);
        }
    });
    pivot::shaped(
        kept_rows.iter().map(|r| row_names[*r].clone()).collect(),
        kept_columns
            .iter()
            .map(|c| column_names[*c].clone())
            .collect(),
        grid.series(aggregate, pivot::zeros),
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
    let values = request.optional("values").filter(|c| c.numbers().is_some());
    let aggregate = Aggregate::find(match values {
        Some(_) => request.aggregate,
        None => "count",
    });
    if let Some(group) = request.optional("group") {
        return grouped(labels, group, values, aggregate);
    }
    let groups = groups(labels, values)?;
    let dictionary = labels.dictionary().expect("labels were checked to be text");
    let mut rows: Vec<(String, f64, usize)> = dictionary
        .values()
        .zip(groups.sums.iter().zip(&groups.counts))
        .filter(|(_, (_, count))| zero || **count > 0)
        .map(|(label, (sum, count))| (label.to_owned(), *sum, *count))
        .collect();
    if rows.len() > LIMIT && periods.is_none() {
        rows.sort_by(|a, b| {
            aggregate
                .fold(b.1, b.2)
                .partial_cmp(&aggregate.fold(a.1, a.2))
                .unwrap_or(Ordering::Equal)
        });
        let rest = rows.split_off(LIMIT - 1);
        let (sum, count) = rest.iter().fold((0.0, 0), |(s, c), r| (s + r.1, c + r.2));
        rows.push((format!("Other ({})", rest.len()), sum, count));
    }
    Ok(vec![
        (
            "labels".into(),
            Series::Labels(rows.iter().map(|r| r.0.clone()).collect()),
        ),
        (
            "values".into(),
            Series::Numbers(rows.iter().map(|r| aggregate.fold(r.1, r.2)).collect()),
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
