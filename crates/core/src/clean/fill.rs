use super::{Change, Cleaner, Fit, Step, Way};
use crate::{
    code::literal,
    formula::Language,
    store::{Cell, ColumnBuilder, Table},
};

fn filled(table: &Table, step: &Step, forward: bool) -> Result<Change, String> {
    let column = step.source(table)?;
    let rows = column.len();
    let mut cells: Vec<Cell> = (0..rows).map(|row| column.cell(row)).collect();
    let mut last = Cell::Empty;
    let order: Box<dyn Iterator<Item = usize>> = match forward {
        true => Box::new(0..rows),
        false => Box::new((0..rows).rev()),
    };
    for row in order {
        match &cells[row] {
            Cell::Empty => cells[row] = last.clone(),
            cell => last = cell.clone(),
        }
    }
    let mut builder = ColumnBuilder::default();
    cells.into_iter().for_each(|cell| builder.push(cell));
    Ok(Change::Columns(vec![(
        step.column.to_owned(),
        builder.finish(),
    )]))
}

fn down(table: &Table, step: &Step) -> Result<Change, String> {
    filled(table, step, true)
}

fn up(table: &Table, step: &Step) -> Result<Change, String> {
    filled(table, step, false)
}

fn lines(step: &Step, language: Language, forward: bool) -> Vec<String> {
    let name = literal(step.column);
    vec![match (language, forward) {
        (Language::Pandas, true) => format!("df[{name}] = df[{name}].ffill()"),
        (Language::Pandas, false) => format!("df[{name}] = df[{name}].bfill()"),
        (_, true) => {
            format!("df = df.with_columns(pl.col({name}).fill_null(strategy=\"forward\"))")
        }
        (_, false) => {
            format!("df = df.with_columns(pl.col({name}).fill_null(strategy=\"backward\"))")
        }
    }]
}

fn write_down(step: &Step, language: Language) -> Vec<String> {
    lines(step, language, true)
}

fn write_up(step: &Step, language: Language) -> Vec<String> {
    lines(step, language, false)
}

inventory::submit! { Cleaner("fill_down", "Fill down", Fit::Any, Way::Custom(down, write_down)) }
inventory::submit! { Cleaner("fill_up", "Fill up", Fit::Any, Way::Custom(up, write_up)) }
