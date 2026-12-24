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

pub fn derives(process: &Process) -> bool {
    process.enabled && (process.action == FORMULA || process.action == CLEAN)
}

fn named(process: &Process) -> Result<String, String> {
    match process.column.trim() {
        "" => Err("name the new column".into()),
        name => Ok(name.to_owned()),
    }
}

fn change(table: &Table, process: &Process) -> Result<Change, String> {
    match process.action.as_str() {
        FORMULA => {
            let name = named(process)?;
            let formula = Formula::parse(&process.value).map_err(|fault| fault.to_string())?;
            let column = formula.column(table).map_err(|fault| fault.to_string())?;
            Ok(Change::Columns(vec![(name, column)]))
        }
        _ => {
            let cleaner = clean::find(&process.operator)
                .ok_or_else(|| format!("no cleaning step named {}", process.operator))?;
            let step = Step::read(&process.column, &process.value, &process.targets)?;
            cleaner.run(table, &step)
        }
    }
}

fn shown(column: &Column, row: usize) -> String {
    column.cell(row).to_string()
}

fn effect(index: usize, table: &Table, target: &str, change: &Change) -> Effect {
    let rows = table.shape().0;
    match change {
        Change::Table(after) => Effect {
            index,
            cells: rows.abs_diff(after.shape().0),
            rows: (rows, after.shape().0),
            examples: Vec::new(),
        },
        Change::Columns(columns) => {
            let before = table.column(target);
            let mut cells = 0;
            let mut examples = Vec::new();
            for row in 0..rows {
                let changed = columns
                    .iter()
                    .any(|(name, column)| match table.column(name) {
                        Some(old) => old.cell(row) != column.cell(row),
                        None => column.validity().get(row),
                    });
                if !changed {
                    continue;
                }
                cells += 1;
                if examples.len() < EXAMPLES {
                    let after: Vec<String> = columns.iter().map(|(_, c)| shown(c, row)).collect();
                    examples.push((
                        before.map(|c| shown(c, row)).unwrap_or_default(),
                        after.join(" | "),
                    ));
                }
            }
            Effect {
                index,
                cells,
                rows: (rows, rows),
                examples,
            }
        }
    }
}

fn put(table: Table, columns: Vec<(String, Column)>) -> Table {
    let (mut names, mut all) = table.into_parts();
    columns.into_iter().for_each(
        |(name, column)| match names.iter().position(|n| *n == name) {
            Some(at) => all[at] = column,
            None => {
                names.push(name);
                all.push(column);
            }
        },
    );
    Table::from_parts(names, all)
}

pub fn derive(source: &Table, processes: &[Process]) -> Derived {
    let mut derived = Derived::default();
    for (index, process) in processes.iter().enumerate().filter(|(_, p)| derives(p)) {
        let current = derived.table.as_ref().unwrap_or(source);
        match change(current, process) {
            Ok(change) => {
                derived
                    .effects
                    .push(effect(index, current, &process.column, &change));
                let next = match change {
                    Change::Table(table) => table,
                    Change::Columns(columns) => put(
                        derived.table.take().unwrap_or_else(|| source.clone()),
                        columns,
                    ),
                };
                derived.table = Some(next);
            }
            Err(fault) => derived.faults.push((index, fault)),
        }
    }
    derived
}

pub fn check(_: &Table, _: &Process, _: &mut Selection) -> Result<(), String> {
    Ok(())
}
