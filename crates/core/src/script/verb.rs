use std::collections::HashSet;

use rhai::{Array, Dynamic, Engine, FnPtr, Map, NativeCallContext, INT};

use super::{
    frame::{column, push, value, Fallible, Frame},
    output, Shared,
};
use crate::{
    process::{self, evaluate, Needle, Operator},
    store::{Cell, ColumnBuilder, Kind},
};

pub type Register = fn(&mut Engine, &Shared);

pub struct Verb(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Register,
);

impl Verb {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn signature(&self) -> &'static str {
        self.1
    }

    pub fn description(&self) -> &'static str {
        self.2
    }

    pub fn register(&self, engine: &mut Engine, shared: &Shared) {
        (self.3)(engine, shared)
    }
}

inventory::collect!(Verb);

pub fn all() -> impl Iterator<Item = &'static Verb> {
    inventory::iter::<Verb>.into_iter()
}

pub(super) fn fail<T>(message: impl Into<String>) -> Fallible<T> {
    Err(message.into().into())
}

pub(super) fn text(value: &Dynamic) -> String {
    match value.is_unit() {
        true => String::new(),
        false => value.to_string(),
    }
}

fn names(which: Dynamic) -> Vec<String> {
    match which.into_array() {
        Ok(items) => items.iter().map(text).collect(),
        Err(_) => Vec::new(),
    }
}

pub(super) fn listed(which: Dynamic) -> Vec<String> {
    match which.is_array() {
        true => names(which),
        false => vec![text(&which)],
    }
}

pub(super) fn indices(frame: &Frame, wanted: &[String]) -> Fallible<Vec<usize>> {
    wanted.iter().map(|name| frame.index(name)).collect()
}

fn rename(frame: &mut Frame, from: &str, to: &str) -> Fallible<()> {
    let index = frame.index(from)?;
    if to.trim().is_empty() {
        return fail(format!("the new name of {from} is empty"));
    }
    if from != to && frame.index(to).is_ok() {
        return fail(format!("a column named {to} already exists"));
    }
    let (mut names, columns) = frame.parts();
    names[index] = to.to_owned();
    frame.replace(names, columns);
    Ok(())
}

fn rename_all(frame: &mut Frame, pairs: Map) -> Fallible<()> {
    pairs
        .iter()
        .try_for_each(|(from, to)| rename(frame, from, &text(to)))
}

fn pick(frame: &mut Frame, kept: Vec<usize>) {
    let (names, mut columns) = frame.parts();
    let names = kept.iter().map(|i| names[*i].clone()).collect();
    let columns = kept
        .iter()
        .map(|i| std::mem::replace(&mut columns[*i], ColumnBuilder::default().finish()))
        .collect();
    frame.replace(names, columns);
}

fn drop(frame: &mut Frame, which: Dynamic) -> Fallible<()> {
    let gone = indices(frame, &listed(which))?;
    let width = frame.table().shape().1;
    pick(frame, (0..width).filter(|i| !gone.contains(i)).collect());
    Ok(())
}

fn keep(frame: &mut Frame, which: Dynamic) -> Fallible<()> {
    let mut kept = indices(frame, &listed(which))?;
    let mut seen = HashSet::new();
    kept.retain(|i| seen.insert(*i));
    pick(frame, kept);
    Ok(())
}

fn filter(context: NativeCallContext, frame: &mut Frame, test: FnPtr) -> Fallible<()> {
    let keep = (0..frame.rows())
        .map(|row| test.call_within_context::<bool>(&context, (frame.record(row),)))
        .collect::<Fallible<Vec<_>>>()?;
    frame.rows_where(&keep);
    Ok(())
}

const ALIASES: [(&str, &str); 6] = [
    ("==", "eq"),
    ("=", "eq"),
    ("!=", "ne"),
    ("<>", "ne"),
    (">=", "ge"),
    ("<=", "le"),
];

fn operator_named(name: &str) -> Fallible<&'static Operator> {
    let id = ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, id)| id);
    process::operator(id)
        .or_else(|| process::operators().find(|o| o.label() == id))
        .ok_or_else(|| format!("no operator named {name}").into())
}

fn hits(frame: &Frame, name: &str, op: &str, needle: &Dynamic) -> Fallible<Vec<bool>> {
    let operator = operator_named(op)?;
    Ok(evaluate(
        frame.source(name)?,
        operator,
        &Needle::new(&text(needle)),
    ))
}

fn keep_where(frame: &mut Frame, name: &str, op: &str, needle: Dynamic) -> Fallible<()> {
    let keep = hits(frame, name, op, &needle)?;
    frame.rows_where(&keep);
    Ok(())
}

