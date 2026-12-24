use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use sera_desktop_core::{
    clean::{self, Step},
    formula::{pattern, LOCALES, PATTERNS},
    process::{self, Process},
    store::{date, Column, Table},
    Cell,
};

use super::{cell, processes::decode};
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const SAMPLE: usize = 500;
const DISTINCT: usize = 200;
const LOOKUP: usize = 10_000;
const SEPARATORS: [&str; 7] = [" - ", "-", ",", ";", "|", "/", " "];

struct Probe<'t> {
    name: &'t str,
    table: &'t Table,
    column: &'t Column,
    values: Vec<String>,
}

type Suggest = fn(&Probe) -> Result<Value, Fault>;

const SUGGESTIONS: [(&str, Suggest); 8] = [
    ("parse_numbers", numbers),
    ("parse_dates", dates),
    ("split", parts),
    ("cluster", clustered),
    ("map_values", distinct),
    ("unpivot", wide),
    ("cap_outliers", bounded),
    ("remove_outliers", bounded),
];

fn catalog(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let cleaners: Vec<Value> = clean::all()
        .map(|c| json!({ "id": c.id(), "title": c.title(), "fit": c.fit().label() }))
        .collect();

    Ok(json!({ "cleaners": cleaners, "locales": LOCALES }))
}

fn before(processes: &[Process], index: Option<usize>) -> &[Process] {
    let end = index.unwrap_or(usize::MAX).min(processes.len());

    &processes[..end]
}

fn table_before(studio: &Studio, args: &Value) -> Result<Table, Fault> {
    let index: Option<usize> = arg(args, "index").ok().flatten();
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;

    let derived = process::derive(&dataset.scripted, before(&dataset.processes, index));

    Ok(derived.table.unwrap_or_else(|| (*dataset.scripted).clone()))
}

fn preview(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let step = decode(json!([arg::<Value>(args, "step")?]))?;
    let table = table_before(studio, args)?;
    let derived = process::derive(&table, &step);

    if let Some((_, fault)) = derived.faults.first() {
        return Ok(json!({ "fault": fault }));
    }

    let effect = derived.effects.first().cloned().unwrap_or_default();
    let after = derived.table.as_ref().unwrap_or(&table);

    let examples: Vec<[&String; 2]> = effect.examples.iter().map(|(b, a)| [b, a]).collect();
    let added: Vec<&String> = after
        .names()
        .iter()
        .filter(|n| table.column(n).is_none())
        .collect();

    Ok(json!({
        "cells": effect.cells,
        "rows": [effect.rows.0, effect.rows.1],
        "examples": examples,
        "columns": after.names(),
        "added": added,
    }))
}

fn texts(column: &Column) -> Vec<String> {
    (0..column.len())
        .map(|row| column.cell(row))
        .filter(|c| *c != Cell::Empty)
        .take(SAMPLE)
        .map(|c| c.to_string())
        .collect()
}

fn decimal(value: &str, mark: char) -> bool {
    let digits: String = value
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();

    digits.rfind(mark).is_some_and(|at| {
        let tail = &digits[at + 1..];
        tail.len() != 3 && !tail.contains(['.', ','])
    })
}

fn numbers(probe: &Probe) -> Result<Value, Fault> {
    let count = |mark: char| probe.values.iter().filter(|v| decimal(v, mark)).count();

    let locale = match (count(','), count('.')) {
        (fr, en) if fr > en => "fr",
        (fr, en) if en > fr => "en",
        _ => "auto",
    };

    Ok(json!({ "locale": locale }))
}

fn dates(probe: &Probe) -> Result<Value, Fault> {
    let values = &probe.values;
    let parses =
        |spec: &&str| !values.is_empty() && values.iter().all(|v| pattern(v, spec).is_some());

    let format = match probe.column.precision() {
        Some(_) => "auto",
        None => date::detect(values.iter().map(String::as_str))
            .map(|f| f.id())
            .or_else(|| PATTERNS.into_iter().find(parses))
            .unwrap_or("auto"),
    };

    Ok(json!({ "format": format }))
}

fn parts(probe: &Probe) -> Result<Value, Fault> {
    let values = &probe.values;
    let present = |s: &&str| values.iter().filter(|v| v.contains(*s)).count();
    let separator = SEPARATORS.into_iter().max_by_key(present).unwrap_or(",");

    let parts = values
        .iter()
        .map(|v| v.split(separator).count())
        .max()
        .unwrap_or(2)
        .clamp(2, 6);

    Ok(json!({ "separator": separator, "parts": parts }))
}

fn clustered(probe: &Probe) -> Result<Value, Fault> {
    let clusters: Vec<Value> = clean::clusters(probe.column)
        .iter()
        .map(|c| {
            let members: Vec<Value> = c.members.iter().map(|(v, n)| json!([v, n])).collect();

            json!({ "key": c.key, "members": members, "choice": c.choice })
        })
        .collect();

    Ok(json!({ "clusters": clusters }))
}

fn distinct(probe: &Probe) -> Result<Value, Fault> {
    let column = probe.column;
    let mut counts: HashMap<String, usize> = HashMap::new();

    (0..column.len())
        .map(|row| column.cell(row))
        .filter(|c| *c != Cell::Empty)
        .for_each(|c| *counts.entry(c.to_string()).or_default() += 1);

    let mut all: Vec<(String, usize)> = counts.into_iter().collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(DISTINCT);

    let values: Vec<Value> = all.iter().map(|(v, n)| json!([v, n])).collect();

    Ok(json!({ "values": values }))
}

