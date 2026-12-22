use std::{collections::BTreeMap, path::PathBuf};

use serde_json::{json, Value};

use sera_desktop_core::activity::{
    self, sink, Entry, Level, CACHE_HITS, CACHE_MISSES, LEVELS, METRICS,
};

use crate::{
    ipc::{arg, Endpoint, Fault, Logged},
    journal::{Kind, Source, Trace},
    Studio,
};

const LIMIT: usize = 1000;
const SLOWEST: usize = 10;
const BUCKETS: usize = 24;
const COLUMNS: [&str; 9] = [
    "start",
    "end",
    "level",
    "source",
    "action",
    "detail",
    "run",
    "error",
    "duration_ms",
];

type Writer = fn(&[Entry]) -> String;

const FORMATS: [(&str, Writer); 2] = [("csv", csv), ("jsonl", lines)];

fn lines(entries: &[Entry]) -> String {
    entries
        .iter()
        .map(|entry| format!("{}\n", entry.json()))
        .collect()
}

fn quoted(text: String) -> String {
    match text.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text,
    }
}

fn cell(entry: &Entry, key: &str) -> String {
    let value = match key {
        "start" => json!(entry.start),
        "end" => json!(entry.end),
        "level" => json!(entry.level.name()),
        "source" => json!(entry.source),
        "action" => json!(entry.action),
        "detail" => json!(entry.detail),
        "run" => json!(entry.run),
        "error" => json!(entry.error),
        metric => entry.metrics.get(metric).cloned().unwrap_or(Value::Null),
    };
    match value {
        Value::Null => String::new(),
        Value::String(text) => text,
        other => other.to_string(),
    }
}

fn header() -> Vec<&'static str> {
    COLUMNS
        .iter()
        .copied()
        .chain(
            METRICS
                .iter()
                .map(|(key, _, _)| *key)
                .filter(|key| *key != "duration_ms"),
        )
        .collect()
}

fn csv(entries: &[Entry]) -> String {
    let header = header();
    std::iter::once(header.join(","))
        .chain(entries.iter().map(|entry| {
            header
                .iter()
                .map(|key| quoted(cell(entry, key)))
                .collect::<Vec<_>>()
                .join(",")
        }))
        .map(|line| line + "\n")
        .collect()
}

fn wanted(entry: &Entry, args: &Value) -> bool {
    let floor = arg::<String>(args, "level")
        .ok()
        .and_then(|name| Level::parse(&name))
        .unwrap_or(Level::Trace);
    let source = arg::<String>(args, "source").unwrap_or_default();
    let run = arg::<u64>(args, "run").ok();
    let needle = arg::<String>(args, "text")
        .unwrap_or_default()
        .to_lowercase();
    entry.level >= floor
        && (source.is_empty() || entry.source == source)
        && run.map_or(true, |run| entry.run == run)
        && (needle.is_empty()
            || [&entry.action, &entry.detail, &entry.source]
                .iter()
                .any(|field| field.to_lowercase().contains(&needle))
            || entry
                .error
                .as_ref()
                .is_some_and(|error| error.to_lowercase().contains(&needle)))
}

fn picked(args: &Value) -> Vec<Entry> {
    sink::recent()
        .into_iter()
        .filter(|entry| wanted(entry, args))
        .collect()
}

fn sources() -> Vec<&'static str> {
    let mut all: Vec<_> = inventory::iter::<Logged>
        .into_iter()
        .map(Logged::source)
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

fn list(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let entries = picked(args);
    let limit = arg::<usize>(args, "limit").unwrap_or(LIMIT);
    let shown: Vec<Value> = entries
        .iter()
        .skip(entries.len().saturating_sub(limit))
        .map(Entry::json)
        .collect();
    Ok(json!({
        "entries": shown,
        "total": entries.len(),
        "file": sink::file(),
        "sources": sources(),
        "levels": LEVELS.iter().map(|(_, name)| *name).collect::<Vec<_>>(),
        "metrics": METRICS.iter().map(|(key, title, unit)| json!({ "key": key, "title": title, "unit": unit })).collect::<Vec<_>>(),
    }))
}

fn metric(entry: &Entry, key: &str) -> f64 {
    entry
        .metrics
        .get(key)
        .and_then(Value::as_f64)
        .unwrap_or_default()
}

