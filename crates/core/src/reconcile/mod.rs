mod export;
mod suggest;

use std::collections::HashMap;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    combine::{key, Keys},
    store::{Cell, Column, Table},
};

pub use export::{export, listing};
pub use suggest::{suggest, Suggestion};

const NOISE: f64 = 1e-9;
const DIGITS: i32 = 12;
const SMALLEST: i32 = 300;
const HUNDRED: f64 = 100.0;
const BLANK: &str = "(empty)";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pair(pub String, pub String);

impl Pair {
    pub fn title(&self) -> String {
        match self.0 == self.1 {
            true => self.0.clone(),
            false => format!("{} / {}", self.0, self.1),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tolerance {
    pub amount: f64,
    pub percent: f64,
}

impl Tolerance {
    fn holds(&self, left: f64, right: f64) -> bool {
        let gap = (right - left).abs();
        let size = left.abs().max(right.abs());
        let allowed = self.amount.max(size * self.percent / HUNDRED);

        gap <= allowed + NOISE * size.max(1.0)
    }

    fn checked(&self) -> Result<(), String> {
        let sound = |value: f64| value.is_finite() && value >= 0.0;

        match sound(self.amount) && sound(self.percent) {
            true => Ok(()),
            false => Err("a tolerance is zero or more: type an amount such as 0.01".into()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub keys: Vec<Pair>,
    pub values: Vec<Pair>,
    pub by: Option<Pair>,
    pub tolerance: Tolerance,
    pub trim: bool,
    pub fold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Differs,
    Left,
    Right,
    Agrees,
}

impl Status {
    pub const BROKEN: [Status; 3] = [Status::Differs, Status::Left, Status::Right];

    pub fn label(self) -> &'static str {
        match self {
            Status::Differs => "differs",
            Status::Left => "only on the left",
            Status::Right => "only on the right",
            Status::Agrees => "agrees",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub status: Status,
    pub left: Option<usize>,
    pub right: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Empty {
    pub column: String,
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    pub rows: usize,
    pub keys: usize,
    pub repeated: usize,
    pub unkeyed: usize,
    pub first: Vec<u32>,
    pub sums: Vec<Vec<f64>>,
    pub empty: Vec<Empty>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Total {
    pub label: String,
    pub left: f64,
    pub right: f64,
    pub gap: f64,
    pub agrees: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub plan: Plan,
    pub left: Side,
    pub right: Side,
    pub entries: Vec<Entry>,
    pub totals: Vec<Total>,
    pub groups: Vec<Vec<Total>>,
}

impl Report {
    pub fn count(&self, status: Status) -> usize {
        self.entries.iter().filter(|e| e.status == status).count()
    }

    pub fn agrees(&self) -> bool {
        self.left.unkeyed == 0
            && self.right.unkeyed == 0
            && self.entries.iter().all(|e| e.status == Status::Agrees)
    }
}

struct Source<'a> {
    name: &'a str,
    table: &'a Table,
}

impl<'a> Source<'a> {
    fn column(&self, wanted: &str) -> Result<&'a Column, String> {
        self.table.column(wanted).ok_or_else(|| {
            format!(
                "{} has no column named {wanted}: choose one of {}",
                self.name,
                self.table.names().join(", ")
            )
        })
    }

    fn numbers(&self, wanted: &str) -> Result<(&'a Column, &'a [f64]), String> {
        let column = self.column(wanted)?;

        column
            .numbers()
            .map(|numbers| (column, numbers))
            .ok_or_else(|| {
                format!(
                    "{wanted} in {} is not a number: choose a number column, or clean it with Data > Clean",
                    self.name
                )
            })
    }

    fn keys(&self, names: &[&str], keys: &Keys) -> Result<Vec<Option<String>>, String> {
        let columns = names
            .iter()
            .map(|name| self.column(name))
            .collect::<Result<Vec<_>, _>>()?;

        Ok((0..self.table.shape().0)
            .into_par_iter()
            .map(|row| key(&columns, row, keys))
            .collect())
    }
}

fn filled(column: &Column, numbers: &[f64], row: usize) -> bool {
    column.validity().get(row) && numbers[row].is_finite()
}

fn value(column: &Column, numbers: &[f64], row: usize) -> f64 {
    match filled(column, numbers, row) {
        true => numbers[row],
        false => 0.0,
    }
}

fn empty(name: &str, column: &Column, numbers: &[f64]) -> Empty {
    let missing = |row: &usize| !filled(column, numbers, *row);

    Empty {
        column: name.to_owned(),
        count: (0..numbers.len()).filter(missing).count(),
    }
}

struct Grouped {
    index: HashMap<String, usize>,
    side: Side,
}

fn grouped(
    source: &Source,
    names: &[&str],
    values: &[&str],
    keys: &Keys,
) -> Result<Grouped, String> {
    let found = source.keys(names, keys)?;
    let columns = values
        .iter()
        .map(|name| source.numbers(name))
        .collect::<Result<Vec<_>, _>>()?;

    let mut index: HashMap<String, usize> = HashMap::with_capacity(found.len());
    let mut counts: Vec<u32> = Vec::new();
    let mut side = Side {
        rows: found.len(),
        sums: vec![Vec::new(); columns.len()],
        empty: values
            .iter()
            .zip(&columns)
            .map(|(name, (column, numbers))| empty(name, column, numbers))
            .collect(),
        ..Side::default()
    };

    for (row, key) in found.into_iter().enumerate() {
        let Some(key) = key else {
            side.unkeyed += 1;
            continue;
        };

        let at = *index.entry(key).or_insert(counts.len());

        if at == counts.len() {
            counts.push(0);
            side.first.push(row as u32);
            side.sums.iter_mut().for_each(|sums| sums.push(0.0));
        }

        counts[at] += 1;

        for (sums, (column, numbers)) in side.sums.iter_mut().zip(&columns) {
            sums[at] += value(column, numbers, row);
        }
    }

    side.keys = counts.len();
    side.repeated = counts.iter().filter(|count| **count > 1).count();

    Ok(Grouped { index, side })
}

fn entries(left: &Grouped, right: &Grouped, tolerance: Tolerance) -> Vec<Entry> {
    let mut partner: Vec<Option<usize>> = vec![None; left.side.keys];
    let mut alone = vec![true; right.side.keys];

    for (key, at) in &left.index {
        if let Some(other) = right.index.get(key) {
            partner[*at] = Some(*other);
            alone[*other] = false;
        }
    }

    let holds = |at: usize, other: usize| {
        let sums = left.side.sums.iter().zip(&right.side.sums);

        sums.into_iter()
            .all(|(a, b)| tolerance.holds(a[at], b[other]))
    };

    let paired = partner.into_iter().enumerate().map(|(at, other)| Entry {
        status: match other {
            None => Status::Left,
            Some(other) if holds(at, other) => Status::Agrees,
            Some(_) => Status::Differs,
        },
        left: Some(at),
        right: other,
    });

    let lonely = alone
        .into_iter()
        .enumerate()
        .filter(|(_, alone)| *alone)
        .map(|(at, _)| Entry {
            status: Status::Right,
            left: None,
            right: Some(at),
        });

    paired.chain(lonely).collect()
}

fn settled(value: f64, size: f64) -> f64 {
    if size == 0.0 || !size.is_finite() {
        return value;
    }

    let places = DIGITS - size.log10().ceil() as i32;
    let scale = 10f64.powi(places.clamp(0, SMALLEST));

    (value * scale).round() / scale
}

fn difference(left: f64, right: f64) -> f64 {
    settled(right - left, left.abs().max(right.abs()))
}

fn total(label: String, left: f64, right: f64, tolerance: Tolerance) -> Total {
    Total {
        label,
        left: settled(left, left.abs()),
        right: settled(right, right.abs()),
        gap: difference(left, right),
        agrees: tolerance.holds(left, right),
    }
}

fn whole(source: &Source, name: &str) -> Result<f64, String> {
    let (column, numbers) = source.numbers(name)?;

    Ok((0..numbers.len())
        .map(|row| value(column, numbers, row))
        .sum())
}

struct Shares {
    order: Vec<String>,
    at: HashMap<String, usize>,
    sums: Vec<[f64; 2]>,
}

impl Shares {
    fn new() -> Self {
        Self {
            order: Vec::new(),
            at: HashMap::new(),
            sums: Vec::new(),
        }
    }

    fn slot(&mut self, label: &str, plan: &Plan) -> usize {
        let label = match plan.trim {
            true => label.trim(),
            false => label,
        };
        let key = match plan.fold {
            true => label.to_lowercase(),
            false => label.to_owned(),
        };

        *self.at.entry(key).or_insert_with(|| {
            self.order.push(label.to_owned());
            self.sums.push([0.0; 2]);
            self.order.len() - 1
        })
    }
}

fn groups(
    sides: [&Source; 2],
    by: &Pair,
    value_pair: &Pair,
    plan: &Plan,
) -> Result<Vec<Total>, String> {
    let mut shares = Shares::new();
    let names = [(&by.0, &value_pair.0), (&by.1, &value_pair.1)];

    for (at, (source, (label, wanted))) in sides.into_iter().zip(names).enumerate() {
        let labels = source.column(label)?;
        let (column, numbers) = source.numbers(wanted)?;

        for row in 0..labels.len() {
            let slot = match labels.cell(row) {
                Cell::Empty => shares.slot(BLANK, plan),
                cell => shares.slot(&cell.to_string(), plan),
            };

            shares.sums[slot][at] += value(column, numbers, row);
        }
    }

    let mut totals: Vec<Total> = shares
        .order
        .into_iter()
        .zip(shares.sums)
        .map(|(label, [left, right])| total(label, left, right, plan.tolerance))
        .collect();

    totals.sort_by(|a, b| {
        b.gap
            .abs()
            .total_cmp(&a.gap.abs())
            .then_with(|| a.label.cmp(&b.label))
    });

    Ok(totals)
}

pub fn reconcile(
    left: (&str, &Table),
    right: (&str, &Table),
    plan: &Plan,
) -> Result<Report, String> {
    if plan.keys.is_empty() {
        return Err(
            "choose the columns that name the same thing on both sides, such as an invoice number"
                .into(),
        );
    }

    plan.tolerance.checked()?;

    let sides = [left, right].map(|(name, table)| Source { name, table });
    let [left, right] = &sides;

    let keys = Keys {
        trim: plan.trim,
        fold: plan.fold,
        ..Keys::default()
    };

    let first = |pairs: &'_ [Pair]| pairs.iter().map(|p| p.0.clone()).collect::<Vec<_>>();
    let second = |pairs: &'_ [Pair]| pairs.iter().map(|p| p.1.clone()).collect::<Vec<_>>();

    let group = |source: &Source, pick: &dyn Fn(&[Pair]) -> Vec<String>| {
        let (names, values) = (pick(&plan.keys), pick(&plan.values));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let values: Vec<&str> = values.iter().map(String::as_str).collect();

        grouped(source, &names, &values, &keys)
    };

    let before = group(left, &first)?;
    let after = group(right, &second)?;

    let totals = plan
        .values
        .iter()
        .map(|pair| {
            let (a, b) = (whole(left, &pair.0)?, whole(right, &pair.1)?);

            Ok(total(pair.title(), a, b, plan.tolerance))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let groups = match &plan.by {
        None => Vec::new(),
        Some(by) => plan
            .values
            .iter()
            .map(|pair| groups([left, right], by, pair, plan))
            .collect::<Result<Vec<_>, _>>()?,
    };

    Ok(Report {
        entries: entries(&before, &after, plan.tolerance),
        plan: plan.clone(),
        left: before.side,
        right: after.side,
        totals,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(names: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());

        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));

        builder.finish()
    }

    fn erp() -> Table {
        table(
            &["invoice", "region", "amount"],
            &[
                &["A-1", "North", "100"],
                &["A-2", "North", "50"],
                &["A-2", "North", "25"],
                &["A-3", "South", "10"],
                &["A-4", "South", "7"],
                &["", "South", "1"],
            ],
        )
    }

    fn warehouse() -> Table {
        table(
            &["ref", "area", "total"],
            &[
                &["a-1 ", "north", "100.004"],
                &["a-2", "north", "75"],
                &["a-3", "south", "12"],
                &["a-9", "west", "3"],
            ],
        )
    }

    fn pair(left: &str, right: &str) -> Pair {
        Pair(left.into(), right.into())
    }

    fn plan() -> Plan {
        Plan {
            keys: vec![pair("invoice", "ref")],
            values: vec![pair("amount", "total")],
            by: Some(pair("region", "area")),
            tolerance: Tolerance {
                amount: 0.01,
                percent: 0.0,
            },
            trim: true,
            fold: true,
        }
    }

    fn run(plan: &Plan) -> Result<Report, String> {
        reconcile(("erp.csv", &erp()), ("warehouse.csv", &warehouse()), plan)
    }

    #[test]
    fn repeated_keys_add_up_and_the_tolerance_decides() {
        let found = run(&plan()).unwrap();
        let states: Vec<Status> = found.entries.iter().map(|e| e.status).collect();

        assert_eq!(
            states,
            [
                Status::Agrees,
                Status::Agrees,
                Status::Differs,
                Status::Left,
                Status::Right,
            ]
        );
        assert_eq!((found.left.repeated, found.left.unkeyed), (1, 1));
        assert!(!found.agrees());

        let strict = Plan {
            tolerance: Tolerance::default(),
            ..plan()
        };

        assert_eq!(run(&strict).unwrap().count(Status::Differs), 2);

        let loose = Plan {
            tolerance: Tolerance {
                amount: 0.0,
                percent: 20.0,
            },
            ..plan()
        };

        assert_eq!(run(&loose).unwrap().count(Status::Differs), 0);
    }

    #[test]
    fn empty_values_count_as_zero_and_are_counted_on_each_side() {
        let left = table(
            &["id", "amount"],
            &[&["1", ""], &["2", "5"], &["3", ""], &["", ""]],
        );
        let right = table(&["id", "total"], &[&["1", "0"], &["2", ""], &["3", "4"]]);
        let plan = Plan {
            keys: vec![pair("id", "id")],
            values: vec![pair("amount", "total")],
            ..Plan::default()
        };
        let found = reconcile(("a", &left), ("b", &right), &plan).unwrap();
        let states: Vec<Status> = found.entries.iter().map(|e| e.status).collect();
        let counted = |side: &Side| (side.empty[0].column.clone(), side.empty[0].count);

        assert_eq!(states, [Status::Agrees, Status::Differs, Status::Differs]);
        assert_eq!(counted(&found.left), ("amount".to_owned(), 3));
        assert_eq!(counted(&found.right), ("total".to_owned(), 1));
        assert_eq!((found.totals[0].left, found.totals[0].right), (5.0, 4.0));
    }

    #[test]
    fn differences_carry_no_rounding_noise() {
        assert_eq!(difference(2317.95, 2390.8), 72.85);
        assert_eq!(difference(124.25, 124.8), 0.55);
        assert_eq!(difference(1e-9, 3e-9), 2e-9);
        assert_eq!(difference(1e15, 1e15 + 1.0), 1.0);
        assert_eq!(difference(0.0, 0.0), 0.0);
        assert_eq!(settled(0.1 + 0.2, 0.3), 0.3);
    }

    #[test]
    fn totals_are_side_by_side_per_dimension_with_the_widest_gap_first() {
        let found = run(&plan()).unwrap();
        let labels: Vec<&str> = found.groups[0].iter().map(|t| t.label.as_str()).collect();

        assert_eq!(labels, ["South", "west", "North"]);
        assert_eq!(found.groups[0][0].left, 18.0);
        assert_eq!(found.groups[0][0].gap, -6.0);
        assert!(found.groups[0][2].agrees);
        assert_eq!(found.totals[0].label, "amount / total");
        assert_eq!(found.totals[0].left, 193.0);
    }

    #[test]
    fn a_plan_that_cannot_run_names_the_cause_and_the_fix() {
        let refused = |plan: Plan| run(&plan).err().unwrap();

        let unkeyed = refused(Plan {
            keys: Vec::new(),
            ..plan()
        });
        let absent = refused(Plan {
            keys: vec![pair("invoice", "number")],
            ..plan()
        });
        let text = refused(Plan {
            values: vec![pair("region", "total")],
            ..plan()
        });
        let negative = refused(Plan {
            tolerance: Tolerance {
                amount: -1.0,
                percent: 0.0,
            },
            ..plan()
        });

        assert!(unkeyed.starts_with("choose the columns"));
        assert_eq!(
            absent,
            "warehouse.csv has no column named number: choose one of ref, area, total"
        );
        assert!(text.starts_with("region in erp.csv is not a number"));
        assert!(negative.starts_with("a tolerance is zero or more"));
    }

    #[test]
    fn two_equal_tables_agree() {
        let plan = Plan {
            keys: vec![pair("ref", "ref")],
            values: vec![pair("total", "total")],
            ..Plan::default()
        };
        let table = warehouse();
        let found = reconcile(("a", &table), ("b", &table), &plan).unwrap();

        assert!(found.agrees());
        assert!(found.groups.is_empty());
    }
}