fn wide(probe: &Probe) -> Result<Value, Fault> {
    let columns: Vec<&str> = probe
        .table
        .columns()
        .filter(|(_, c)| c.numbers().is_some())
        .map(|(n, _)| n)
        .collect();

    Ok(json!({ "columns": columns }))
}

fn bounded(probe: &Probe) -> Result<Value, Fault> {
    let step = Step::read(probe.name, "", &[]).map_err(Fault::new)?;

    Ok(json!({ "bounds": clean::bounds(probe.column, &step) }))
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "column")?;
    let operation: String = arg(args, "operation")?;
    let table = table_before(studio, args)?;

    let column = table
        .column(&name)
        .ok_or_else(|| Fault::new(format!("no column named {name}")))?;

    let probe = Probe {
        name: &name,
        table: &table,
        column,
        values: texts(column),
    };

    match SUGGESTIONS.iter().find(|(id, _)| *id == operation) {
        Some((_, suggest)) => suggest(&probe),
        None => Ok(json!({})),
    }
}

fn lookup(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let key: String = arg(args, "key")?;
    let value: String = arg(args, "value")?;
    let session = studio.session();
    let table = dataset(&session, arg(args, "id")?)?.table.clone();

    let (keys, values) = match (table.column(&key), table.column(&value)) {
        (Some(k), Some(v)) => (k, v),
        _ => {
            let message = format!("pick two columns of the lookup table, not {key} and {value}");
            return Err(Fault::new(message));
        }
    };

    let mut seen = HashSet::new();

    let pairs: Vec<Value> = (0..keys.len())
        .filter_map(|row| {
            let from = keys.cell(row);
            let fresh = from != Cell::Empty && seen.insert(from.to_string());

            fresh.then(|| json!([cell(from), cell(values.cell(row))]))
        })
        .take(LOOKUP)
        .collect();

    Ok(json!({ "pairs": pairs }))
}

inventory::submit! { Endpoint("cleaning.catalog", catalog) }

inventory::submit! { Endpoint("cleaning.preview", preview) }

inventory::submit! { Endpoint("cleaning.suggest", suggest) }

inventory::submit! { Endpoint("cleaning.lookup", lookup) }

inventory::submit! { Grant("cleaning.catalog", Role::Viewer) }

inventory::submit! { Grant("cleaning.preview", Role::Viewer) }

inventory::submit! { Grant("cleaning.suggest", Role::Viewer) }

inventory::submit! { Grant("cleaning.lookup", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    const EXPORT: &str = "\
region;city;amount;day;when
North;Paris;1 234,56 €;31/01/2025;31 Jan 2025
;paris ;12,5 %;01/02/2025;1 Feb 2025
;PARIS;(1 200,00);15/02/2025;15 Feb 2025
South;Lyon;7;28/02/2025;28 Feb 2025
";

    fn step(column: &str, operator: &str, options: &str) -> Value {
        json!({
            "action": "clean",
            "enabled": true,
            "column": column,
            "operator": operator,
            "value": options,
        })
    }

    #[test]
    fn suggests_previews_and_applies_cleaning_steps() {
        let dir = std::env::temp_dir().join(format!("sera-cleaning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let path = dir.join("export.csv");
        std::fs::write(&path, EXPORT).unwrap();

        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let id = opened["id"].clone();
        let call = |name: &str, args: Value| dispatch(&studio, name, &args).unwrap();

        let listed = call("cleaning.catalog", Value::Null);
        assert_eq!(listed["cleaners"].as_array().unwrap().len(), 11);

        let ask = |column: &str, operation: &str| {
            let args = json!({ "id": id, "column": column, "operation": operation });
            call("cleaning.suggest", args)
        };

        assert_eq!(ask("amount", "parse_numbers")["locale"], "fr");
        assert_eq!(ask("day", "parse_dates")["format"], "auto");
        assert_eq!(ask("when", "parse_dates")["format"], "%d %b %Y");
        assert_eq!(ask("city", "cluster")["clusters"][0]["choice"], "Paris");

        let parse = step("amount", "parse_numbers", r#"{"locale":"fr"}"#);
        let shown = call("cleaning.preview", json!({ "id": id, "step": parse }));

        assert_eq!(shown["cells"], 4);
        assert_eq!(shown["examples"][0], json!(["1 234,56 €", "1234.56"]));

        let broken = step("region", "cap_outliers", "");
        let fault = call("cleaning.preview", json!({ "id": id, "step": broken }));

        assert_eq!(fault["fault"], "region is not a numeric column");

        let fill = step("region", "fill_down", "");
        let state = call(
            "processes.set",
            json!({ "id": id, "processes": [parse, fill] }),
        );

        assert_eq!(state["effects"][1]["cells"], 2);

        let rows = call("table.rows", json!({ "id": id, "start": 0, "count": 4 }));

        assert_eq!(rows["rows"][2][0], "North");
        assert_eq!(rows["rows"][2][2], -1200.0);

        let pairs = call(
            "cleaning.lookup",
            json!({ "id": id, "key": "city", "value": "region" }),
        );

        assert_eq!(pairs["pairs"][1], json!(["paris", "North"]));

        std::fs::remove_dir_all(dir).ok();
    }
}
