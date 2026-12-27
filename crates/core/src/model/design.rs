use std::{collections::BTreeMap, ops::Range};

use serde::{Deserialize, Serialize};

use super::folds::Split;
use crate::store::{Column, Table};

pub const LIMIT: usize = 10_000;
const LEVELS: usize = 8;
const CLASSES: usize = 20;
const COPY: f64 = 0.999;
const UNIQUE: f64 = 0.5;
const FEWEST: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Task {
    Regression,
    Classification,
}

impl Task {
    pub fn id(self) -> &'static str {
        match self {
            Task::Regression => "regression",
            Task::Classification => "classification",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "levels")]
pub enum Encoding {
    Number,
    Levels(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Input {
    pub name: String,
    pub encoding: Encoding,
    #[serde(skip)]
    pub features: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Excluded {
    pub column: String,
    pub reason: String,
}

impl Excluded {
    fn new(column: &str, reason: &str) -> Self {
        Self {
            column: column.into(),
            reason: reason.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub task: Task,
    pub target: String,
    pub y: Vec<f64>,
    pub classes: Vec<String>,
    pub x: Vec<f64>,
    pub width: usize,
    pub inputs: Vec<Input>,
    pub excluded: Vec<Excluded>,
    pub order: Option<String>,
    pub source: Vec<u32>,
    pub total: usize,
}

#[derive(Debug, PartialEq)]
pub struct Refusal(pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn refuse<T>(text: String) -> Result<T, Refusal> {
    Err(Refusal(text))
}

fn order(table: &Table, target: &str) -> Option<(String, Vec<f64>)> {
    table
        .columns()
        .filter(|(name, _)| *name != target)
        .find_map(|(name, column)| match column {
            Column::Date(values, validity, _) if validity.nulls() * 2 < validity.len() => {
                let keys = (0..values.len())
                    .map(|r| match validity.get(r) {
                        true => values[r],
                        false => f64::INFINITY,
                    })
                    .collect();

                Some((name.to_string(), keys))
            }
            _ => None,
        })
}

fn rows(target: &Column, keys: Option<&[f64]>) -> (Vec<u32>, usize) {
    let mut kept: Vec<u32> = (0..target.len() as u32)
        .filter(|&r| target.validity().get(r as usize))
        .filter(|&r| target.numbers().map_or(true, |v| v[r as usize].is_finite()))
        .collect();

    if let Some(keys) = keys {
        kept.sort_by(|a, b| {
            keys[*a as usize]
                .total_cmp(&keys[*b as usize])
                .then(a.cmp(b))
        });
    }

    let total = kept.len();
    let step = total.div_ceil(LIMIT).max(1);
    let sampled = kept.into_iter().step_by(step).collect();

    (sampled, total)
}

fn answers(target: &Column, rows: &[u32], task: Task) -> Result<(Vec<f64>, Vec<String>), Refusal> {
    let cell = |r: u32| target.cell(r as usize).to_string();

    match (task, target.numbers()) {
        (Task::Regression, Some(values)) => Ok((
            rows.iter().map(|&r| values[r as usize]).collect(),
            Vec::new(),
        )),
        (Task::Regression, None) => refuse(
            "a regression needs a number column as its target: choose one, or set the task to classification"
                .into(),
        ),
        (Task::Classification, _) => {
            let mut classes: Vec<String> = rows.iter().map(|&r| cell(r)).collect();
            classes.sort();
            classes.dedup();

            if classes.len() < 2 {
                return refuse(
                    "the target holds a single value, so there is nothing to predict: choose another column"
                        .into(),
                );
            }

            if classes.len() > CLASSES {
                return refuse(format!(
                    "the target has {} different values and a classification takes at most {CLASSES}: group them, or choose a number column for a regression",
                    classes.len()
                ));
            }

            let codes: BTreeMap<&str, f64> = classes
                .iter()
                .enumerate()
                .map(|(i, c)| (c.as_str(), i as f64))
                .collect();

            let y = rows.iter().map(|&r| codes[cell(r).as_str()]).collect();

            Ok((y, classes.clone()))
        }
    }
}

fn guess(target: &Column, rows: &[u32]) -> Task {
    let Some(values) = target.numbers() else {
        return Task::Classification;
    };

    let mut seen: Vec<f64> = rows
        .iter()
        .map(|&r| values[r as usize])
        .take(LIMIT)
        .collect();
    seen.sort_by(f64::total_cmp);
    seen.dedup();

    match seen.len() <= 2 {
        true => Task::Classification,
        false => Task::Regression,
    }
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let pairs: Vec<(f64, f64)> = a
        .iter()
        .zip(b)
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(x, y)| (*x, *y))
        .collect();

    let n = pairs.len() as f64;
    let (mx, my) = pairs
        .iter()
        .fold((0.0, 0.0), |(sx, sy), (x, y)| (sx + x / n, sy + y / n));

    let (xy, xx, yy) = pairs.iter().fold((0.0, 0.0, 0.0), |(xy, xx, yy), (x, y)| {
        (
            xy + (x - mx) * (y - my),
            xx + (x - mx).powi(2),
            yy + (y - my).powi(2),
        )
    });

    match xx * yy > 0.0 {
        true => xy / (xx * yy).sqrt(),
        false => 0.0,
    }
}

fn counter(values: &[f64], rows: &[u32]) -> bool {
    let picked: Vec<f64> = rows.iter().map(|&r| values[r as usize]).collect();

    picked.len() > FEWEST
        && picked.iter().all(|v| v.fract() == 0.0)
        && picked.windows(2).all(|w| w[1] > w[0])
}

fn decides(codes: &[u32], y: &[f64]) -> bool {
    let mut seen: BTreeMap<u32, f64> = BTreeMap::new();

    let pure = codes
        .iter()
        .zip(y)
        .all(|(code, class)| *seen.entry(*code).or_insert(*class) == *class);

    pure && seen.len() >= 2 && seen.len() * 2 < codes.len()
}

struct Builder<'a> {
    table: &'a Table,
    rows: &'a [u32],
    task: Task,
    y: &'a [f64],
    inputs: Vec<Input>,
    excluded: Vec<Excluded>,
    lanes: Vec<Vec<f64>>,
}

impl Builder<'_> {
    fn numeric(&mut self, name: &str, values: &[f64], validity: &crate::store::Validity) {
        let lane: Vec<f64> = self
            .rows
            .iter()
            .map(|&r| match validity.get(r as usize) {
                true => values[r as usize],
                false => f64::NAN,
            })
            .collect();

        if counter(values, self.rows) {
            return self.excluded.push(Excluded::new(name, "a row number"));
        }

        if self.task == Task::Regression && pearson(&lane, self.y).abs() >= COPY {
            return self
                .excluded
                .push(Excluded::new(name, "a near copy of the target"));
        }

        self.push(name, Encoding::Number, vec![lane]);
    }

    fn text(&mut self, name: &str, column: &Column) {
        let codes: Vec<u32> = self
            .rows
            .iter()
            .map(|&r| match column.validity().get(r as usize) {
                true => match column {
                    Column::Text(codes, ..) => codes[r as usize],
                    _ => u32::MAX,
                },
                false => u32::MAX,
            })
            .collect();

        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();

        codes
            .iter()
            .filter(|c| **c != u32::MAX)
            .for_each(|c| *counts.entry(*c).or_default() += 1);

        if counts.len() > FEWEST && counts.len() as f64 > codes.len() as f64 * UNIQUE {
            return self.excluded.push(Excluded::new(
                name,
                "an identifier, almost one value per row",
            ));
        }

        if self.task == Task::Classification && decides(&codes, self.y) {
            return self
                .excluded
                .push(Excluded::new(name, "decides the target on its own"));
        }

        let mut ranked: Vec<(u32, usize)> = counts.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked.truncate(LEVELS);

        let dictionary = column.dictionary();
        let named = |code: u32| dictionary.and_then(|d| d.get(code)).unwrap_or_default();

        let lanes = ranked
            .iter()
            .map(|(level, _)| {
                codes
                    .iter()
                    .map(|c| if c == level { 1.0 } else { 0.0 })
                    .collect()
            })
            .collect();

        let levels = ranked
            .iter()
            .map(|(code, _)| named(*code).to_string())
            .collect();

        self.push(name, Encoding::Levels(levels), lanes);
    }

    fn push(&mut self, name: &str, encoding: Encoding, lanes: Vec<Vec<f64>>) {
        let start = self.lanes.len();
        self.lanes.extend(lanes);

        self.inputs.push(Input {
            name: name.into(),
            encoding,
            features: start..self.lanes.len(),
        });
    }

    fn matrix(&self) -> Vec<f64> {
        (0..self.rows.len())
            .flat_map(|r| self.lanes.iter().map(move |lane| lane[r]))
            .collect()
    }
}

impl Design {
    pub fn new(table: &Table, target: &str, task: Option<Task>) -> Result<Self, Refusal> {
        let Some(column) = table.column(target) else {
            return refuse(format!(
                "no column named {target}: choose one of {}",
                table.names().join(", ")
            ));
        };

        if matches!(column, Column::Date(..)) {
            return refuse(
                "a date cannot be the target of a first model: choose a number or a text column"
                    .into(),
            );
        }

        let ordered = order(table, target);
        let (picked, total) = rows(column, ordered.as_ref().map(|(_, k)| k.as_slice()));

        if picked.len() < FEWEST {
            return refuse(format!(
                "the target has {} filled rows and a model needs at least {FEWEST}: add rows or choose another column",
                picked.len()
            ));
        }

        let task = task.unwrap_or_else(|| guess(column, &picked));
        let (y, classes) = answers(column, &picked, task)?;

        let mut builder = Builder {
            table,
            rows: &picked,
            task,
            y: &y,
            inputs: Vec::new(),
            excluded: Vec::new(),
            lanes: Vec::new(),
        };

        builder
            .table
            .columns()
            .filter(|(name, _)| *name != target)
            .for_each(|(name, column)| match column {
                _ if column.validity().nulls() == column.len() => {
                    builder.excluded.push(Excluded::new(name, "empty"))
                }
                Column::Numeric(values, validity) => builder.numeric(name, values, validity),
                Column::Text(..) => builder.text(name, column),
                Column::Date(..) => {
                    let used = ordered.as_ref().is_some_and(|(o, _)| o == name);
                    let reason = if used { "orders the folds" } else { "a date" };
                    builder.excluded.push(Excluded::new(name, reason))
                }
            });

        if builder.lanes.is_empty() {
            let reasons: Vec<String> = builder
                .excluded
                .iter()
                .map(|left| format!("{} ({})", left.column, left.reason))
                .collect();

            return refuse(format!(
                "no column is left to learn from, add one that describes the target. Left out: {}",
                reasons.join(", ")
            ));
        }

        Ok(Self {
            task,
            target: target.into(),
            x: builder.matrix(),
            width: builder.lanes.len(),
            inputs: builder.inputs,
            excluded: builder.excluded,
            y,
            classes,
            order: ordered.map(|(name, _)| name),
            source: picked,
            total,
        })
    }

    pub fn rows(&self) -> usize {
        self.y.len()
    }

    pub fn row(&self, row: usize) -> &[f64] {
        &self.x[row * self.width..(row + 1) * self.width]
    }

    pub fn split(&self) -> Split {
        match self.order {
            Some(_) => Split::Time,
            None => Split::Shuffled,
        }
    }

    pub fn outputs(&self) -> usize {
        self.classes.len().max(1)
    }

    pub fn sampled(&self) -> bool {
        self.rows() < self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::table;

    #[test]
    fn encodes_numbers_and_levels_and_leaves_out_leaks() {
        let data = table(
            &["id", "region", "size", "copy", "code", "price"],
            (0..60).map(|i| {
                vec![
                    i.to_string(),
                    ["north", "south", "east"][i % 3].into(),
                    (i % 7).to_string(),
                    (i * 2).to_string(),
                    format!("c{i}"),
                    (i * 2 + 1).to_string(),
                ]
            }),
        );

        let design = Design::new(&data, "price", None).unwrap();
        let names: Vec<_> = design.inputs.iter().map(|i| i.name.as_str()).collect();
        let left: Vec<_> = design.excluded.iter().map(|e| e.column.as_str()).collect();

        assert_eq!(design.task, Task::Regression);
        assert_eq!(names, ["region", "size"]);
        assert_eq!(left, ["id", "copy", "code"]);
        assert_eq!(design.width, 4);
        assert_eq!(design.row(1), [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(design.split(), Split::Shuffled);
    }

    #[test]
    fn orders_rows_by_date_and_reads_classes() {
        let data = table(
            &["day", "churn", "spend"],
            (0..40).rev().map(|i| {
                vec![
                    format!("2024-{:02}-{:02}", 1 + i / 28, 1 + i % 28),
                    ["yes", "no"][i % 2].into(),
                    (i * 3 % 11).to_string(),
                ]
            }),
        );

        let design = Design::new(&data, "churn", None).unwrap();

        assert_eq!(design.task, Task::Classification);
        assert_eq!(design.classes, ["no", "yes"]);
        assert_eq!(design.order.as_deref(), Some("day"));
        assert_eq!(design.split(), Split::Time);
        assert_eq!(design.excluded[0].reason, "orders the folds");
        assert!(Design::new(&data, "day", None).is_err());
        assert!(Design::new(&data, "nope", None).is_err());
    }
}
