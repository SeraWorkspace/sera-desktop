use std::{ops::Range, sync::OnceLock};

use crate::{
    pool,
    shape::Grain,
    store::{Column, Dictionary, Table, Validity},
};

pub const SAMPLE: usize = 200_000;
const MINIMUM: usize = 1 << 15;
const PERIODS: f64 = 800.0;
const FEWEST: usize = 8;
const NONE: u32 = u32::MAX;
const METRICS: usize = 12;
const PROBE: usize = 20_000;
const DENSE: f64 = 0.6;
const PARTIAL: f64 = 0.5;
const INTENSIVE: [&str; 12] = [
    "price",
    "rate",
    "ratio",
    "pct",
    "percent",
    "score",
    "rating",
    "avg",
    "mean",
    "share",
    "margin",
    "temperature",
];
const SCALES: [(&str, f64, usize); 6] = [
    ("hour", 3.6e6, 24),
    ("day", 8.64e7, 7),
    ("week", 6.048e8, 52),
    ("month", 2.629_746e9, 12),
    ("quarter", 7.889_238e9, 4),
    ("year", 3.155_695e10, 0),
];

pub struct Lane<'a> {
    pub name: &'a str,
    pub values: &'a [f64],
    pub validity: &'a Validity,
}

impl Lane<'_> {
    pub fn at(&self, row: usize) -> Option<f64> {
        self.validity
            .get(row)
            .then(|| self.values[row])
            .filter(|v| v.is_finite())
    }
}

pub struct Labels<'a> {
    pub name: &'a str,
    pub codes: &'a [u32],
    pub dictionary: &'a Dictionary,
    pub validity: &'a Validity,
}

impl Labels<'_> {
    pub fn at(&self, row: usize) -> Option<u32> {
        self.validity.get(row).then(|| self.codes[row])
    }

    pub fn label(&self, code: u32) -> &str {
        self.dictionary.get(code).unwrap_or_default()
    }
}

fn dense(grain: &Grain, keys: &[f64], probe: &[f64]) -> bool {
    let mut seen: Vec<f64> = probe.iter().map(|v| grain.floor(*v, 1)).collect();
    seen.sort_by(f64::total_cmp);
    seen.dedup();
    seen.len() as f64 >= keys.len() as f64 * DENSE
}

pub struct Timeline {
    pub column: String,
    pub grain: &'static str,
    pub lag: usize,
    pub labels: Vec<String>,
    pub period: Vec<u32>,
    kept: Range<usize>,
}

fn whole(counts: &[usize]) -> Range<usize> {
    let mut sorted = counts.to_vec();
    sorted.sort_unstable();
    let floor = sorted[sorted.len() / 2] as f64 * PARTIAL;
    let full = |c: &usize| *c as f64 >= floor;
    let start = counts.iter().position(full).unwrap_or(0);

    let end = counts
        .iter()
        .rposition(full)
        .map_or(counts.len(), |at| at + 1);

    start..end.max(start)
}