fn metrics(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let entries = picked(args);
    let timeline: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "at": entry.start,
                "action": entry.action,
                "duration": entry.duration_ms(),
                "memory": metric(entry, "memory_peak"),
            })
        })
        .collect();
    let mut slowest: Vec<&Entry> = entries.iter().collect();
    slowest.sort_by(|a, b| b.duration_ms().total_cmp(&a.duration_ms()));
    let slowest: Vec<Value> = slowest
        .into_iter()
        .take(SLOWEST)
        .map(|entry| json!({ "action": entry.action, "detail": entry.detail, "duration": entry.duration_ms(), "id": entry.id }))
        .collect();
    let (first, last) = entries.iter().fold((u128::MAX, 0), |(low, high), entry| {
        (low.min(entry.start), high.max(entry.start))
    });
    let span = last.saturating_sub(first).max(1);
    let mut buckets = vec![(0u64, 0u64); BUCKETS];
    entries.iter().for_each(|entry| {
        let at = ((entry.start.saturating_sub(first)) * (BUCKETS as u128 - 1) / span) as usize;
        buckets[at].0 += 1;
        buckets[at].1 += u64::from(entry.error.is_some());
    });
    let errors: Vec<Value> = buckets
        .iter()
        .enumerate()
        .filter(|(_, (total, _))| *total > 0)
        .map(|(at, (total, failed))| {
            json!({
                "at": first + span * at as u128 / (BUCKETS as u128 - 1).max(1),
                "total": total,
                "failed": failed,
                "rate": *failed as f64 / *total as f64,
            })
        })
        .collect();
    let mut by_source: BTreeMap<&str, (u64, f64)> = BTreeMap::new();
    entries.iter().for_each(|entry| {
        let slot = by_source.entry(entry.source.as_str()).or_default();
        slot.0 += 1;
        slot.1 += entry.duration_ms();
    });
    Ok(json!({
        "count": entries.len(),
        "failed": entries.iter().filter(|entry| entry.error.is_some()).count(),
        "timeline": timeline,
        "slowest": slowest,
        "errors": errors,
        "cache": {
            "hits": entries.iter().map(|entry| metric(entry, CACHE_HITS)).sum::<f64>(),
            "misses": entries.iter().map(|entry| metric(entry, CACHE_MISSES)).sum::<f64>(),
        },
        "sources": by_source.into_iter().map(|(source, (count, total))| json!({ "source": source, "count": count, "duration": total })).collect::<Vec<_>>(),
    }))
}

fn export(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let writer = FORMATS
        .iter()
        .find(|(name, _)| *name == extension)
        .map_or(lines as Writer, |(_, writer)| *writer);
    let entries = picked(args);
    std::fs::write(&path, writer(&entries))?;
    Ok(json!({ "path": path, "entries": entries.len() }))
}

fn clear(_: &Studio, _: &Value) -> Result<Value, Fault> {
    sink::clear();
    Ok(json!({ "cleared": true }))
}

fn level(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "level")?;
    let level =
        Level::parse(&name).ok_or_else(|| Fault::new(format!("no log level named {name}")))?;
    activity::floor(level);
    Ok(json!({ "level": level.name() }))
}

inventory::submit! { Endpoint("logs.list", list) }
inventory::submit! { Endpoint("logs.metrics", metrics) }
inventory::submit! { Endpoint("logs.export", export) }
inventory::submit! { Endpoint("logs.clear", clear) }
inventory::submit! { Endpoint("logs.level", level) }
inventory::submit! { Kind("logs.export", "Exported the run log") }
inventory::submit! { Trace("logs.export", "logs.export", Source::Result("/path")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn logs_runs_with_their_metrics_filters_and_exports_them() {
        let dir = std::env::temp_dir().join(format!("sera-logs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        let sample = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let id = sample["id"].clone();
        dispatch(&studio, "table.duplicates", &json!({ "id": id })).unwrap();
        dispatch(&studio, "table.duplicates", &json!({ "id": 999 })).unwrap_err();
        let listed = dispatch(&studio, "logs.list", &json!({ "source": "explorer" })).unwrap();
        let entries = listed["entries"].as_array().unwrap();
        let found = entries.iter().rev().find(|e| e["error"].is_null()).unwrap();
        assert_eq!(found["action"], json!("table.duplicates"));
        assert!(found["metrics"]["rows_in"].as_u64().unwrap() > 0);
        assert!(found["metrics"]["duration_ms"].as_f64().is_some());
        let failed = entries
            .iter()
            .rev()
            .find(|e| !e["error"].is_null())
            .unwrap();
        assert_eq!(failed["level"], json!("error"));
        assert!(listed["sources"]
            .as_array()
            .unwrap()
            .contains(&json!("import")));
        let opened = dispatch(
            &studio,
            "logs.list",
            &json!({ "source": "import", "text": "retail" }),
        )
        .unwrap();
        assert!(opened["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["metrics"]["rows_out"].as_u64() > Some(0)));
        let measured = dispatch(&studio, "logs.metrics", &json!({ "source": "explorer" })).unwrap();
        assert!(measured["failed"].as_u64().unwrap() >= 1);
        assert!(!measured["slowest"].as_array().unwrap().is_empty());
        let csv = dir.join("runs.csv");
        dispatch(
            &studio,
            "logs.export",
            &json!({ "path": csv, "source": "explorer" }),
        )
        .unwrap();
        let text = std::fs::read_to_string(&csv).unwrap();
        assert!(
            text.starts_with("start,end,level,source,action,detail,run,error,duration_ms,cpu_ms")
        );
        assert!(text.contains("table.duplicates"));
        let jsonl = dir.join("runs.jsonl");
        dispatch(
            &studio,
            "logs.export",
            &json!({ "path": jsonl, "level": "error" }),
        )
        .unwrap();
        let lines = std::fs::read_to_string(&jsonl).unwrap();
        assert!(lines
            .lines()
            .all(|line| serde_json::from_str::<Value>(line).unwrap()["level"] == json!("error")));
        assert!(dispatch(&studio, "logs.level", &json!({ "level": "loud" })).is_err());
    }
}
