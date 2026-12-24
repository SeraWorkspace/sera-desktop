use crate::store::{Kind, Table};

use super::{
    calculate, condition, derive,
    operator::{self, Needle},
    selection::Selection,
    Process,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Condition,
    Columns,
    Rows,
    Kind,
    Sort,
    Calculate,
    Formula,
    Clean,
}

impl Form {
    pub fn label(self) -> &'static str {
        match self {
            Form::Condition => "condition",
            Form::Columns => "columns",
            Form::Rows => "rows",
            Form::Kind => "kind",
            Form::Sort => "sort",
            Form::Calculate => "calculate",
            Form::Formula => "formula",
            Form::Clean => "clean",
        }
    }
}

pub type Run = fn(&Table, &Process, &mut Selection) -> Result<(), String>;

pub struct Action(pub &'static str, pub &'static str, pub Form, pub Run);

impl Action {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn form(&self) -> Form {
        self.2
    }

    pub fn run(
        &self,
        table: &Table,
        process: &Process,
        selection: &mut Selection,
    ) -> Result<(), String> {
        (self.3)(table, process, selection)
    }
}

inventory::collect!(Action);

pub fn all() -> impl Iterator<Item = &'static Action> {
    inventory::iter::<Action>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Action> {
    all().find(|action| action.id() == id)
}

pub fn condition(process: &Process) -> super::selection::Condition {
    (
        process.column.clone(),
        process.operator.clone(),
        process.value.clone(),
    )
}

pub fn matches(
    table: &Table,
    process: &Process,
    selection: &Selection,
) -> Result<Vec<bool>, String> {
    let index = selection.column(&process.column)?;
    let operator = operator::find(&process.operator)
        .ok_or_else(|| format!("no operator named {}", process.operator))?;
    if operator.id() == "period" && super::Window::parse(&process.value, 0).is_none() {
        return Err(format!("{} is not a relative period", process.value));
    }
    let (_, column) = table
        .columns()
        .nth(index)
        .expect("selection mirrors the table");
    Ok(condition::evaluate(
        column,
        operator,
        &Needle::new(&process.value),
    ))
}

fn prepared(
    table: &Table,
    process: &Process,
    selection: &mut Selection,
) -> Result<Vec<bool>, String> {
    match selection.prepared.remove(&condition(process)) {
        Some(hits) => Ok(hits),
        None => matches(table, process, selection),
    }
}

fn keep_where(table: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    let hits = prepared(table, process, selection)?;
    selection
        .rows
        .iter_mut()
        .zip(hits)
        .for_each(|(row, hit)| *row &= hit);
    Ok(())
}

fn drop_where(table: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    let hits = prepared(table, process, selection)?;
    selection
        .rows
        .iter_mut()
        .zip(hits)
        .for_each(|(row, hit)| *row &= !hit);
    Ok(())
}

fn targets(process: &Process, selection: &Selection) -> Result<Vec<usize>, String> {
    process
        .targets
        .iter()
        .map(|name| selection.column(name))
        .collect()
}

fn mark_columns(process: &Process, selection: &mut Selection, kept: bool) -> Result<(), String> {
    targets(process, selection)?
        .into_iter()
        .for_each(|column| selection.columns[column] = kept);
    Ok(())
}

fn hide_columns(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    mark_columns(process, selection, false)
}

fn show_columns(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    mark_columns(process, selection, true)
}

fn only_columns(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    let keep = targets(process, selection)?;
    selection
        .columns
        .iter_mut()
        .enumerate()
        .for_each(|(column, kept)| *kept = keep.contains(&column));
    Ok(())
}

fn mark_rows(process: &Process, selection: &mut Selection, kept: bool) -> Result<(), String> {
    let total = selection.rows.len();
    match process.rows.iter().find(|row| **row >= total) {
        Some(row) => Err(format!("row {} is past the last row ({total})", row + 1)),
        None => {
            process
                .rows
                .iter()
                .for_each(|row| selection.rows[*row] = kept);
            Ok(())
        }
    }
}

fn hide_rows(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    mark_rows(process, selection, false)
}

fn show_rows(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    mark_rows(process, selection, true)
}

fn set_kind(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    let column = selection.column(&process.column)?;
    let kind = Kind::from_label(&process.value)
        .filter(|kind| *kind != Kind::Empty)
        .ok_or_else(|| format!("no column type named {}", process.value))?;
    selection.kinds[column] = Some(kind);
    Ok(())
}

fn sort_rows(_: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    let column = selection.column(&process.column)?;
    let descending = match process.value.as_str() {
        "asc" | "" => false,
        "desc" => true,
        other => return Err(format!("sort direction must be asc or desc, not {other}")),
    };
    selection.order.retain(|(c, _)| *c != column);
    selection.order.push((column, descending));
    Ok(())
}

inventory::submit! { Action("keep_where", "Keep rows where", Form::Condition, keep_where) }
inventory::submit! { Action("drop_where", "Drop rows where", Form::Condition, drop_where) }
inventory::submit! { Action("hide_columns", "Hide columns", Form::Columns, hide_columns) }
inventory::submit! { Action("show_columns", "Always show columns", Form::Columns, show_columns) }
inventory::submit! { Action("only_columns", "Only these columns", Form::Columns, only_columns) }
inventory::submit! { Action("hide_rows", "Hide rows", Form::Rows, hide_rows) }
inventory::submit! { Action("show_rows", "Always show rows", Form::Rows, show_rows) }
inventory::submit! { Action("set_kind", "Set column type", Form::Kind, set_kind) }
inventory::submit! { Action("sort_rows", "Sort rows", Form::Sort, sort_rows) }
inventory::submit! { Action("calculate", "Add a calculated column", Form::Calculate, calculate::check) }
inventory::submit! { Action(derive::FORMULA, "Add a formula column", Form::Formula, derive::check) }
inventory::submit! { Action(derive::CLEAN, "Clean a column", Form::Clean, derive::check) }