impl Timeline {
    fn of(name: &str, values: &[f64], validity: &Validity) -> Option<Self> {
        let present = |r: usize| validity.get(r) && values[r].is_finite();

        let (low, high) = (0..values.len())
            .filter(|&r| present(r))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), r| {
                (lo.min(values[r]), hi.max(values[r]))
            });

        if low >= high {
            return None;
        }

        let probe: Vec<f64> = (0..values.len())
            .step_by(values.len().div_ceil(PROBE).max(1))
            .filter(|&r| present(r))
            .map(|r| values[r])
            .collect();

        let (grain, found, keys, lag) = SCALES
            .iter()
            .filter(|(_, size, _)| (high - low) / size <= PERIODS)
            .filter_map(|(id, _, lag)| Some((*id, Grain::find(id)?, *lag)))
            .map(|(id, grain, lag)| {
                let first = grain.floor(low, 1);

                let keys: Vec<f64> =
                    std::iter::successors(Some(first), |k| Some(grain.next(*k, 1)))
                        .take_while(|k| *k <= high)
                        .take(PERIODS as usize * 2)
                        .collect();

                (id, grain, keys, lag)
            })
            .find(|(_, grain, keys, _)| dense(grain, keys, &probe))?;

        if keys.len() < FEWEST {
            return None;
        }

        let mut period = vec![NONE; values.len()];

        pool::chunks(&mut period, MINIMUM, |start, part| {
            part.iter_mut().enumerate().for_each(|(i, slot)| {
                let row = start + i;

                if present(row) {
                    let key = found.floor(values[row], 1);
                    *slot = keys.partition_point(|k| *k < key).min(keys.len() - 1) as u32;
                }
            })
        });

        let mut counts = vec![0usize; keys.len()];

        period
            .iter()
            .filter(|p| **p != NONE)
            .for_each(|p| counts[*p as usize] += 1);

        let kept = whole(&counts);

        if kept.len() < FEWEST {
            return None;
        }

        Some(Self {
            column: name.to_string(),
            grain,
            lag,
            labels: keys[kept.clone()]
                .iter()
                .map(|k| found.label(*k, 1))
                .collect(),
            period,
            kept,
        })
    }

    pub fn chart(&self, series: &Series) -> super::Chart {
        super::Chart::new(
            "line",
            "basic",
            &[("x_labels", &self.column), ("values", series.name)],
        )
        .aggregate(series.aggregate)
        .grain(self.grain)
    }

    pub fn len(&self) -> usize {
        self.labels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    pub fn series(&self, lane: &Lane, mean: bool) -> Vec<f64> {
        let periods = self.kept.end;
        let parts = pool::split(&self.period, MINIMUM);

        let (sums, counts) = pool::map(&parts, |(start, part)| {
            let mut sums = vec![0.0; periods];
            let mut counts = vec![0usize; periods];

            part.iter().enumerate().for_each(|(i, &p)| {
                if let (true, Some(v)) = (p != NONE && (p as usize) < periods, lane.at(start + i)) {
                    sums[p as usize] += v;
                    counts[p as usize] += 1;
                }
            });

            (sums, counts)
        })
        .into_iter()
        .fold(
            (vec![0.0; periods], vec![0usize; periods]),
            |(mut s, mut c), (ps, pc)| {
                s.iter_mut().zip(ps).for_each(|(t, p)| *t += p);
                c.iter_mut().zip(pc).for_each(|(t, p)| *t += p);
                (s, c)
            },
        );

        let mut last = 0.0;

        self.kept
            .clone()
            .map(|p| match (mean, counts[p]) {
                (false, _) => sums[p],
                (true, 0) => last,
                (true, n) => {
                    last = sums[p] / n as f64;
                    last
                }
            })
            .collect()
    }

    pub fn rows(&self, periods: Range<usize>) -> (Vec<u32>, usize) {
        let periods = periods.start + self.kept.start..periods.end + self.kept.start;
        let inside = |p: u32| p != NONE && periods.contains(&(p as usize));
        let cited = self.period.iter().filter(|p| inside(**p)).count();

        let rows = self
            .period
            .iter()
            .enumerate()
            .filter(|(_, p)| inside(**p))
            .map(|(r, _)| r as u32)
            .take(super::ROWS)
            .collect();

        (rows, cited)
    }
}

pub struct Frame<'a> {
    pub table: &'a Table,
    pub rows: usize,
    pub sample: Vec<usize>,
    pub numbers: Vec<Lane<'a>>,
    pub labels: Vec<Labels<'a>>,
    dates: Vec<(&'a str, &'a [f64], &'a Validity)>,
    time: OnceLock<Option<Timeline>>,
    series: OnceLock<Vec<Series<'a>>>,
}

pub struct Series<'a> {
    pub name: &'a str,
    pub aggregate: &'static str,
    pub values: Vec<f64>,
}

