use std::collections::{HashMap, HashSet};

use crate::store::{Cell, Column, Kind, Table};

const SAMPLE: usize = 200;
const TOP: usize = 6;
const DRIFT: f64 = 0.1;
const PARTS: usize = 3;
const LABELS: usize = 8;
const HINTS: [&str; 6] = ["id", "key", "code", "uuid", "ref", "sku"];
const SCALE: f64 = 1e9;
const SEPARATOR: char = '\u{1f}';

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub key: Vec<String>,
    pub column: String,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Retyped {
    pub column: String,
    pub before: Kind,
    pub after: Kind,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub rows: usize,
    pub nulls: usize,
    pub mean: Option<f64>,
    pub deviation: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub top: Vec<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    pub column: String,
    pub before: Summary,
    pub after: Summary,
    pub shift: f64,
    pub drifted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    pub count: usize,
    pub sample: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diff {
    pub key: Vec<String>,
    pub added: Rows,
    pub removed: Rows,
    pub changed: usize,
    pub cells: usize,
    pub changes: Vec<Change>,
    pub columns_added: Vec<String>,
    pub columns_removed: Vec<String>,
    pub retyped: Vec<Retyped>,
    pub spreads: Vec<Spread>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.added.count == 0
            && self.removed.count == 0
            && self.changed == 0
            && self.columns_added.is_empty()
            && self.columns_removed.is_empty()
            && self.retyped.is_empty()
    }
}

fn text(cell: Cell<'_>) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Number(n) if n.abs() < SCALE => format!("{}", (n * SCALE).round() / SCALE),
        cell => cell.to_string(),
    }
}

fn identity(cell: Cell<'_>) -> String {
    match cell {
        Cell::Date(ms, _) => format!("{ms}"),
        cell => text(cell),
    }
}

fn common<'a>(before: &'a Table, after: &'a Table) -> Vec<&'a str> {
    before
        .names()
        .iter()
        .filter(|name| after.column(name).is_some())
        .map(String::as_str)
        .collect()
}

fn unique(table: &Table, columns: &[&str]) -> Option<HashSet<String>> {
    let mut seen = HashSet::with_capacity(table.shape().0);
    (0..table.shape().0)
        .all(|row| {
            let print = fingerprint(table, columns, row);
            !print.chars().all(|c| c == SEPARATOR) && seen.insert(print)
        })
        .then_some(seen)
}

fn overlap(before: &Table, after: &Table, columns: &[&str]) -> Option<usize> {
    let left = unique(before, columns)?;
    let right = unique(after, columns)?;
    Some(left.intersection(&right).count())
}

fn combinations<'a>(names: &[&'a str], size: usize) -> Vec<Vec<&'a str>> {
    match size {
        0 => vec![Vec::new()],
        _ => (0..names.len())
            .flat_map(|at| {
                combinations(&names[at + 1..], size - 1)
                    .into_iter()
                    .map(move |mut rest| {
                        rest.insert(0, names[at]);
                        rest
                    })
            })
            .collect(),
    }
}

pub(crate) fn named(name: &str) -> bool {
    name.ends_with("Id")
        || name.ends_with("ID")
        || name
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| HINTS.contains(&word.to_lowercase().as_str()))
}

fn whole(table: &Table, name: &str) -> bool {
    table
        .column(name)
        .filter(|column| column.kind() == Kind::Numeric)
        .and_then(Column::numbers)
        .is_some_and(|values| values.iter().all(|v| v.fract() == 0.0))
}

