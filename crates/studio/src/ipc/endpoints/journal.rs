use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    Studio,
};

const LIMIT: usize = 500;
const COLUMNS: [&str; 5] = ["at", "actor", "role", "kind", "detail"];
const EXACT: [&str; 2] = ["kind", "actor"];

type Writer = fn(&[Value]) -> String;

const FORMATS: &[(&str, Writer)] = &[("csv", csv), ("json", array), ("jsonl", lines)];

fn field(entry: &Value, key: &str) -> String {
    match &entry[key] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn quoted(text: String) -> String {
    match text.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text,
    }
}

fn csv(entries: &[Value]) -> String {
    std::iter::once(COLUMNS.join(","))
        .chain(entries.iter().map(|entry| {
            COLUMNS
                .iter()
                .map(|key| quoted(field(entry, key)))
                .collect::<Vec<_>>()
                .join(",")
        }))
        .map(|line| line + "\n")
        .collect()
}

fn array(entries: &[Value]) -> String {
    serde_json::to_string_pretty(entries).unwrap_or_default() + "\n"
}

fn lines(entries: &[Value]) -> String {
    entries.iter().map(|entry| format!("{entry}\n")).collect()
}

fn matches(entry: &Value, args: &Value) -> bool {
    let needle = arg::<String>(args, "text")
        .unwrap_or_default()
        .to_lowercase();
    EXACT.iter().all(|key| {
        arg::<String>(args, key)
            .ok()
            .filter(|wanted| !wanted.is_empty())
            .map_or(true, |wanted| field(entry, key) == wanted)
    }) && (needle.is_empty()
        || COLUMNS
            .iter()
            .any(|key| field(entry, key).to_lowercase().contains(&needle)))
}

fn kinds(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut all: Vec<&Kind> = Kind::all().collect();
    all.sort_by_key(|k| k.title());
    Ok(all
        .into_iter()
        .map(|k| json!({ "id": k.id(), "title": k.title() }))
        .collect())
}

fn list(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let entries = studio.journal.entries();
    let mut actors: Vec<String> = entries.iter().map(|e| field(e, "actor")).collect();
    actors.sort();
    actors.dedup();
    let limit = arg::<usize>(args, "limit").unwrap_or(LIMIT);
    let shown: Vec<&Value> = entries
        .iter()
        .rev()
        .filter(|e| matches(e, args))
        .take(limit)
        .collect();
    Ok(json!({ "entries": shown, "actors": actors, "total": entries.len() }))
}

fn record(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let kind: String = arg(args, "kind")?;
    Kind::find(&kind).ok_or_else(|| Fault::new(format!("no activity named {kind}")))?;
    let detail = arg::<String>(args, "detail").unwrap_or_default();
    Ok(studio.journal.record(&studio.actor(), &kind, &detail)?)
}

fn export(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let writer = FORMATS
        .iter()
        .find(|(name, _)| *name == extension)
        .map_or(lines as Writer, |(_, writer)| *writer);
    let entries = studio.journal.entries();
    std::fs::write(&path, writer(&entries))?;
    Ok(json!({ "path": path, "entries": entries.len() }))
}

inventory::submit! { Endpoint("journal.kinds", kinds) }
inventory::submit! { Endpoint("journal.list", list) }
inventory::submit! { Endpoint("journal.record", record) }
inventory::submit! { Endpoint("journal.export", export) }
inventory::submit! { Grant("journal.record", Role::Editor) }
inventory::submit! { Trace("journal.export", "journal.export", Source::Result("/path")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn traces_endpoints_filters_and_exports() {
        let studio = Studio::default();
        let sample = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": sample["id"], "processes": [] }),
        )
        .unwrap();
        dispatch(&studio, "datasets.list", &Value::Null).unwrap();
        dispatch(
            &studio,
            "journal.record",
            &json!({ "kind": "chart.change", "detail": "bar, \"Revenue\"" }),
        )
        .unwrap();
        assert!(dispatch(&studio, "journal.record", &json!({ "kind": "nope" })).is_err());
        dispatch(&studio, "datasets.close", &json!({ "id": sample["id"] })).unwrap();

        let all = dispatch(&studio, "journal.list", &json!({})).unwrap();
        let kinds: Vec<_> = all["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "dataset.close",
                "chart.change",
                "processes.change",
                "dataset.open"
            ]
        );
        let name = sample["name"].clone();
        assert_eq!(all["entries"][0]["detail"], name);
        assert_eq!(all["entries"][3]["detail"], name);
        let actor = all["entries"][0]["actor"].as_str().unwrap().to_owned();
        assert_eq!(all["actors"], json!([actor]));

        let found = dispatch(&studio, "journal.list", &json!({ "text": "REVENUE" })).unwrap();
        assert_eq!(found["entries"].as_array().unwrap().len(), 1);
        let opened = dispatch(&studio, "journal.list", &json!({ "kind": "dataset.open" })).unwrap();
        assert_eq!(opened["entries"].as_array().unwrap().len(), 1);
        let nobody = dispatch(&studio, "journal.list", &json!({ "actor": "nobody" })).unwrap();
        assert!(nobody["entries"].as_array().unwrap().is_empty());

        let dir = std::env::temp_dir().join(format!("sera-journal-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dispatch(
            &studio,
            "journal.export",
            &json!({ "path": dir.join("log.csv") }),
        )
        .unwrap();
        let text = std::fs::read_to_string(dir.join("log.csv")).unwrap();
        assert!(text.starts_with("at,actor,role,kind,detail\n"));
        assert!(text.contains("\"bar, \"\"Revenue\"\"\""));
        dispatch(
            &studio,
            "journal.export",
            &json!({ "path": dir.join("log.jsonl") }),
        )
        .unwrap();
        let lines = std::fs::read_to_string(dir.join("log.jsonl")).unwrap();
        assert_eq!(lines.lines().count(), 5);
        assert_eq!(
            dispatch(&studio, "journal.list", &json!({ "limit": 1 })).unwrap()["entries"][0]
                ["kind"],
            json!("journal.export")
        );
    }
}