fn intensive(lane: &Lane) -> bool {
    let name = lane.name.to_lowercase();

    if INTENSIVE.iter().any(|word| name.contains(word)) {
        return true;
    }

    let (low, high, whole) = (0..lane.values.len())
        .step_by(lane.values.len().div_ceil(PROBE).max(1))
        .filter_map(|r| lane.at(r))
        .fold(
            (f64::INFINITY, f64::NEG_INFINITY, true),
            |(lo, hi, w), v| (lo.min(v), hi.max(v), w && v.fract() == 0.0),
        );

    low >= 0.0 && (high <= 1.0 || (whole && high <= 10.0))
}

impl<'a> Frame<'a> {
    pub fn new(table: &'a Table) -> Self {
        let rows = table.shape().0;
        let mut numbers = Vec::new();
        let mut labels = Vec::new();
        let mut dates = Vec::new();

        table
            .columns()
            .filter(|(_, c)| c.validity().nulls() < c.len())
            .for_each(|(name, column)| match column {
                Column::Numeric(values, validity) => numbers.push(Lane {
                    name,
                    values,
                    validity,
                }),
                Column::Text(codes, dictionary, validity) => labels.push(Labels {
                    name,
                    codes,
                    dictionary,
                    validity,
                }),
                Column::Date(values, validity, _) => {
                    dates.push((name, values.as_slice(), validity))
                }
            });

        Self {
            table,
            rows,
            sample: (0..rows).step_by(rows.div_ceil(SAMPLE).max(1)).collect(),
            numbers,
            labels,
            dates,
            time: OnceLock::new(),
            series: OnceLock::new(),
        }
    }

    pub fn timeline(&self) -> Option<&Timeline> {
        self.time
            .get_or_init(|| {
                self.dates
                    .iter()
                    .find_map(|(name, values, validity)| Timeline::of(name, values, validity))
            })
            .as_ref()
    }

    pub fn series(&self) -> &[Series<'a>] {
        self.series.get_or_init(|| match self.timeline() {
            None => Vec::new(),
            Some(time) => {
                let lanes: Vec<&Lane<'a>> = self.numbers.iter().take(METRICS).collect();

                pool::map(&lanes, |lane| {
                    let mean = intensive(lane);

                    Series {
                        name: lane.name,
                        aggregate: if mean { "mean" } else { "sum" },
                        values: time.series(lane, mean),
                    }
                })
            }
        })
    }

    pub fn sampled(&self) -> bool {
        self.sample.len() < self.rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn sorts_columns_by_kind_and_samples_large_tables() {
        let data = table(
            &["day", "city", "n", "gap"],
            (0..40).map(|i| {
                vec![
                    format!("2024-{:02}-01", 1 + i % 12),
                    format!("c{}", i % 3),
                    i.to_string(),
                    String::new(),
                ]
            }),
        );

        let frame = Frame::new(&data);
        assert_eq!(frame.numbers.len(), 1);
        assert_eq!(frame.labels[0].name, "city");
        assert_eq!(frame.sample.len(), 40);
        assert!(!frame.sampled());
        let time = frame.timeline().unwrap();
        assert_eq!((time.grain, time.lag, time.len()), ("month", 12, 12));
        assert_eq!(time.labels[0], "2024-01");
        let sums = time.series(&frame.numbers[0], false);
        assert_eq!(sums[0], (0..40).filter(|i| i % 12 == 0).sum::<i32>() as f64);
        let (rows, cited) = time.rows(0..1);
        assert_eq!((rows, cited), (vec![0, 12, 24, 36], 4));
    }

    #[test]
    fn needs_enough_periods_for_a_timeline() {
        let data = table(
            &["day", "n"],
            (0..5).map(|i| vec![format!("2024-01-0{}", i + 1), i.to_string()]),
        );

        assert!(Frame::new(&data).timeline().is_none());
    }
}
