use std::collections::HashMap;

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
const SEPARATORS: [&str; 7] = [" - ", "-", ",", ";", "|", "/", " "];

fn catalog(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({
        "cleaners": clean::all().map(|c| json!({ "id": c.id(), "title": c.title(), "fit": c.fit().label() })).collect::<Vec<_>>(),
        "locales": LOCALES,
    }))
}

fn before(processes: &[Process], index: Option<usize>) -> &[Process] {
    &processes[..index.unwrap_or(usize::MAX).min(processes.len())]
}

fn table_before(studio: &Studio, args: &Value) -> Result<Table, Fault> {
    let index: Option<usize> = arg(args, "index").ok().flatten();
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(
        process::derive(&dataset.scripted, before(&dataset.processes, index))
            .table
            .unwrap_or_else(|| (*dataset.scripted).clone()),
    )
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
    Ok(json!({
        "cells": effect.cells,
        "rows": [effect.rows.0, effect.rows.1],
        "examples": effect.examples.iter().map(|(b, a)| [b, a]).collect::<Vec<_>>(),
        "columns": after.names(),
        "added": after.names().iter().filter(|n| table.column(n).is_none()).collect::<Vec<_>>(),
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

fn locale(values: &[String]) -> &'static str {
    let decimal = |mark: char| {
        values
            .iter()
            .filter(|v| {
                let digits: String = v
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
                    .collect();
                digits.rfind(mark).is_some_and(|at| {
                    digits.len() - at - 1 != 3 && !digits[at + 1..].contains(['.', ','])
                })
            })
            .count()
    };
    match (decimal(','), decimal('.')) {
        (fr, en) if fr > en => "fr",
        (fr, en) if en > fr => "en",
        _ => "auto",
    }
}

fn separator(values: &[String]) -> (&'static str, usize) {
    let best = SEPARATORS
        .iter()
        .max_by_key(|s| values.iter().filter(|v| v.contains(**s)).count())
        .copied()
        .unwrap_or(",");
    let parts = values
        .iter()
        .map(|v| v.split(best).count())
        .max()
        .unwrap_or(2)
        .clamp(2, 6);
    (best, parts)
}

fn distinct(column: &Column) -> Vec<(String, usize)> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    (0..column.len())
        .map(|row| column.cell(row))
        .filter(|c| *c != Cell::Empty)
        .for_each(|c| *counts.entry(c.to_string()).or_default() += 1);
    let mut all: Vec<(String, usize)> = counts.into_iter().collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(DISTINCT);
    all
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "column")?;
    let operation: String = arg(args, "operation")?;
    let table = table_before(studio, args)?;
    let column = table
        .column(&name)
        .ok_or_else(|| Fault::new(format!("no column named {name}")))?;
    let values = texts(column);
    Ok(match operation.as_str() {
        "parse_numbers" => json!({ "locale": locale(&values) }),
        "parse_dates" => json!({ "format": match column.precision() {
            Some(_) => "auto",
            None => date::detect(values.iter().map(String::as_str))
                .map(|f| f.id())
                .or_else(|| PATTERNS.into_iter().find(|spec| !values.is_empty() && values.iter().all(|v| pattern(v, spec).is_some())))
                .unwrap_or("auto"),
        } }),
        "split" => {
            let (separator, parts) = separator(&values);
            json!({ "separator": separator, "parts": parts })
        }
        "cluster" => json!({
            "clusters": clean::clusters(column).iter().map(|c| json!({
                "key": c.key,
                "members": c.members.iter().map(|(v, n)| json!([v, n])).collect::<Vec<_>>(),
                "choice": c.choice,
            })).collect::<Vec<_>>(),
        }),
        "map_values" => {
            json!({ "values": distinct(column).iter().map(|(v, n)| json!([v, n])).collect::<Vec<_>>() })
        }
        "unpivot" => json!({
            "columns": table.columns().filter(|(_, c)| c.numbers().is_some()).map(|(n, _)| n).collect::<Vec<_>>(),
        }),
        "cap_outliers" | "remove_outliers" => {
            let step = Step::read(&name, "", &[]).map_err(Fault::new)?;
            json!({ "bounds": clean::bounds(column, &step) })
        }
        _ => json!({}),
    })
}

fn lookup(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let key: String = arg(args, "key")?;
    let value: String = arg(args, "value")?;
    let session = studio.session();
    let table = dataset(&session, arg(args, "id")?)?.table.clone();
    let (keys, values) = match (table.column(&key), table.column(&value)) {
        (Some(k), Some(v)) => (k, v),
        _ => {
            return Err(Fault::new(format!(
                "pick two columns of the lookup table, not {key} and {value}"
            )))
        }
    };
    let mut seen = std::collections::HashSet::new();
    let pairs: Vec<Value> = (0..keys.len())
        .filter_map(|row| {
            let from = keys.cell(row);
            (from != Cell::Empty && seen.insert(from.to_string()))
                .then(|| json!([cell(from), cell(values.cell(row))]))
        })
        .take(10_000)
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

    #[test]
    fn suggests_previews_and_applies_cleaning_steps() {
        let dir = std::env::temp_dir().join(format!("sera-cleaning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("export.csv");
        std::fs::write(
            &path,
            "region;city;amount;day;when\nNorth;Paris;1 234,56 €;31/01/2025;31 Jan 2025\n;paris ;12,5 %;01/02/2025;1 Feb 2025\n;PARIS;(1 200,00);15/02/2025;15 Feb 2025\nSouth;Lyon;7;28/02/2025;28 Feb 2025\n",
        )
        .unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let id = opened["id"].clone();
        let listed = dispatch(&studio, "cleaning.catalog", &Value::Null).unwrap();
        assert_eq!(listed["cleaners"].as_array().unwrap().len(), 11);
        let ask = |column: &str, operation: &str| {
            dispatch(
                &studio,
                "cleaning.suggest",
                &json!({ "id": id, "column": column, "operation": operation }),
            )
            .unwrap()
        };
        assert_eq!(ask("amount", "parse_numbers")["locale"], "fr");
        assert_eq!(ask("day", "parse_dates")["format"], "auto");
        assert_eq!(ask("when", "parse_dates")["format"], "%d %b %Y");
        assert_eq!(ask("city", "cluster")["clusters"][0]["choice"], "Paris");
        let parse = json!({ "action": "clean", "enabled": true, "column": "amount", "operator": "parse_numbers", "value": "{\"locale\":\"fr\"}" });
        let shown = dispatch(
            &studio,
            "cleaning.preview",
            &json!({ "id": id, "step": parse }),
        )
        .unwrap();
        assert_eq!(shown["cells"], 4);
        assert_eq!(shown["examples"][0], json!(["1 234,56 €", "1234.56"]));
        let broken = json!({ "action": "clean", "enabled": true, "column": "region", "operator": "cap_outliers" });
        let fault = dispatch(
            &studio,
            "cleaning.preview",
            &json!({ "id": id, "step": broken }),
        )
        .unwrap();
        assert_eq!(fault["fault"], "region is not a numeric column");
        let fill = json!({ "action": "clean", "enabled": true, "column": "region", "operator": "fill_down" });
        let state = dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [parse, fill] }),
        )
        .unwrap();
        assert_eq!(state["effects"][1]["cells"], 2);
        let rows = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": id, "start": 0, "count": 4 }),
        )
        .unwrap();
        assert_eq!(rows["rows"][2][0], "North");
        assert_eq!(rows["rows"][2][2], -1200.0);
        let pairs = dispatch(
            &studio,
            "cleaning.lookup",
            &json!({ "id": id, "key": "city", "value": "region" }),
        )
        .unwrap();
        assert_eq!(pairs["pairs"][1], json!(["paris", "North"]));
        std::fs::remove_dir_all(dir).ok();
    }
}
