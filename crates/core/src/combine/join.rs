use std::collections::HashMap;

use crate::store::{Column, ColumnBuilder, Table};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pairing {
    Every,
    Once,
    Never,
}

pub struct Join(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub bool,
    pub bool,
    pub Pairing,
);

inventory::collect!(Join);

impl Join {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn keeps_left(&self) -> bool {
        self.3
    }

    pub fn keeps_right(&self) -> bool {
        self.4
    }

    pub fn pairing(&self) -> Pairing {
        self.5
    }

    pub fn widens(&self) -> bool {
        self.5 == Pairing::Every
    }

    pub fn all() -> Vec<&'static Join> {
        let mut all: Vec<_> = inventory::iter::<Join>.into_iter().collect();
        all.sort_by_key(|j| j.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Join> {
        inventory::iter::<Join>.into_iter().find(|j| j.id() == id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Keys {
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub trim: bool,
    pub fold: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Diagnosis {
    pub left_rows: usize,
    pub right_rows: usize,
    pub matched_left: usize,
    pub unmatched_left: usize,
    pub matched_right: usize,
    pub unmatched_right: usize,
    pub duplicated_keys: usize,
    pub fanned_rows: usize,
    pub rows: usize,
}

pub type Pair = (Option<u32>, Option<u32>);

pub struct Matches {
    hits: Vec<Vec<u32>>,
    right_rows: usize,
    duplicated: usize,
}

fn columns<'a>(table: &'a Table, names: &[String]) -> Result<Vec<&'a Column>, String> {
    names
        .iter()
        .map(|name| {
            table
                .column(name)
                .ok_or_else(|| format!("no column named {name}"))
        })
        .collect()
}

pub(crate) fn key(columns: &[&Column], row: usize, keys: &Keys) -> Option<String> {
    let mut text = String::new();
    for (at, column) in columns.iter().enumerate() {
        if !column.validity().get(row) {
            return None;
        }
        let cell = column.cell(row).to_string();
        let cell = match keys.trim {
            true => cell.trim().to_owned(),
            false => cell,
        };
        if at > 0 {
            text.push('\u{1f}');
        }
        match keys.fold {
            true => text.push_str(&cell.to_lowercase()),
            false => text.push_str(&cell),
        }
    }
    Some(text)
}

impl Matches {
    pub fn find(left: &Table, right: &Table, keys: &Keys) -> Result<Self, String> {
        if keys.left.is_empty() || keys.left.len() != keys.right.len() {
            return Err("pick as many key columns on each side".into());
        }
        let (on_left, on_right) = (columns(left, &keys.left)?, columns(right, &keys.right)?);
        let mut index: HashMap<String, Vec<u32>> = HashMap::new();
        (0..right.shape().0).for_each(|row| {
            if let Some(found) = key(&on_right, row, keys) {
                index.entry(found).or_default().push(row as u32);
            }
        });
        let duplicated = index.values().filter(|rows| rows.len() > 1).count();
        let hits = (0..left.shape().0)
            .map(|row| {
                key(&on_left, row, keys)
                    .and_then(|found| index.get(&found).cloned())
                    .unwrap_or_default()
            })
            .collect();
        Ok(Self {
            hits,
            right_rows: right.shape().0,
            duplicated,
        })
    }

    pub fn pairs(&self, join: &Join) -> Vec<Pair> {
        let mut seen = vec![false; self.right_rows];
        let mut pairs: Vec<Pair> = Vec::new();
        self.hits.iter().enumerate().for_each(|(row, hits)| {
            let row = Some(row as u32);
            hits.iter().for_each(|hit| seen[*hit as usize] = true);
            match (hits.is_empty(), join.pairing()) {
                (true, _) if join.keeps_left() => pairs.push((row, None)),
                (true, _) => {}
                (false, Pairing::Every) => pairs.extend(hits.iter().map(|hit| (row, Some(*hit)))),
                (false, Pairing::Once) => pairs.push((row, None)),
                (false, Pairing::Never) => {}
            }
        });
        if join.keeps_right() {
            pairs.extend(
                (0..self.right_rows)
                    .filter(|row| !seen[*row])
                    .map(|row| (None, Some(row as u32))),
            );
        }
        if join.keeps_right() && !join.keeps_left() {
            pairs.sort_by_key(|pair| pair.1);
        }
        pairs
    }

    pub fn diagnose(&self, join: &Join) -> Diagnosis {
        let matched_left = self.hits.iter().filter(|hits| !hits.is_empty()).count();
        let mut seen = vec![false; self.right_rows];
        self.hits
            .iter()
            .flatten()
            .for_each(|hit| seen[*hit as usize] = true);
        let matched_right = seen.iter().filter(|s| **s).count();
        Diagnosis {
            left_rows: self.hits.len(),
            right_rows: self.right_rows,
            matched_left,
            unmatched_left: self.hits.len() - matched_left,
            matched_right,
            unmatched_right: self.right_rows - matched_right,
            duplicated_keys: self.duplicated,
            fanned_rows: self
                .hits
                .iter()
                .map(|hits| hits.len().saturating_sub(1))
                .sum(),
            rows: self.pairs(join).len(),
        }
    }
}

fn coalesce(left: &Column, right: &Column, pairs: &[Pair]) -> Column {
    let mut builder = ColumnBuilder::default();
    pairs.iter().for_each(|pair| {
        let cell = match pair {
            (Some(row), _) => left.cell(*row as usize),
            (None, Some(row)) => right.cell(*row as usize),
            (None, None) => crate::store::Cell::Empty,
        };
        builder.push(cell);
    });
    builder.finish()
}

pub fn join(left: &Table, right: &Table, keys: &Keys, join: &Join) -> Result<Table, String> {
    let pairs = Matches::find(left, right, keys)?.pairs(join);
    Ok(assemble(left, right, keys, join, &pairs))
}

pub fn assemble(left: &Table, right: &Table, keys: &Keys, join: &Join, pairs: &[Pair]) -> Table {
    let rows: Vec<Option<u32>> = pairs.iter().map(|p| p.0).collect();
    let others: Vec<Option<u32>> = pairs.iter().map(|p| p.1).collect();
    let mut names: Vec<String> = left.names().to_vec();
    let mut built: Vec<Column> = left
        .columns()
        .map(|(name, column)| {
            match (join.keeps_right(), keys.left.iter().position(|k| k == name)) {
                (true, Some(at)) => right.column(&keys.right[at]).map_or_else(
                    || column.pick(&rows),
                    |other| coalesce(column, other, pairs),
                ),
                _ => column.pick(&rows),
            }
        })
        .collect();
    if join.widens() {
        right
            .columns()
            .filter(|(name, _)| !keys.right.iter().any(|k| k == name))
            .for_each(|(name, column)| {
                let named = match names.iter().any(|n| n == name) {
                    true => format!("{name}_right"),
                    false => name.to_owned(),
                };
                names.push(named);
                built.push(column.pick(&others));
            });
    }
    Table::from_parts(names, built)
}

inventory::submit! { Join("left", "Left: every row of this dataset", 0, true, false, Pairing::Every) }
inventory::submit! { Join("inner", "Inner: matching rows only", 1, false, false, Pairing::Every) }
inventory::submit! { Join("right", "Right: every row of the other dataset", 2, false, true, Pairing::Every) }
inventory::submit! { Join("full", "Full: every row of both", 3, true, true, Pairing::Every) }
inventory::submit! { Join("anti", "Anti: rows without a match", 4, true, false, Pairing::Never) }
inventory::submit! { Join("semi", "Semi: rows with a match, once", 5, false, false, Pairing::Once) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, TableBuilder};

    fn table(names: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn orders() -> Table {
        table(
            &["id", "region", "amount"],
            &[
                &["1", "North", "10"],
                &["2", "south ", "20"],
                &["3", "East", "30"],
                &["4", "", "40"],
            ],
        )
    }

    fn managers() -> Table {
        table(
            &["region", "manager"],
            &[
                &["North", "Ada"],
                &["South", "Grace"],
                &["North", "Linus"],
                &["West", "Ken"],
            ],
        )
    }

    fn keys(trim: bool, fold: bool) -> Keys {
        Keys {
            left: vec!["region".into()],
            right: vec!["region".into()],
            trim,
            fold,
        }
    }

    fn cells(table: &Table, name: &str) -> Vec<String> {
        let column = table.column(name).unwrap();
        (0..column.len())
            .map(|r| match column.cell(r) {
                Cell::Empty => "-".into(),
                cell => cell.to_string(),
            })
            .collect()
    }

    fn joined(how: &str, trim: bool, fold: bool) -> Table {
        join(
            &orders(),
            &managers(),
            &keys(trim, fold),
            Join::find(how).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn joins_are_unique_and_ordered() {
        let ids: Vec<_> = Join::all().iter().map(|j| j.id()).collect();
        assert_eq!(ids, ["left", "inner", "right", "full", "anti", "semi"]);
    }

    #[test]
    fn matches_pandas_merge_for_every_kind() {
        let left = joined("left", false, false);
        assert_eq!(cells(&left, "id"), ["1", "1", "2", "3", "4"]);
        assert_eq!(cells(&left, "manager"), ["Ada", "Linus", "-", "-", "-"]);
        let inner = joined("inner", false, false);
        assert_eq!(cells(&inner, "manager"), ["Ada", "Linus"]);
        let right = joined("right", false, false);
        assert_eq!(cells(&right, "region"), ["North", "South", "North", "West"]);
        assert_eq!(cells(&right, "id"), ["1", "-", "1", "-"]);
        let full = joined("full", false, false);
        assert_eq!(full.shape(), (7, 4));
        assert_eq!(
            cells(&full, "region"),
            ["North", "North", "south", "East", "-", "South", "West"]
        );
        assert_eq!(cells(&joined("anti", false, false), "id"), ["2", "3", "4"]);
        let semi = joined("semi", false, false);
        assert_eq!(semi.names(), ["id", "region", "amount"]);
        assert_eq!(cells(&semi, "id"), ["1"]);
    }

    #[test]
    fn normalised_keys_match_case_and_spaces() {
        let inner = joined("inner", true, true);
        assert_eq!(cells(&inner, "manager"), ["Ada", "Linus", "Grace"]);
        assert_eq!(joined("inner", true, false).shape().0, 2);
    }

    #[test]
    fn the_diagnosis_counts_what_the_join_returns() {
        let matches = Matches::find(&orders(), &managers(), &keys(false, false)).unwrap();
        let diagnosis = matches.diagnose(Join::find("left").unwrap());
        assert_eq!(
            diagnosis,
            Diagnosis {
                left_rows: 4,
                right_rows: 4,
                matched_left: 1,
                unmatched_left: 3,
                matched_right: 2,
                unmatched_right: 2,
                duplicated_keys: 1,
                fanned_rows: 1,
                rows: 5,
            }
        );
        for how in Join::all() {
            assert_eq!(
                matches.diagnose(how).rows,
                join(&orders(), &managers(), &keys(false, false), how)
                    .unwrap()
                    .shape()
                    .0
            );
        }
    }

    #[test]
    fn names_clash_and_missing_keys_fail() {
        let mut builder = TableBuilder::new(["region", "amount"]);
        builder.push_row(["North", "5"]);
        let other = builder.finish();
        let both = join(
            &orders(),
            &other,
            &keys(false, false),
            Join::find("left").unwrap(),
        )
        .unwrap();
        assert_eq!(both.names(), ["id", "region", "amount", "amount_right"]);
        let wrong = Keys {
            left: vec!["nope".into()],
            right: vec!["region".into()],
            ..Keys::default()
        };
        assert!(Matches::find(&orders(), &other, &wrong).is_err());
        assert!(Matches::find(&orders(), &other, &Keys::default()).is_err());
    }
}
