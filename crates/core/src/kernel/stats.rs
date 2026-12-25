use crate::store::Column;

use super::best;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub nulls: usize,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
}

impl Stats {
    pub fn mean(&self) -> Option<f64> {
        (self.count > 0).then_some(self.sum / self.count as f64)
    }
}

pub fn stats(column: &Column) -> Option<Stats> {
    let values = column.ordinals()?;
    let validity = column.validity();
    let (count, sum, (min, max)) = match validity.is_dense() {
        true => (values.len(), best().sum(values), best().min_max(values)),
        false => {
            let present: Vec<f64> = values
                .iter()
                .zip(validity.iter())
                .filter_map(|(v, ok)| ok.then_some(*v))
                .collect();
            (
                present.len(),
                best().sum(&present),
                best().min_max(&present),
            )
        }
    };
    (count > 0).then_some(Stats {
        count,
        nulls: validity.nulls(),
        sum,
        min,
        max,
    })
}

pub fn histogram(column: &Column, bins: usize) -> Option<Vec<u32>> {
    let Stats { min, max, .. } = stats(column)?;
    let bins = bins.max(1);
    let scale = match max > min {
        true => bins as f64 / (max - min),
        false => 0.0,
    };
    let mut counts = vec![0u32; bins];
    let values = column.ordinals()?;
    let validity = column.validity();
    match validity.is_dense() {
        true => best().bin(values, min, scale, &mut counts),
        false => {
            let present: Vec<f64> = values
                .iter()
                .zip(validity.iter())
                .filter_map(|(v, ok)| ok.then_some(*v))
                .collect();
            best().bin(&present, min, scale, &mut counts);
        }
    }
    Some(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, ColumnBuilder};

    fn column(raw: &[&str]) -> Column {
        let mut builder = ColumnBuilder::default();
        raw.iter().for_each(|r| builder.push(Cell::parse(r)));
        builder.finish()
    }

    #[test]
    fn summarizes_dense_and_sparse_columns() {
        let dense = stats(&column(&["1", "2", "3", "4"])).unwrap();
        assert_eq!(
            (dense.count, dense.sum, dense.min, dense.max),
            (4, 10.0, 1.0, 4.0)
        );
        assert_eq!(dense.mean(), Some(2.5));
        let sparse = stats(&column(&["-5", "", "5"])).unwrap();
        assert_eq!(
            (sparse.count, sparse.nulls, sparse.min, sparse.max),
            (2, 1, -5.0, 5.0)
        );
    }

    #[test]
    fn text_and_blank_columns_have_no_stats() {
        assert!(stats(&column(&["a", "b"])).is_none());
        assert!(stats(&column(&["", ""])).is_none());
    }

    #[test]
    fn bins_values_into_equal_width_buckets() {
        let counts = histogram(&column(&["0", "1", "2", "3", "10", ""]), 5).unwrap();
        assert_eq!(counts, vec![2, 2, 0, 0, 1]);
        assert_eq!(histogram(&column(&["4", "4"]), 3).unwrap(), vec![2, 0, 0]);
    }
}
