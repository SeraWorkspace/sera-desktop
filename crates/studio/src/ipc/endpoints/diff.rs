use std::sync::Arc;

use serde_json::{json, Value};

use sera_desktop_core::{
    diff::{self, Diff, Rows, Summary},
    store::Cell,
    Kind, Table,
};

use crate::{
    ipc::{Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    versions::Versions,
    Studio,
};

const VALUES: usize = 5_000;

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Numeric => "numeric",
        Kind::Categorical => "text",
        Kind::Date => "date",
        Kind::Empty => "empty",
    }
}

fn cells(table: &Table, row: usize) -> Vec<String> {
    table
        .row(row)
        .map(|cell| match cell {
            Cell::Empty => String::new(),
            cell => cell.to_string(),
        })
        .collect()
}

fn rows(table: &Table, rows: &Rows) -> Value {
    json!({
        "count": rows.count,
        "columns": table.names(),
        "rows": rows.sample.iter().map(|row| cells(table, *row)).collect::<Vec<_>>(),
    })
}

fn summary(summary: &Summary) -> Value {
    json!({
        "rows": summary.rows,
        "nulls": summary.nulls,
        "mean": summary.mean,
        "deviation": summary.deviation,
        "min": summary.min,
        "max": summary.max,
        "top": summary.top,
    })
}

fn values(table: &Table, name: &str) -> Vec<f64> {
    let Some(column) = table.column(name) else {
        return Vec::new();
    };
    let Some(numbers) = column.numbers().or_else(|| column.ordinals()) else {
        return Vec::new();
    };
    let step = (numbers.len() / VALUES).max(1);
    (0..numbers.len())
        .step_by(step)
        .filter(|row| !matches!(column.cell(*row), Cell::Empty))
        .map(|row| numbers[row])
        .filter(|v| v.is_finite())
        .collect()
}

fn report(before: &Table, after: &Table, found: &Diff) -> Value {
    json!({
        "key": found.key,
        "same": found.is_empty(),
        "added": rows(after, &found.added),
        "removed": rows(before, &found.removed),
        "changed": found.changed,
        "cells": found.cells,
        "changes": found.changes.iter().map(|c| json!({ "key": c.key, "column": c.column, "before": c.before, "after": c.after })).collect::<Vec<_>>(),
        "columns": { "added": found.columns_added, "removed": found.columns_removed },
        "retyped": found.retyped.iter().map(|r| json!({ "column": r.column, "before": kind(r.before), "after": kind(r.after) })).collect::<Vec<_>>(),
        "spreads": found.spreads.iter().map(|s| json!({
            "column": s.column,
            "shift": s.shift,
            "drifted": s.drifted,
            "date": before.kind(&s.column) == Some(Kind::Date),
            "before": summary(&s.before),
            "after": summary(&s.after),
            "values": [values(before, &s.column), values(after, &s.column)],
        })).collect::<Vec<_>>(),
        "shape": { "before": before.shape(), "after": after.shape() },
    })
}

pub fn side(studio: &Studio, side: &Value) -> Result<(String, Arc<Table>), Fault> {
    let id = side["dataset"]
        .as_u64()
        .ok_or_else(|| Fault::new("pick a dataset to compare"))? as usize;
    match side["version"].as_str() {
        Some(version) => {
            let key = dataset(&studio.session(), id)?.key();
            let (meta, table) = Versions::new(&studio.settings).load(&key, version)?;
            Ok((meta.label(), Arc::new(table)))
        }
        None => {
            let session = studio.session();
            let open = dataset(&session, id)?;
            Ok((open.name(), open.table.clone()))
        }
    }
}

pub type Pick = fn(&Studio, &Value) -> Result<(String, Arc<Table>), Fault>;

pub fn compared(studio: &Studio, args: &Value, pick: Pick) -> Result<Value, Fault> {
    let (left, before) = pick(studio, &args["before"])?;
    let (right, after) = pick(studio, &args["after"])?;
    let key: Vec<&str> = args["key"]
        .as_array()
        .map(|parts| parts.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let found = diff::compare(&before, &after, &key);
    let mut value = report(&before, &after, &found);
    value["names"] = json!([left, right]);
    value["keys"] = json!(before
        .names()
        .iter()
        .filter(|name| after.column(name).is_some())
        .collect::<Vec<_>>());
    Ok(value)
}

fn compare(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    compared(studio, args, side)
}

inventory::submit! { Endpoint("diff.compare", compare) }
inventory::submit! { Grant("diff.compare", Role::Viewer) }
