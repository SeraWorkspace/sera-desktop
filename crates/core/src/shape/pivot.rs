use std::borrow::Cow;

use crate::store::{Column, Dictionary, Kind, Validity};

use super::aggregate::{Bucket, Measure, Need, Tally};
use super::{Series, ShapeError, Shaped};

pub const GROUPS: usize = 8;

pub struct Codes<'a> {
    column: Cow<'a, Column>,
}

impl<'a> Codes<'a> {
    pub fn of(column: &'a Column) -> Self {
        let column = match column.dictionary() {
            Some(_) => Cow::Borrowed(column),
            None => Cow::Owned(column.cast(Kind::Categorical)),
        };
        Self { column }
    }

    fn text(&self) -> (&[u32], &Dictionary, &Validity) {
        let Column::Text(codes, dictionary, validity) = self.column.as_ref() else {
            unreachable!("codes are always text")
        };
        (codes, dictionary, validity)
    }

    pub fn code(&self, row: usize) -> Option<usize> {
        let (codes, _, validity) = self.text();
        validity.get(row).then(|| codes[row] as usize)
    }

    pub fn names(&self) -> Vec<String> {
        self.text().1.values().map(str::to_owned).collect()
    }

    pub fn counts(&self) -> Vec<usize> {
        let (codes, dictionary, _) = self.text();
        let mut counts = vec![0; dictionary.len()];
        (0..codes.len())
            .filter_map(|row| self.code(row))
            .for_each(|code| counts[code] += 1);
        counts
    }
}

pub fn top(counts: &[usize], limit: usize) -> Vec<usize> {
    let mut present: Vec<usize> = (0..counts.len()).filter(|i| counts[*i] > 0).collect();
    if present.len() > limit {
        present.sort_by(|a, b| counts[*b].cmp(&counts[*a]).then(a.cmp(b)));
        present.truncate(limit);
        present.sort_unstable();
    }
    present
}

pub struct Grid {
    width: usize,
    measure: Measure,
    need: Need,
    cells: Vec<Bucket>,
    tallies: Vec<Tally>,
}

impl Grid {
    pub fn new(rows: usize, width: usize, measure: Measure) -> Self {
        Self {
            width,
            measure,
            need: measure.need(),
            cells: match measure.need().plain() {
                true => Vec::new(),
                false => vec![Bucket::default(); rows * width],
            },
            tallies: match measure.need().plain() {
                true => vec![Tally::default(); rows * width],
                false => Vec::new(),
            },
        }
    }

    #[inline]
    pub fn tally(&mut self, row: usize, column: usize, value: Option<f64>) {
        let at = row * self.width + column;
        match self.need.plain() {
            true => self.tallies[at].add(value),
            false => self.cells[at].tally(value),
        }
    }

    pub fn add(&mut self, row: usize, column: usize, value: Option<f64>, weight: f64) {
        match self.need.plain() {
            true => self.tally(row, column, value),
            false => self.cells[row * self.width + column].record(value, weight, self.need),
        }
    }

    pub fn series(mut self, fill: impl Fn(&[Option<f64>]) -> Vec<f64>) -> Vec<Vec<f64>> {
        let width = self.width;
        let measure = self.measure;
        let mut folded: Vec<Option<f64>> = match self.need.plain() {
            true => {
                let total = self.tallies.iter().map(|t| t.2).sum();
                self.tallies
                    .iter()
                    .map(|tally| match tally.0 {
                        0 => None,
                        _ => measure.fold(&mut Bucket::from(*tally), total),
                    })
                    .collect()
            }
            false => {
                let total = Measure::total(&self.cells);
                self.cells
                    .iter_mut()
                    .map(|cell| match cell.rows() {
                        0 => None,
                        _ => measure.fold(cell, total),
                    })
                    .collect()
            }
        };
        let rows = folded.len() / width.max(1);
        (0..width)
            .map(|column| {
                let values: Vec<Option<f64>> = (0..rows)
                    .map(|row| folded[row * width + column].take())
                    .collect();
                fill(&values)
            })
            .collect()
    }
}

pub fn zeros(values: &[Option<f64>]) -> Vec<f64> {
    values.iter().map(|v| v.unwrap_or(0.0)).collect()
}

pub fn carried(values: &[Option<f64>]) -> Vec<f64> {
    let first = values.iter().flatten().next().copied().unwrap_or(0.0);
    values
        .iter()
        .scan(first, |last, value| {
            *last = value.unwrap_or(*last);
            Some(*last)
        })
        .collect()
}

pub fn index(kept: &[usize], width: usize) -> Vec<Option<usize>> {
    let mut at = vec![None; width];
    kept.iter()
        .enumerate()
        .for_each(|(i, code)| at[*code] = Some(i));
    at
}

pub fn shaped(
    labels: Vec<String>,
    names: Vec<String>,
    series: Vec<Vec<f64>>,
) -> Result<Shaped, ShapeError> {
    match labels.is_empty() || names.is_empty() {
        true => Err(ShapeError("no rows to group".into())),
        false => Ok(vec![
            ("labels".into(), Series::Labels(labels)),
            ("series".into(), Series::Matrix(series)),
            ("series_names".into(), Series::Labels(names)),
        ]),
    }
}
