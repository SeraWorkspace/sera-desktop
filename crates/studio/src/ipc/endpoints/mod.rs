mod app;
mod canvas;
mod captures;
mod catalog;
mod charts;
mod cleaning;
mod code;
mod code_cells;
mod column;
mod combine;
mod connections;
mod contracts;
mod craft;
mod crashes;
mod datasets;
mod diff;
mod downloads;
mod explore;
mod export;
mod files;
mod flow;
pub mod formats;
mod formulas;
mod gallery;
mod help;
mod insights;
mod journal;
mod live;
mod logs;
mod menu;
mod models;
mod notebook_bridge;
mod notebook_history;
mod notebook_live;
mod notebook_memory;
mod notebook_report;
mod notebooks;
pub mod paints;
mod pictures;
mod pivot;
mod plugins;
pub mod processes;
pub mod project;
mod publish;
mod python;
mod reconcile;
mod recovery;
mod report;
mod samples;
mod schedules;
pub mod scripts;
mod settings;
pub mod shortcuts;
mod streams;
mod table;
mod themes;
mod updates;
mod versions;
mod windows;

use serde_json::{json, Value};

use sera_desktop_core::{Cell, Dataset};

pub fn summary(dataset: &Dataset) -> Value {
    let (rows, columns) = dataset.table.shape();
    json!({
        "id": dataset.id.0,
        "name": dataset.name(),
        "section": dataset.section,
        "path": dataset.path,
        "rows": rows,
        "columns": columns,
        "sourceRows": dataset.scripted.shape().0,
        "fileRows": dataset.source.shape().0,
        "scripts": dataset.scripts.iter().filter(|s| s.enabled).count(),
        "processes": dataset.processes.iter().filter(|p| p.enabled).count(),
        "bytes": dataset.table.bytes(),
        "state": dataset.state.to_string(),
        "fingerprint": dataset.fingerprint.to_string(),
        "producer": dataset.producer.as_ref().map(|producer| json!({
            "name": producer.name(),
            "path": producer.owner(),
            "notebook": producer.owner().file_name().map(|n| n.to_string_lossy()),
        })),
    })
}

pub fn cell(cell: Cell<'_>) -> Value {
    match cell {
        Cell::Number(n) => json!(n),
        Cell::Text(t) => json!(t),
        date @ Cell::Date(..) => json!(date.to_string()),
        Cell::Empty => Value::Null,
    }
}
