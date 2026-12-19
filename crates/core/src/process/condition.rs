use crate::store::{Cell, Column};

use super::operator::{Needle, Operator};

pub const PARALLEL_ROWS: usize = 1 << 18;

fn parallel(len: usize, test: impl Fn(usize) -> bool + Sync) -> Vec<bool> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    match len >= PARALLEL_ROWS && threads > 1 {
        false => (0..len).map(&test).collect(),
        true => {
            let size = len.div_ceil(threads);
            std::thread::scope(|scope| {
                let test = &test;
                let handles: Vec<_> = (0..len)
                    .step_by(size)
                    .map(|start| {
                        scope.spawn(move || {
                            (start..(start + size).min(len))
                                .map(test)
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|h| h.join().expect("a filter thread panicked"))
                    .collect()
            })
        }
    }
}

pub fn evaluate(column: &Column, operator: &Operator, needle: &Needle) -> Vec<bool> {
    let empty = operator.test(&Cell::Empty, needle);
    match column {
        Column::Text(codes, dictionary, validity) => {
            let hits: Vec<bool> = dictionary
                .values()
                .map(|value| operator.test(&Cell::Text(value), needle))
                .collect();
            parallel(codes.len(), |row| match validity.get(row) {
                true => hits[codes[row] as usize],
                false => empty,
            })
        }
        Column::Numeric(values, validity) => {
            parallel(values.len(), |row| match validity.get(row) {
                true => operator.test(&Cell::Number(values[row]), needle),
                false => empty,
            })
        }
        Column::Date(values, validity, precision) => {
            parallel(values.len(), |row| match validity.get(row) {
                true => operator.test(&Cell::Date(values[row], *precision), needle),
                false => empty,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{process::operator::find, store::ColumnBuilder};

    fn column(raw: &[&str]) -> Column {
        let mut builder = ColumnBuilder::default();
        raw.iter().for_each(|r| builder.push(Cell::parse(r)));
        builder.finish()
    }

    #[test]
    fn evaluates_text_once_per_distinct_value_and_numbers_per_row() {
        let text = column(&["north", "", "south", "north"]);
        let eq = find("eq").unwrap();
        assert_eq!(
            evaluate(&text, eq, &Needle::new("North")),
            [true, false, false, true]
        );
        let empty = find("empty").unwrap();
        assert_eq!(
            evaluate(&text, empty, &Needle::new("")),
            [false, true, false, false]
        );
        let numbers = column(&["1", "5", "", "9"]);
        let gt = find("gt").unwrap();
        assert_eq!(
            evaluate(&numbers, gt, &Needle::new("4")),
            [false, true, false, true]
        );
    }

    #[test]
    fn a_large_column_is_split_across_threads_in_order() {
        let mut builder = ColumnBuilder::default();
        (0..PARALLEL_ROWS + 7).for_each(|i| builder.push(Cell::Number(i as f64)));
        let hits = evaluate(&builder.finish(), find("ge").unwrap(), &Needle::new("100"));
        assert_eq!(hits.len(), PARALLEL_ROWS + 7);
        assert!(hits.iter().enumerate().all(|(i, hit)| *hit == (i >= 100)));
    }
}
