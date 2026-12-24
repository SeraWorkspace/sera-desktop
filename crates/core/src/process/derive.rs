use crate::{
    clean::{self, Change, Step},
    formula::Formula,
    store::{Column, Table},
};

use super::{selection::Selection, Process};

pub const FORMULA: &str = "formula";
pub const CLEAN: &str = "clean";
const EXAMPLES: usize = 5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    pub index: usize,
    pub cells: usize,
    pub rows: (usize, usize),
    pub examples: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Derived {
    pub table: Option<Table>,
    pub faults: Vec<(usize, String)>,
    pub effects: Vec<Effect>,
}

type Derive = fn(&Table, &Process) -> Result<Change, String>;

const DERIVERS: [(&str, Derive); 2] = [(FORMULA, formula), (CLEAN, cleaned)];

fn deriver(process: &Process) -> Option<Derive> {
    DERIVERS
        .iter()
        .find(|(action, _)| *action == process.action)
        .map(|(_, derive)| *derive)
}

pub fn derives(process: &Process) -> bool {
    process.enabled && deriver(process).is_some()
}

fn named(process: &Process) -> Result<String, String> {
    match process.column.trim() {
        "" => Err("name the new column".into()),
        name => Ok(name.to_owned()),
    }
}

fn formula(table: &Table, process: &Process) -> Result<Change, String> {
    let name = named(process)?;
    let formula = Formula::parse(&process.value).map_err(|fault| fault.to_string())?;
    let column = formula.column(table).map_err(|fault| fault.to_string())?;

    Ok(Change::Columns(vec![(name, column)]))
}

fn cleaned(table: &Table, process: &Process) -> Result<Change, String> {
    let cleaner = clean::find(&process.operator)
        .ok_or_else(|| format!("no cleaning step named {}", process.operator))?;

    let step = Step::read(&process.column, &process.value, &process.targets)?;

    cleaner.run(table, &step)
}

fn shown(column: &Column, row: usize) -> String {
    column.cell(row).to_string()
}

impl Effect {
    fn reshaped(index: usize, before: usize, after: usize) -> Self {
        Self {
            index,
            cells: before.abs_diff(after),
            rows: (before, after),
            examples: Vec::new(),
        }
    }

    fn rewritten(index: usize, table: &Table, target: &str, columns: &[(String, Column)]) -> Self {
        let rows = table.shape().0;
        let before = table.column(target);

        let changed = |row: usize| {
            columns
                .iter()
                .any(|(name, column)| match table.column(name) {
                    Some(old) => old.cell(row) != column.cell(row),
                    None => column.validity().get(row),
                })
        };

        let example = |row: usize| {
            let after: Vec<String> = columns.iter().map(|(_, c)| shown(c, row)).collect();
            let was = before.map(|c| shown(c, row)).unwrap_or_default();

            (was, after.join(" | "))
        };

        let touched: Vec<usize> = (0..rows).filter(|row| changed(*row)).collect();

        Self {
            index,
            cells: touched.len(),
            rows: (rows, rows),
            examples: touched
                .iter()
                .take(EXAMPLES)
                .map(|row| example(*row))
                .collect(),
        }
    }

    fn of(index: usize, table: &Table, target: &str, change: &Change) -> Self {
        match change {
            Change::Table(after) => Self::reshaped(index, table.shape().0, after.shape().0),
            Change::Columns(columns) => Self::rewritten(index, table, target, columns),
        }
    }
}

fn put(table: Table, columns: Vec<(String, Column)>) -> Table {
    let (mut names, mut all) = table.into_parts();

    for (name, column) in columns {
        match names.iter().position(|n| *n == name) {
            Some(at) => all[at] = column,
            None => {
                names.push(name);
                all.push(column);
            }
        }
    }

    Table::from_parts(names, all)
}

pub fn derive(source: &Table, processes: &[Process]) -> Derived {
    let mut derived = Derived::default();
    let steps = processes.iter().enumerate().filter(|(_, p)| derives(p));

    for (index, process) in steps {
        let current = derived.table.as_ref().unwrap_or(source);
        let derive = deriver(process).expect("derived steps have a deriver");

        let change = match derive(current, process) {
            Ok(change) => change,
            Err(fault) => {
                derived.faults.push((index, fault));
                continue;
            }
        };

        let effect = Effect::of(index, current, &process.column, &change);
        derived.effects.push(effect);

        let next = match change {
            Change::Table(table) => table,
            Change::Columns(columns) => {
                let base = derived.table.take().unwrap_or_else(|| source.clone());
                put(base, columns)
            }
        };

        derived.table = Some(next);
    }

    derived
}

pub fn check(_: &Table, _: &Process, _: &mut Selection) -> Result<(), String> {
    Ok(())
}
