use crate::{
    pool,
    store::{Column, Validity},
};

pub const FENCE: f64 = 1.5;
pub const SAMPLE: usize = 1 << 20;
pub const SHOWN: usize = 1_000;
const MINIMUM: usize = 1 << 16;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Spread {
    pub count: usize,
    pub mean: f64,
    pub deviation: f64,
    pub min: f64,
    pub quartiles: [f64; 3],
    pub max: f64,
    pub fences: (f64, f64),
    pub outliers: usize,
    pub sample: Vec<u32>,
    pub sampled: usize,
}

struct Lane<'a>(&'a [f64], &'a Validity);

impl Lane<'_> {
    fn at(&self, row: usize) -> Option<f64> {
        self.1
            .get(row)
            .then(|| self.0[row])
            .filter(|v| v.is_finite())
    }

    fn moments(&self) -> (usize, f64, f64, f64) {
        let empty = (0, 0.0, f64::INFINITY, f64::NEG_INFINITY);
        let parts = pool::split(self.0, MINIMUM);
        pool::map(&parts, |(start, part)| {
            (*start..start + part.len())
                .filter_map(|r| self.at(r))
                .fold(empty, |(n, s, lo, hi), v| {
                    (n + 1, s + v, lo.min(v), hi.max(v))
                })
        })
        .into_iter()
        .fold(empty, |(n, s, lo, hi), (m, t, a, b)| {
            (n + m, s + t, lo.min(a), hi.max(b))
        })
    }

    fn squares(&self, mean: f64) -> f64 {
        let parts = pool::split(self.0, MINIMUM);
        pool::map(&parts, |(start, part)| {
            (*start..start + part.len())
                .filter_map(|r| self.at(r))
                .map(|v| (v - mean) * (v - mean))
                .sum::<f64>()
        })
        .into_iter()
        .sum()
    }

    fn quartiles(&self) -> ([f64; 3], usize) {
        let step = self.0.len().div_ceil(SAMPLE).max(1);
        let mut values: Vec<f64> = (0..self.0.len())
            .step_by(step)
            .filter_map(|r| self.at(r))
            .collect();
        let sampled = values.len();
        let mut rank = |q: f64| {
            let at = ((sampled - 1) as f64 * q).round() as usize;
            *values.select_nth_unstable_by(at, f64::total_cmp).1
        };
        ([rank(0.25), rank(0.5), rank(0.75)], sampled)
    }

    fn outside(&self, (low, high): (f64, f64)) -> Vec<u32> {
        let parts = pool::split(self.0, MINIMUM);
        pool::map(&parts, |(start, part)| {
            (*start..start + part.len())
                .filter(|&r| self.at(r).is_some_and(|v| v < low || v > high))
                .map(|r| r as u32)
                .collect::<Vec<_>>()
        })
        .concat()
    }
}

pub fn spread(column: &Column) -> Option<Spread> {
    let lane = match column {
        Column::Numeric(values, validity) | Column::Date(values, validity, _) => {
            Lane(values, validity)
        }
        Column::Text(..) => return None,
    };
    let (count, sum, min, max) = lane.moments();
    if count == 0 {
        return None;
    }
    let mean = sum / count as f64;
    let deviation = (lane.squares(mean) / count as f64).sqrt();
    let (quartiles, sampled) = lane.quartiles();
    let reach = FENCE * (quartiles[2] - quartiles[0]);
    let fences = (quartiles[0] - reach, quartiles[2] + reach);
    let mut sample = lane.outside(fences);
    let outliers = sample.len();
    sample.truncate(SHOWN);
    Some(Spread {
        count,
        mean,
        deviation,
        min,
        quartiles,
        max,
        fences,
        outliers,
        sample,
        sampled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn column(values: &[&str]) -> Column {
        let mut builder = TableBuilder::new(["v"]);
        values.iter().for_each(|v| builder.push_row([*v]));
        builder.finish().into_parts().1.remove(0)
    }

    #[test]
    fn measures_quartiles_deviation_and_tukey_outliers() {
        let found = spread(&column(&[
            "1", "2", "3", "4", "", "5", "6", "7", "8", "100",
        ]))
        .unwrap();
        assert_eq!(found.count, 9);
        assert_eq!((found.min, found.max), (1.0, 100.0));
        assert_eq!(found.quartiles, [3.0, 5.0, 7.0]);
        assert_eq!(found.fences, (-3.0, 13.0));
        assert_eq!((found.outliers, found.sample.clone()), (1, vec![9]));
        assert!((found.mean - 136.0 / 9.0).abs() < 1e-12);
        assert!(found.deviation > 29.0 && found.deviation < 31.0);
        assert_eq!(found.sampled, 9);
    }

    #[test]
    fn skips_text_and_empty_columns() {
        assert!(spread(&column(&["a", "b"])).is_none());
        assert!(spread(&column(&["", ""])).is_none());
    }

    #[test]
    fn samples_quartiles_but_counts_every_outlier() {
        let mut builder = TableBuilder::new(["v"]);
        (0..1_200_000).for_each(|i| {
            let v = if i % 100_000 == 7 {
                1e9
            } else {
                (i % 1000) as f64
            };
            builder.push_row([v.to_string()])
        });
        let found = spread(&builder.finish().into_parts().1.remove(0)).unwrap();
        assert!(found.sampled <= SAMPLE);
        assert_eq!(found.count, 1_200_000);
        assert_eq!(found.outliers, 12);
        assert_eq!(found.sample[0], 7);
    }
}
