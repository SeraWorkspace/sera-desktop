use std::cmp::Ordering;

use crate::store::{Column, Kind};

use super::{Aggregate, Request, Series, ShapeError, Shaped, Shaper};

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
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    if codes.len() < PARALLEL_ROWS || threads < 2 {
        return Ok(Groups::new(width).fill(codes, labels, values, 0));
    }
    let size = codes.len().div_ceil(threads);
    Ok(std::thread::scope(|scope| {
        codes
            .chunks(size)
            .enumerate()
            .map(|(i, part)| {
                scope.spawn(move || Groups::new(width).fill(part, labels, values, i * size))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().expect("a grouping thread panicked"))
            .fold(Groups::new(width), Groups::merge)
    }))
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let column = request.column("labels")?;
    let text = column.precision().map(|_| column.cast(Kind::Categorical));
    let labels = text.as_ref().unwrap_or(column);
    let values = request.optional("values").filter(|c| c.numbers().is_some());
    let aggregate = Aggregate::find(match values {
        Some(_) => request.aggregate,
        None => "count",
    });
    let groups = groups(labels, values)?;
    let dictionary = labels.dictionary().expect("labels were checked to be text");
    let mut rows: Vec<(String, f64, usize)> = dictionary
        .values()
        .zip(groups.sums.iter().zip(&groups.counts))
        .filter(|(_, (_, count))| **count > 0)
        .map(|(label, (sum, count))| (label.to_owned(), *sum, *count))
        .collect();
    if rows.len() > LIMIT {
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
}
