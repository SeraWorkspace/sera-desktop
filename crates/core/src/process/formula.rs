use crate::{
    formula::{Formula, Layers},
    store::{Column, Table},
};

use super::{selection::Selection, Process};

pub const ACTION: &str = "formula";

fn steps(processes: &[Process]) -> impl Iterator<Item = (usize, &Process)> {
    processes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.enabled && p.action == ACTION)
}

fn named(process: &Process) -> Result<String, String> {
    match process.column.trim() {
        "" => Err("name the new column".into()),
        name => Ok(name.to_owned()),
    }
}

fn computed(frame: &Layers, process: &Process) -> Result<(String, Column), String> {
    let name = named(process)?;
    let formula = Formula::parse(&process.value).map_err(|fault| fault.to_string())?;
    let column = formula.column(frame).map_err(|fault| fault.to_string())?;
    Ok((name, column))
}

pub fn derive(source: &Table, processes: &[Process]) -> (Option<Table>, Vec<(usize, String)>) {
    let mut extra: Vec<(String, Column)> = Vec::new();
    let mut faults = Vec::new();
    for (index, process) in steps(processes) {
        match computed(&Layers(source, &extra), process) {
            Ok((name, column)) => {
                extra.retain(|(n, _)| *n != name);
                extra.push((name, column));
            }
            Err(fault) => faults.push((index, fault)),
        }
    }
    if extra.is_empty() {
        return (None, faults);
    }
    let (mut names, mut columns) = source.clone().into_parts();
    extra.into_iter().for_each(
        |(name, column)| match names.iter().position(|n| *n == name) {
            Some(at) => columns[at] = column,
            None => {
                names.push(name);
                columns.push(column);
            }
        },
    );
    (Some(Table::from_parts(names, columns)), faults)
}

pub fn names(table: &Table, processes: &[Process]) -> Vec<String> {
    let mut names = table.names().to_vec();
    steps(processes)
        .filter_map(|(_, process)| named(process).ok())
        .for_each(|name| {
            if !names.contains(&name) {
                names.push(name);
            }
        });
    names
}

pub fn check(_: &Table, _: &Process, _: &mut Selection) -> Result<(), String> {
    Ok(())
}
