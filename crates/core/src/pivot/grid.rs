use std::collections::{BTreeSet, HashMap};

use serde::Serialize;

use super::{
    show::{self, Lens, Show},
    Axis, Coded, Groups, Key, Radix, Spec,
};

#[derive(Clone, Debug, Serialize)]
pub struct Header {
    pub labels: Vec<String>,
    pub codes: Vec<u32>,
    pub level: usize,
    pub total: bool,
}

#[derive(Debug, Serialize)]
pub struct Pivot {
    pub rows: Vec<Header>,
    pub columns: Vec<Header>,
    pub values: Vec<String>,
    pub cells: Vec<Vec<Option<f64>>>,
    pub truncated: bool,
}

fn level(codes: &[u32], axes: &[Axis]) -> usize {
    codes
        .iter()
        .zip(axes)
        .take_while(|(code, axis)| u64::from(**code) < axis.size())
        .count()
}

struct Side<'a> {
    axes: &'a [Axis],
    radix: Radix,
    keys: Vec<u64>,
}

impl<'a> Side<'a> {
    fn new(axes: &'a [Axis], present: BTreeSet<u64>, totals: bool) -> Result<Self, String> {
        let radix = Radix::of(axes)?;
        let full = |key: &u64| level(&radix.split(axes, *key), axes) == axes.len();

        let mut keys: Vec<u64> = present
            .into_iter()
            .filter(|key| totals || axes.is_empty() || full(key))
            .collect();

        keys.sort_by_key(|key| radix.split(axes, *key));

        Ok(Self { axes, radix, keys })
    }

    fn header(&self, key: u64) -> Header {
        let codes = self.radix.split(self.axes, key);
        let level = level(&codes, self.axes);

        let labels = codes
            .iter()
            .zip(self.axes)
            .take(level)
            .map(|(code, axis)| axis.labels[*code as usize].clone())
            .collect();

        Header {
            labels,
            codes,
            level,
            total: level < self.axes.len() || self.axes.is_empty(),
        }
    }

    fn grand(&self) -> u64 {
        let codes = vec![0u32; self.axes.len()];

        self.radix.key(self.axes, 0, &codes)
    }

    fn previous(&self, at: usize) -> Option<u64> {
        let codes = self.radix.split(self.axes, self.keys[at]);
        let depth = level(&codes, self.axes);

        if depth == 0 {
            return None;
        }

        let sibling = |key: &u64| {
            let other = self.radix.split(self.axes, *key);
            depth == level(&other, self.axes) && other[..depth - 1] == codes[..depth - 1]
        };

        self.keys[..at].iter().rev().copied().find(sibling)
    }

    fn previous_all(&self) -> Vec<Option<u64>> {
        (0..self.keys.len()).map(|at| self.previous(at)).collect()
    }

    fn headers(&self) -> Vec<Header> {
        self.keys.iter().map(|key| self.header(*key)).collect()
    }
}

struct Matrix {
    folded: HashMap<Key, Vec<Option<f64>>>,
    grand: Key,
}

impl Matrix {
    fn new(groups: Groups, grand: Key) -> Self {
        let totals: Vec<f64> = (0..groups.measures.len())
            .map(|at| {
                groups
                    .buckets
                    .get(&grand)
                    .map_or(0.0, |slot| slot[at].sum())
            })
            .collect();

        let measures = groups.measures;

        let folded = groups
            .buckets
            .into_iter()
            .map(|(key, slot)| {
                let values = slot
                    .into_iter()
                    .zip(&measures)
                    .zip(&totals)
                    .map(|((mut bucket, measure), total)| measure.fold(&mut bucket, *total))
                    .collect();

                (key, values)
            })
            .collect();

        Self { folded, grand }
    }

    fn raw(&self, key: Key, at: usize) -> Option<f64> {
        self.folded.get(&key)?.get(at).copied().flatten()
    }

    fn cell(&self, show: &Show, at: usize, cell: Key, previous: Option<Key>) -> Option<f64> {
        let lookup = |key: Key| self.raw(key, at);

        let lens = Lens {
            raw: &lookup,
            cell,
            row_total: (cell.0, self.grand.1),
            column_total: (self.grand.0, cell.1),
            grand: self.grand,
            previous,
        };

        show.relate(&lens)
    }
}

fn shows(spec: &Spec) -> Result<Vec<&'static Show>, String> {
    spec.values
        .iter()
        .map(|value| show::find(&value.show).ok_or(format!("no way to show {}", value.show)))
        .collect()
}

fn titles(spec: &Spec, groups: &Groups) -> Vec<String> {
    spec.values
        .iter()
        .zip(&groups.measures)
        .map(|(value, measure)| format!("{} of {}", measure.0.title(), value.column))
        .collect()
}

impl Pivot {
    pub fn build(
        spec: &Spec,
        coded: &Coded,
        groups: Groups,
        most_rows: usize,
        most_columns: usize,
    ) -> Result<Pivot, String> {
        let shows = shows(spec)?;

        let present_rows: BTreeSet<u64> = groups.buckets.keys().map(|(r, _)| *r).collect();
        let present_columns: BTreeSet<u64> = groups.buckets.keys().map(|(_, c)| *c).collect();

        let mut rows = Side::new(&coded.rows, present_rows, spec.totals)?;
        let mut columns = Side::new(&coded.columns, present_columns, spec.totals)?;

        let truncated = rows.keys.len() > most_rows || columns.keys.len() > most_columns;
        rows.keys.truncate(most_rows);
        columns.keys.truncate(most_columns);

        let grand: Key = (rows.grand(), columns.grand());

        let values = titles(spec, &groups);
        let matrix = Matrix::new(groups, grand);

        let row_previous = rows.previous_all();
        let column_previous = columns.previous_all();
        let along_rows = coded.columns.is_empty();

        let mut cells = Vec::with_capacity(rows.keys.len());

        for (r, row) in rows.keys.iter().enumerate() {
            let mut line = Vec::with_capacity(columns.keys.len() * shows.len());

            for (c, column) in columns.keys.iter().enumerate() {
                let previous = match along_rows {
                    true => row_previous[r].map(|p| (p, *column)),
                    false => column_previous[c].map(|p| (*row, p)),
                };

                for (at, show) in shows.iter().enumerate() {
                    line.push(matrix.cell(show, at, (*row, *column), previous));
                }
            }

            cells.push(line);
        }

        Ok(Pivot {
            rows: rows.headers(),
            columns: columns.headers(),
            values,
            cells,
            truncated,
        })
    }
}