fn drop_where(frame: &mut Frame, name: &str, op: &str, needle: Dynamic) -> Fallible<()> {
    let keep: Vec<bool> = hits(frame, name, op, &needle)?
        .into_iter()
        .map(|hit| !hit)
        .collect();
    frame.rows_where(&keep);
    Ok(())
}

fn rewrite(frame: &mut Frame, name: &str, change: impl Fn(Cell<'_>) -> Dynamic) -> Fallible<()> {
    let source = frame.source(name)?;
    let mut builder = ColumnBuilder::default();
    (0..source.len()).for_each(|row| push(&mut builder, &change(source.cell(row))));
    let built = builder.finish();
    frame.put(name, built);
    Ok(())
}

fn map(context: NativeCallContext, frame: &mut Frame, name: &str, change: FnPtr) -> Fallible<()> {
    let source = frame.source(name)?;
    let values = (0..source.len())
        .map(|row| change.call_within_context::<Dynamic>(&context, (value(source.cell(row)),)))
        .collect::<Fallible<Vec<_>>>()?;
    frame.put(name, column(&values));
    Ok(())
}

fn add(context: NativeCallContext, frame: &mut Frame, name: &str, compute: FnPtr) -> Fallible<()> {
    if name.trim().is_empty() {
        return fail("a new column needs a name");
    }
    let values = (0..frame.rows())
        .map(|row| compute.call_within_context::<Dynamic>(&context, (frame.record(row),)))
        .collect::<Fallible<Vec<_>>>()?;
    frame.put(name, column(&values));
    Ok(())
}

fn set(frame: &mut Frame, name: &str, given: Dynamic) -> Fallible<()> {
    if name.trim().is_empty() {
        return fail("a column needs a name");
    }
    let rows = frame.rows();
    let values = match given.is_array() {
        true => given.into_array().unwrap_or_default(),
        false => vec![given; rows],
    };
    if values.len() != rows {
        return fail(format!(
            "{name} needs {rows} values, the list has {}",
            values.len()
        ));
    }
    frame.put(name, column(&values));
    Ok(())
}

fn fill(frame: &mut Frame, name: &str, with: Dynamic) -> Fallible<()> {
    rewrite(frame, name, |cell| match cell {
        Cell::Empty => with.clone(),
        cell => value(cell),
    })
}

fn texts(frame: &mut Frame, name: &str, change: impl Fn(&str) -> String) -> Fallible<()> {
    rewrite(frame, name, |cell| match cell {
        Cell::Text(t) => change(t).into(),
        cell => value(cell),
    })
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn trim(frame: &mut Frame, name: &str) -> Fallible<()> {
    texts(frame, name, squeezed)
}

fn trim_all(frame: &mut Frame) -> Fallible<()> {
    let names: Vec<String> = frame
        .table()
        .columns()
        .filter(|(_, c)| c.kind() == Kind::Categorical)
        .map(|(n, _)| n.to_owned())
        .collect();
    names.iter().try_for_each(|name| trim(frame, name))
}

fn replace(frame: &mut Frame, name: &str, from: &str, to: &str) -> Fallible<()> {
    if from.is_empty() {
        return fail("the text to replace is empty");
    }
    rewrite(frame, name, |cell| match cell {
        Cell::Empty => Dynamic::UNIT,
        cell => cell.to_string().replace(from, to).into(),
    })
}

fn lower(frame: &mut Frame, name: &str) -> Fallible<()> {
    texts(frame, name, str::to_lowercase)
}

fn upper(frame: &mut Frame, name: &str) -> Fallible<()> {
    texts(frame, name, str::to_uppercase)
}

fn cast(frame: &mut Frame, name: &str, kind: &str) -> Fallible<()> {
    let kind = Kind::from_label(kind)
        .filter(|kind| *kind != Kind::Empty)
        .ok_or_else(|| format!("no column type named {kind}, use numeric, categorical or date"))?;
    let cast = frame.source(name)?.cast(kind);
    frame.put(name, cast);
    Ok(())
}

fn sort_by(frame: &mut Frame, name: &str, direction: &str) -> Fallible<()> {
    let descending = match direction {
        "asc" | "" => false,
        "desc" => true,
        other => return fail(format!("sort direction must be asc or desc, not {other}")),
    };
    let index = frame.index(name)?;
    let mut rows: Vec<u32> = (0..frame.rows() as u32).collect();
    process::sort(frame.table(), &mut rows, &[(index, descending)]);
    frame.gather(&rows);
    Ok(())
}

fn sort(frame: &mut Frame, name: &str) -> Fallible<()> {
    sort_by(frame, name, "asc")
}

fn unique_on(frame: &mut Frame, columns: Vec<usize>) {
    let table = frame.table();
    let mut seen = HashSet::new();
    let keep: Vec<bool> = (0..frame.rows())
        .map(|row| {
            let key: Vec<String> = columns
                .iter()
                .map(|c| {
                    table
                        .columns()
                        .nth(*c)
                        .expect("in range")
                        .1
                        .cell(row)
                        .to_string()
                })
                .collect();
            seen.insert(key)
        })
        .collect();
    frame.rows_where(&keep);
}

fn dedupe(frame: &mut Frame) {
    let width = frame.table().shape().1;
    unique_on(frame, (0..width).collect());
}

fn dedupe_on(frame: &mut Frame, which: Dynamic) -> Fallible<()> {
    let columns = indices(frame, &listed(which))?;
    unique_on(frame, columns);
    Ok(())
}

fn drop_empty(frame: &mut Frame) {
    let table = frame.table();
    let keep: Vec<bool> = (0..frame.rows())
        .map(|row| table.row(row).any(|cell| cell != Cell::Empty))
        .collect();
    frame.rows_where(&keep);
}

fn drop_empty_in(frame: &mut Frame, name: &str) -> Fallible<()> {
    let validity = frame.source(name)?.validity().clone();
    let keep: Vec<bool> = validity.iter().collect();
    frame.rows_where(&keep);
    Ok(())
}

fn head(frame: &mut Frame, count: INT) -> Fallible<()> {
    if count < 0 {
        return fail("head needs a count of zero or more");
    }
    let rows: Vec<u32> = (0..frame.rows().min(count as usize) as u32).collect();
    frame.gather(&rows);
    Ok(())
}

fn save(shared: &Shared, frame: &Frame, name: &str, format: Option<&str>) -> Fallible<()> {
    let (file, sink) = output::target(name, format)?;
    shared.borrow_mut().outputs.push(output::Output {
        name: file,
        sink,
        table: frame.0.clone(),
    });
    Ok(())
}

fn register_rename(engine: &mut Engine, _: &Shared) {
    engine.register_fn("rename", rename);
}

fn register_rename_all(engine: &mut Engine, _: &Shared) {
    engine.register_fn("rename", rename_all);
}

fn register_drop(engine: &mut Engine, _: &Shared) {
    engine.register_fn("drop", drop);
}

fn register_keep(engine: &mut Engine, _: &Shared) {
    engine.register_fn("keep", keep);
}

fn register_filter(engine: &mut Engine, _: &Shared) {
    engine.register_fn("filter", filter);
}

fn register_keep_where(engine: &mut Engine, _: &Shared) {
    engine.register_fn("keep_where", keep_where);
    engine.register_fn("keep_where", |frame: &mut Frame, name: &str, op: &str| {
        keep_where(frame, name, op, Dynamic::UNIT)
    });
}

fn register_drop_where(engine: &mut Engine, _: &Shared) {
    engine.register_fn("drop_where", drop_where);
    engine.register_fn("drop_where", |frame: &mut Frame, name: &str, op: &str| {
        drop_where(frame, name, op, Dynamic::UNIT)
    });
}

fn register_map(engine: &mut Engine, _: &Shared) {
    engine.register_fn("map", map);
}

fn register_add(engine: &mut Engine, _: &Shared) {
    engine.register_fn("add", add);
}

fn register_set(engine: &mut Engine, _: &Shared) {
    engine.register_fn("set", set);
}

fn register_column(engine: &mut Engine, _: &Shared) {
    engine.register_fn("column", |frame: &mut Frame, name: &str| frame.values(name));
}

fn register_fill(engine: &mut Engine, _: &Shared) {
    engine.register_fn("fill", fill);
}

fn register_trim(engine: &mut Engine, _: &Shared) {
    engine.register_fn("trim", trim);
    engine.register_fn("trim", trim_all);
}

fn register_replace(engine: &mut Engine, _: &Shared) {
    engine.register_fn("replace", replace);
}

fn register_lower(engine: &mut Engine, _: &Shared) {
    engine.register_fn("lower", lower);
}

fn register_upper(engine: &mut Engine, _: &Shared) {
    engine.register_fn("upper", upper);
}

fn register_cast(engine: &mut Engine, _: &Shared) {
    engine.register_fn("cast", cast);
}

fn register_sort(engine: &mut Engine, _: &Shared) {
    engine.register_fn("sort", sort);
    engine.register_fn("sort", sort_by);
}

fn register_dedupe(engine: &mut Engine, _: &Shared) {
    engine.register_fn("dedupe", dedupe);
    engine.register_fn("dedupe", dedupe_on);
}

fn register_drop_empty(engine: &mut Engine, _: &Shared) {
    engine.register_fn("drop_empty", drop_empty);
    engine.register_fn("drop_empty", drop_empty_in);
}

fn register_head(engine: &mut Engine, _: &Shared) {
    engine.register_fn("head", head);
}

fn register_shape(engine: &mut Engine, _: &Shared) {
    engine.register_get("rows", |frame: &mut Frame| frame.rows() as INT);
    engine.register_get("columns", |frame: &mut Frame| -> Array {
        frame
            .table()
            .names()
            .iter()
            .map(|n| n.as_str().into())
            .collect()
    });
}

fn register_save(engine: &mut Engine, shared: &Shared) {
    let saving = shared.clone();
    engine.register_fn("save", move |frame: &mut Frame, name: &str| {
        save(&saving, frame, name, None)
    });
    let exporting = shared.clone();
    engine.register_fn(
        "export",
        move |frame: &mut Frame, name: &str, format: &str| {
            save(&exporting, frame, name, Some(format))
        },
    );
}

inventory::submit! { Verb("rows", "table.rows", "Number of rows", register_shape) }
inventory::submit! { Verb("columns", "table.columns", "Column names, in order", |_, _| {}) }
inventory::submit! { Verb("rename", "table.rename(from, to)", "Renames a column", register_rename) }
inventory::submit! { Verb("rename", "table.rename(#{ old: \"new\" })", "Renames several columns at once", register_rename_all) }
inventory::submit! { Verb("drop", "table.drop(name or [names])", "Removes columns", register_drop) }
inventory::submit! { Verb("keep", "table.keep([names])", "Keeps only these columns, in this order", register_keep) }
inventory::submit! { Verb("filter", "table.filter(|row| row.sales > 0)", "Keeps the rows for which the closure returns true", register_filter) }
inventory::submit! { Verb("keep_where", "table.keep_where(column, \">\", value)", "Keeps rows matching a process operator: = != < <= > >= contains starts in empty filled", register_keep_where) }
inventory::submit! { Verb("drop_where", "table.drop_where(column, \"empty\")", "Drops rows matching a process operator", register_drop_where) }
inventory::submit! { Verb("map", "table.map(column, |value| value * 2)", "Replaces every value of a column", register_map) }
inventory::submit! { Verb("add", "table.add(name, |row| row.price * row.qty)", "Adds or replaces a column computed from each row", register_add) }
inventory::submit! { Verb("set", "table.set(name, [values] or value)", "Sets a column from a list, or one value for every row", register_set) }
inventory::submit! { Verb("column", "table.column(name)", "The values of a column as a list", register_column) }
inventory::submit! { Verb("fill", "table.fill(column, value)", "Fills the empty cells of a column", register_fill) }
inventory::submit! { Verb("trim", "table.trim() or table.trim(column)", "Trims text and collapses repeated spaces", register_trim) }
inventory::submit! { Verb("replace", "table.replace(column, from, to)", "Replaces text inside the values of a column", register_replace) }
inventory::submit! { Verb("lower", "table.lower(column)", "Lowercases the text of a column", register_lower) }
inventory::submit! { Verb("upper", "table.upper(column)", "Uppercases the text of a column", register_upper) }
inventory::submit! { Verb("cast", "table.cast(column, \"numeric\")", "Converts a column to numeric, categorical or date", register_cast) }
inventory::submit! { Verb("sort", "table.sort(column) or table.sort(column, \"desc\")", "Sorts the rows by a column", register_sort) }
inventory::submit! { Verb("dedupe", "table.dedupe() or table.dedupe([columns])", "Removes duplicate rows, keeping the first", register_dedupe) }
inventory::submit! { Verb("drop_empty", "table.drop_empty() or table.drop_empty(column)", "Removes rows that are entirely empty, or empty in a column", register_drop_empty) }
inventory::submit! { Verb("head", "table.head(n)", "Keeps the first n rows", register_head) }
inventory::submit! { Verb("save", "table.save(\"clean.csv\")", "Asks the app to write the table to the pipeline's output folder (csv, tsv, json, jsonl)", register_save) }
inventory::submit! { Verb("export", "table.export(\"clean\", \"json\")", "Same as save, with the format given apart", |_, _| {}) }
inventory::submit! { Verb("print", "print(value)", "Writes a line to the script log", |_, _| {}) }
