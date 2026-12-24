use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use sera_desktop_core::{process, Dataset, DatasetId, Process, Session};

use super::summary;
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    Studio,
};

const KEY: &str = "processes";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Step {
    action: String,
    enabled: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    column: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    operator: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    value: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    targets: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    rows: Vec<usize>,
}

impl Default for Step {
    fn default() -> Self {
        Step::from(&Process {
            enabled: true,
            ..Process::default()
        })
    }
}

impl From<&Process> for Step {
    fn from(p: &Process) -> Self {
        Self {
            action: p.action.clone(),
            enabled: p.enabled,
            column: p.column.clone(),
            operator: p.operator.clone(),
            value: p.value.clone(),
            targets: p.targets.clone(),
            rows: p.rows.clone(),
        }
    }
}

impl From<Step> for Process {
    fn from(s: Step) -> Self {
        Self {
            action: s.action,
            enabled: s.enabled,
            column: s.column,
            operator: s.operator,
            value: s.value,
            targets: s.targets,
            rows: s.rows,
        }
    }
}

pub fn steps(dataset: &Dataset) -> Value {
    json!(dataset.processes.iter().map(Step::from).collect::<Vec<_>>())
}

fn effect(effect: &process::Effect) -> Value {
    let examples: Vec<[&String; 2]> = effect.examples.iter().map(|(b, a)| [b, a]).collect();

    json!({
        "index": effect.index,
        "cells": effect.cells,
        "rows": [effect.rows.0, effect.rows.1],
        "examples": examples,
    })
}

fn state(dataset: &Dataset) -> Value {
    json!({
        "dataset": summary(dataset),
        "processes": steps(dataset),
        "columns": dataset.columns.clone().unwrap_or_else(|| dataset.scripted.names().to_vec()),
        "effects": dataset.effects.iter().map(effect).collect::<Vec<_>>(),
        "windows": dataset.processes.iter().map(|p| match p.operator.as_str() {
            "period" => process::Window::describe(&p.value, process::today()).map_or(Value::Null, Value::from),
            _ => Value::Null,
        }).collect::<Vec<_>>(),
        "faults": dataset.faults.iter().map(|(i, f)| json!({ "index": i, "message": f })).collect::<Vec<_>>(),
    })
}

pub fn decode(value: Value) -> Result<Vec<Process>, Fault> {
    serde_json::from_value::<Vec<Step>>(value)
        .map(|steps| steps.into_iter().map(Process::from).collect())
        .map_err(|e| Fault::new(format!("processes: {e}")))
}

fn opened(session: &mut Session, id: usize) -> Result<&mut Dataset, Fault> {
    session
        .dataset_mut(DatasetId(id))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))
}

fn saved(studio: &Studio, dataset: &Dataset) -> Option<Value> {
    studio
        .settings
        .get(KEY)?
        .get(dataset.key().as_str())
        .cloned()
}

fn remember(studio: &Studio, dataset: &Dataset) -> Result<(), Fault> {
    let mut all = studio.settings.get(KEY).unwrap_or_else(|| json!({}));
    let path = dataset.key();
    match dataset.processes.is_empty() {
        true => all.as_object_mut().map(|map| map.remove(&path)),
        false => all
            .as_object_mut()
            .map(|map| map.insert(path, steps(dataset))),
    };
    studio.settings.set(KEY, all)?;
    Ok(())
}

pub fn restore(studio: &Studio, session: &mut Session, id: DatasetId) -> Result<(), Fault> {
    let dataset = opened(session, id.0)?;
    if dataset.processes.is_empty() {
        if let Some(list) = saved(studio, dataset) {
            dataset.process(decode(list)?);
        }
    }
    Ok(())
}

fn catalog(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({
        "actions": process::actions()
            .map(|a| json!({ "id": a.id(), "title": a.title(), "form": a.form().label() }))
            .collect::<Vec<_>>(),
        "operators": process::operators()
            .map(|o| json!({ "id": o.id(), "label": o.label(), "value": o.takes_value() }))
            .collect::<Vec<_>>(),
        "periods": process::Period::all()
            .into_iter()
            .map(|p| json!({ "id": p.id(), "title": p.title(), "counted": p.counted() }))
            .collect::<Vec<_>>(),
        "calculations": sera_desktop_core::shape::Calculation::all()
            .into_iter()
            .map(|c| json!({ "id": c.id(), "title": c.title(), "reach": c.reach().label() }))
            .collect::<Vec<_>>(),
    }))
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut session = studio.session();
    Ok(state(opened(&mut session, arg(args, "id")?)?))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let processes = decode(arg(args, "processes")?)?;
    let mut session = studio.session();
    let dataset = opened(&mut session, arg(args, "id")?)?;
    dataset.process(processes);
    remember(studio, dataset)?;
    Ok(state(dataset))
}

inventory::submit! { Endpoint("processes.catalog", catalog) }
inventory::submit! { Endpoint("processes.get", get) }
inventory::submit! { Endpoint("processes.set", set) }
inventory::submit! { Grant("processes.get", Role::Viewer) }
inventory::submit! { Grant("processes.set", Role::Editor) }
inventory::submit! { Trace("processes.set", "processes.change", Source::Result("/dataset/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn open(studio: &Studio, path: &std::path::Path) -> Value {
        dispatch(studio, "datasets.open", &json!({ "path": path })).unwrap()
    }

    #[test]
    fn filters_a_dataset_and_restores_the_processes_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("sera-processes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (data, settings) = (dir.join("flowers.csv"), dir.join("settings.json"));
        std::fs::write(
            &data,
            "species,length\naurora,4.8\nboreal,6.2\naurora,5.4\n",
        )
        .unwrap();
        let studio = Studio::default();
        studio.settings.attach(&settings);
        let id = open(&studio, &data)["id"].clone();
        let processes = json!([
            { "action": "keep_where", "column": "species", "operator": "eq", "value": "aurora" },
            { "action": "hide_rows", "rows": [9] },
            { "action": "hide_columns", "targets": ["length"], "enabled": false },
        ]);
        let state = dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": processes }),
        )
        .unwrap();
        assert_eq!(state["dataset"]["rows"], json!(2));
        assert_eq!(state["dataset"]["sourceRows"], json!(3));
        assert_eq!(state["faults"][0]["index"], json!(1));
        assert_eq!(state["columns"], json!(["species", "length"]));
        let page = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": id, "start": 0, "count": 5 }),
        )
        .unwrap();
        assert_eq!(page["origin"], json!([0, 2]));

        let restarted = Studio::default();
        restarted.settings.attach(&settings);
        let again = open(&restarted, &data);
        assert_eq!(again["rows"], json!(2));
        let state = dispatch(&restarted, "processes.get", &json!({ "id": again["id"] })).unwrap();
        assert_eq!(state["processes"][2]["enabled"], json!(false));
        dispatch(
            &restarted,
            "processes.set",
            &json!({ "id": again["id"], "processes": [] }),
        )
        .unwrap();
        assert_eq!(restarted.settings.get(KEY), Some(json!({})));
    }

    #[test]
    fn the_catalog_lists_every_action_and_operator() {
        let catalog = dispatch(&Studio::default(), "processes.catalog", &Value::Null).unwrap();
        assert_eq!(catalog["actions"].as_array().map(Vec::len), Some(12));
        assert_eq!(catalog["calculations"].as_array().map(Vec::len), Some(10));
        assert!(catalog["operators"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["id"] == "empty" && o["value"] == json!(false)));
    }
}