pub fn key(before: &Table, after: &Table) -> Vec<String> {
    let names = common(before, after);
    let pick = |test: &dyn Fn(&str) -> bool| -> Vec<Vec<&str>> {
        names
            .iter()
            .copied()
            .filter(|name| before.kind(name) != Some(Kind::Empty) && test(name))
            .map(|name| vec![name])
            .collect()
    };
    let label = |name: &str| matches!(before.kind(name), Some(Kind::Categorical | Kind::Date));
    let labels: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| label(name))
        .take(LABELS)
        .collect();
    let composite = (2..=PARTS.min(labels.len())).flat_map(|size| combinations(&labels, size));
    pick(&named)
        .into_iter()
        .chain(pick(&label))
        .chain(composite)
        .chain(pick(&|name| whole(before, name)))
        .filter_map(|columns| overlap(before, after, &columns).map(|shared| (shared, columns)))
        .fold(
            None,
            |best: Option<(usize, Vec<&str>)>, (shared, columns)| match &best {
                Some((top, _)) if *top >= shared => best,
                _ => Some((shared, columns)),
            },
        )
        .map(|(_, columns)| columns.into_iter().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn sample(rows: &[usize]) -> Rows {
    Rows {
        count: rows.len(),
        sample: rows.iter().take(SAMPLE).copied().collect(),
    }
}

fn fingerprint(table: &Table, columns: &[&str], row: usize) -> String {
    columns
        .iter()
        .filter_map(|name| table.column(name))
        .map(|column| identity(column.cell(row)))
        .collect::<Vec<_>>()
        .join(&SEPARATOR.to_string())
}

fn unkeyed(before: &Table, after: &Table, columns: &[&str]) -> (Vec<usize>, Vec<usize>) {
    let mut left: HashMap<String, Vec<usize>> = HashMap::new();
    (0..before.shape().0).for_each(|row| {
        left.entry(fingerprint(before, columns, row))
            .or_default()
            .push(row)
    });
    let mut added = Vec::new();
    (0..after.shape().0).for_each(
        |row| match left.get_mut(&fingerprint(after, columns, row)) {
            Some(rows) if !rows.is_empty() => {
                rows.remove(0);
            }
            _ => added.push(row),
        },
    );
    let mut removed: Vec<usize> = left.into_values().flatten().collect();
    removed.sort_unstable();
    (added, removed)
}

fn index(table: &Table, key: &[&str]) -> HashMap<String, usize> {
    (0..table.shape().0)
        .map(|row| (fingerprint(table, key, row), row))
        .collect()
}

fn parts(table: &Table, key: &[&str], row: usize) -> Vec<String> {
    key.iter()
        .filter_map(|name| table.column(name))
        .map(|column| text(column.cell(row)))
        .collect()
}

fn same(a: &Cell<'_>, b: &Cell<'_>) -> bool {
    match (a, b) {
        (Cell::Number(x), Cell::Number(y)) => {
            x == y || (x - y).abs() <= f64::EPSILON * x.abs().max(1.0)
        }
        (Cell::Date(x, _), Cell::Date(y, _)) => x == y,
        (a, b) => text(a.clone()) == text(b.clone()),
    }
}

fn keyed(before: &Table, after: &Table, key: &[&str], columns: &[&str], diff: &mut Diff) {
    let (old, new) = (index(before, key), index(after, key));
    let mut added: Vec<usize> = new
        .iter()
        .filter(|(value, _)| !old.contains_key(*value))
        .map(|(_, row)| *row)
        .collect();
    let mut removed: Vec<usize> = old
        .iter()
        .filter(|(value, _)| !new.contains_key(*value))
        .map(|(_, row)| *row)
        .collect();
    added.sort_unstable();
    removed.sort_unstable();
    diff.added = sample(&added);
    diff.removed = sample(&removed);
    let mut matched: Vec<(usize, usize)> = old
        .iter()
        .filter_map(|(value, row)| new.get(value).map(|other| (*row, *other)))
        .collect();
    matched.sort_unstable();
    for (row, other) in matched {
        let changes: Vec<Change> = columns
            .iter()
            .filter(|name| !key.contains(name))
            .filter_map(|name| {
                let (x, y) = (
                    before.column(name)?.cell(row),
                    after.column(name)?.cell(other),
                );
                (!same(&x, &y)).then(|| Change {
                    key: parts(before, key, row),
                    column: (*name).to_owned(),
                    before: text(x),
                    after: text(y),
                })
            })
            .collect();
        diff.changed += usize::from(!changes.is_empty());
        diff.cells += changes.len();
        let room = SAMPLE.saturating_sub(diff.changes.len());
        diff.changes.extend(changes.into_iter().take(room));
    }
}

fn summary(column: &Column) -> Summary {
    let rows = column.len();
    let nulls = (0..rows)
        .filter(|row| matches!(column.cell(*row), Cell::Empty))
        .count();
    let mut summary = Summary {
        rows,
        nulls,
        ..Summary::default()
    };
    match column.numbers().or_else(|| column.ordinals()) {
        Some(values) => {
            let present: Vec<f64> = (0..rows)
                .filter(|row| !matches!(column.cell(*row), Cell::Empty))
                .map(|row| values[row])
                .filter(|v| v.is_finite())
                .collect();
            let n = present.len() as f64;
            if n > 0.0 {
                let mean = present.iter().sum::<f64>() / n;
                let variance = present.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
                summary.mean = Some(mean);
                summary.deviation = Some(variance.sqrt());
                summary.min = present.iter().copied().reduce(f64::min);
                summary.max = present.iter().copied().reduce(f64::max);
            }
        }
        None => {
            let mut counts: HashMap<String, usize> = HashMap::new();
            (0..rows)
                .map(|row| column.cell(row))
                .filter(|cell| !matches!(cell, Cell::Empty))
                .for_each(|cell| *counts.entry(text(cell)).or_default() += 1);
            let present = (rows - nulls).max(1) as f64;
            let mut top: Vec<(String, f64)> = counts
                .into_iter()
                .map(|(value, count)| (value, count as f64 / present))
                .collect();
            top.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            summary.top = top;
        }
    }
    summary
}

fn distance(before: &Summary, after: &Summary) -> f64 {
    match (before.mean, after.mean) {
        (Some(a), Some(b)) => match before.deviation.filter(|d| *d > 0.0) {
            Some(deviation) => (b - a).abs() / deviation,
            None => f64::from(u8::from(a != b)),
        },
        _ => {
            let shares = |summary: &Summary| -> HashMap<String, f64> {
                summary.top.iter().cloned().collect()
            };
            let (p, q) = (shares(before), shares(after));
            let names: HashSet<&String> = p.keys().chain(q.keys()).collect();
            names
                .into_iter()
                .map(|name| (p.get(name).unwrap_or(&0.0) - q.get(name).unwrap_or(&0.0)).abs())
                .sum::<f64>()
                / 2.0
        }
    }
}

fn spreads(before: &Table, after: &Table, columns: &[&str]) -> Vec<Spread> {
    columns
        .iter()
        .filter_map(|name| {
            let (a, b) = (before.column(name)?, after.column(name)?);
            let (mut left, mut right) = (summary(a), summary(b));
            let null_shift = (right.nulls as f64 / right.rows.max(1) as f64
                - left.nulls as f64 / left.rows.max(1) as f64)
                .abs();
            let shift = distance(&left, &right).max(null_shift);
            left.top.truncate(TOP);
            right.top.truncate(TOP);
            Some(Spread {
                column: (*name).to_owned(),
                before: left,
                after: right,
                shift,
                drifted: shift > DRIFT,
            })
        })
        .collect()
}

pub fn compare(before: &Table, after: &Table, wanted: &[&str]) -> Diff {
    let columns = common(before, after);
    let mut diff = Diff {
        columns_added: after
            .names()
            .iter()
            .filter(|name| before.column(name).is_none())
            .cloned()
            .collect(),
        columns_removed: before
            .names()
            .iter()
            .filter(|name| after.column(name).is_none())
            .cloned()
            .collect(),
        retyped: columns
            .iter()
            .filter_map(|name| {
                let (a, b) = (before.kind(name)?, after.kind(name)?);
                (a != b).then(|| Retyped {
                    column: (*name).to_owned(),
                    before: a,
                    after: b,
                })
            })
            .collect(),
        key: match !wanted.is_empty() && wanted.iter().all(|name| columns.contains(name)) {
            true => wanted.iter().map(|name| (*name).to_owned()).collect(),
            false => key(before, after),
        },
        ..Diff::default()
    };
    let key = diff.key.clone();
    let key: Vec<&str> = key.iter().map(String::as_str).collect();
    match key.is_empty() {
        false => keyed(before, after, &key, &columns, &mut diff),
        true => {
            let (added, removed) = unkeyed(before, after, &columns);
            diff.added = sample(&added);
            diff.removed = sample(&removed);
        }
    }
    diff.spreads = spreads(before, after, &columns);
    diff
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(header: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(header.iter().copied());
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    #[test]
    fn finds_added_removed_and_changed_rows_by_a_detected_key() {
        let before = table(
            &["id", "city", "sales"],
            &[
                &["1", "paris", "3"],
                &["2", "lyon", "5"],
                &["3", "nice", "7"],
            ],
        );
        let after = table(
            &["id", "city", "sales", "note"],
            &[
                &["1", "paris", "4"],
                &["3", "nice", "7"],
                &["4", "metz", "9"],
            ],
        );
        let diff = compare(&before, &after, &[]);
        assert_eq!(diff.key, vec!["id".to_owned()]);
        assert_eq!(
            diff.added,
            Rows {
                count: 1,
                sample: vec![2]
            }
        );
        assert_eq!(
            diff.removed,
            Rows {
                count: 1,
                sample: vec![1]
            }
        );
        assert_eq!(diff.changed, 1);
        assert_eq!(diff.cells, 1);
        assert_eq!(
            diff.changes[0],
            Change {
                key: vec!["1".into()],
                column: "sales".into(),
                before: "3".into(),
                after: "4".into()
            }
        );
        assert_eq!(diff.columns_added, vec!["note".to_owned()]);
        assert!(!diff.is_empty());
        assert!(compare(&before, &before, &[]).is_empty());
    }

    #[test]
    fn without_a_key_rows_are_matched_as_a_whole() {
        let before = table(&["city"], &[&["paris"], &["paris"], &["lyon"]]);
        let after = table(&["city"], &[&["paris"], &["lyon"], &["lyon"]]);
        let diff = compare(&before, &after, &[]);
        assert!(diff.key.is_empty());
        assert_eq!(
            diff.added,
            Rows {
                count: 1,
                sample: vec![2]
            }
        );
        assert_eq!(
            diff.removed,
            Rows {
                count: 1,
                sample: vec![1]
            }
        );
    }

    #[test]
    fn reports_type_changes_and_distribution_drift() {
        let before = table(
            &["code", "sales", "region"],
            &[
                &["a", "10", "north"],
                &["b", "12", "north"],
                &["c", "11", "south"],
                &["d", "13", "south"],
            ],
        );
        let after = table(
            &["code", "sales", "region"],
            &[
                &["1", "40", "north"],
                &["2", "42", "north"],
                &["3", "41", "north"],
                &["4", "", "north"],
            ],
        );
        let diff = compare(&before, &after, &["code"]);
        assert_eq!(
            diff.retyped,
            vec![Retyped {
                column: "code".into(),
                before: Kind::Categorical,
                after: Kind::Numeric
            }]
        );
        let sales = diff.spreads.iter().find(|s| s.column == "sales").unwrap();
        assert!(sales.drifted && sales.shift > 10.0);
        assert_eq!(sales.after.nulls, 1);
        let region = diff.spreads.iter().find(|s| s.column == "region").unwrap();
        assert!((region.shift - 0.5).abs() < 1e-9);
        assert_eq!(region.after.top, vec![("north".to_owned(), 1.0)]);
    }

    #[test]
    fn detects_a_composite_key_when_no_single_column_is_unique() {
        let before = table(
            &["store", "month", "sales"],
            &[
                &["north", "jan", "3"],
                &["north", "feb", "5"],
                &["south", "jan", "7"],
                &["south", "feb", "8"],
            ],
        );
        let after = table(
            &["store", "month", "sales"],
            &[
                &["north", "jan", "3"],
                &["north", "feb", "6"],
                &["south", "jan", "7"],
                &["east", "jan", "2"],
            ],
        );
        let diff = compare(&before, &after, &[]);
        assert_eq!(diff.key, vec!["store".to_owned(), "month".to_owned()]);
        assert_eq!(diff.added.count, 1);
        assert_eq!(diff.removed.count, 1);
        assert_eq!(diff.changed, 1);
        assert_eq!(
            diff.changes[0].key,
            vec!["north".to_owned(), "feb".to_owned()]
        );
        let forced = compare(&before, &after, &["store", "month"]);
        assert_eq!(forced.key, diff.key);
        let ignored = compare(&before, &after, &["store", "nothing"]);
        assert_eq!(ignored.key, diff.key);
    }

    #[test]
    fn prefers_the_key_that_matches_the_most_rows() {
        let before = table(
            &["code", "name", "sales"],
            &[
                &["a", "Paris", "1"],
                &["b", "Lyon", "2"],
                &["c", "Nice", "3"],
            ],
        );
        let after = table(
            &["code", "name", "sales"],
            &[
                &["A", "Paris", "1"],
                &["B", "Lyon", "2"],
                &["C", "Nice", "4"],
            ],
        );
        let diff = compare(&before, &after, &[]);
        assert_eq!(diff.key, vec!["name".to_owned()]);
        assert_eq!((diff.changed, diff.cells), (3, 4));
        assert_eq!(diff.added.count, 0);
    }
}
