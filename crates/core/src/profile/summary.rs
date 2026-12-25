use std::ops::Range;

use crate::store::{Column, Table};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub cells: usize,
    pub filled: usize,
    pub numbers: usize,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
}

impl Summary {
    pub fn mean(&self) -> Option<f64> {
        (self.numbers > 0).then_some(self.sum / self.numbers as f64)
    }

    fn merge(mut self, other: Summary) -> Self {
        self.cells += other.cells;
        self.filled += other.filled;
        if other.numbers > 0 {
            self.min = if self.numbers > 0 {
                self.min.min(other.min)
            } else {
                other.min
            };
            self.max = if self.numbers > 0 {
                self.max.max(other.max)
            } else {
                other.max
            };
        }
        self.numbers += other.numbers;
        self.sum += other.sum;
        self
    }
}

fn column(column: &Column, rows: Range<usize>) -> Summary {
    let validity = column.validity();
    let filled = rows.clone().filter(|r| validity.get(*r)).count();
    let mut summary = Summary {
        cells: rows.len(),
        filled,
        ..Summary::default()
    };
    if let Column::Numeric(values, _) = column {
        let (sum, min, max, numbers) = rows.filter(|r| validity.get(*r)).map(|r| values[r]).fold(
            (0.0, f64::INFINITY, f64::NEG_INFINITY, 0),
            |(s, lo, hi, n), v| (s + v, lo.min(v), hi.max(v), n + 1),
        );
        summary = Summary {
            numbers,
            sum,
            min,
            max,
            ..summary
        };
    }
    summary
}

pub fn summary(table: &Table, rows: Range<usize>, columns: Range<usize>) -> Summary {
    let (height, width) = table.shape();
    let rows = rows.start.min(height)..rows.end.min(height);
    let picked: Vec<&Column> = table
        .columns()
        .skip(columns.start.min(width))
        .take(columns.end.min(width).saturating_sub(columns.start))
        .map(|(_, c)| c)
        .collect();
    crate::pool::map(&picked, |c| column(c, rows.clone()))
        .into_iter()
        .fold(Summary::default(), Summary::merge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn sums_the_numbers_of_a_range_like_excel() {
        let mut builder = TableBuilder::new(["city", "sales", "units"]);
        builder.push_row(["Paris", "10", "2"]);
        builder.push_row(["Lyon", "", "4"]);
        builder.push_row(["Pau", "-3", "1"]);
        let table = builder.finish();
        let all = summary(&table, 0..3, 0..3);
        assert_eq!((all.cells, all.filled, all.numbers), (9, 8, 5));
        assert_eq!((all.sum, all.min, all.max), (14.0, -3.0, 10.0));
        assert_eq!(all.mean(), Some(2.8));
        let text = summary(&table, 0..3, 0..1);
        assert_eq!((text.filled, text.numbers, text.mean()), (3, 0, None));
        assert_eq!(summary(&table, 5..9, 7..9), Summary::default());
    }
}
