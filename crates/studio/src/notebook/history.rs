use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Value};

use sera_desktop_core::Fingerprint;

pub const FOLDER: &str = "notebook-history";
const KEEP: usize = 40;
const INDEX: &str = "index.json";

pub struct History(PathBuf);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

fn source(cell: &Value) -> String {
    match &cell["source"] {
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect(),
        other => other.as_str().unwrap_or_default().to_owned(),
    }
}

pub fn label(cell: &Value) -> String {
    source(cell)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect()
}

impl History {
    pub fn of(root: &Path, notebook: &Path) -> Self {
        Self(root.join(format!("{:016x}", Fingerprint::of(notebook).0)))
    }

    pub fn list(&self) -> Vec<Value> {
        fs::read_to_string(self.0.join(INDEX))
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
            .unwrap_or_default()
    }

    pub fn state(&self, id: u64) -> PathBuf {
        self.0.join(format!("{id}.pickle"))
    }

    fn cells(&self, id: u64) -> PathBuf {
        self.0.join(format!("{id}.json"))
    }

    pub fn begin(&self) -> io::Result<u64> {
        fs::create_dir_all(&self.0)?;
        let last = self.list().iter().filter_map(|e| e["id"].as_u64()).max();
        Ok(last.map_or(now(), |last| now().max(last + 1)))
    }

    pub fn record(&self, mut entry: Value, cells: &Value) -> io::Result<Value> {
        let id = entry["id"].as_u64().unwrap_or_default();
        entry["time"] = json!(id);
        fs::write(self.cells(id), serde_json::to_vec(cells)?)?;
        let mut list = self.list();
        list.push(entry.clone());
        let dropped = list.len().saturating_sub(KEEP);
        list.drain(..dropped).for_each(|old| {
            let old = old["id"].as_u64().unwrap_or_default();
            let _ = fs::remove_file(self.cells(old));
            let _ = fs::remove_file(self.state(old));
        });
        fs::write(self.0.join(INDEX), serde_json::to_vec_pretty(&list)?)?;
        Ok(entry)
    }

    pub fn get(&self, id: u64) -> io::Result<(Value, Value)> {
        let entry = self
            .list()
            .into_iter()
            .find(|e| e["id"].as_u64() == Some(id))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "this snapshot is gone"))?;
        let cells = serde_json::from_slice(&fs::read(self.cells(id))?)?;
        Ok((entry, cells))
    }

    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.0) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

fn change(before: Option<&str>, after: Option<&str>) -> Option<&'static str> {
    match (before, after) {
        (Some(a), Some(b)) if a == b => None,
        (Some(_), Some(_)) => Some("changed"),
        (None, Some(_)) => Some("added"),
        (Some(_), None) => Some("removed"),
        (None, None) => None,
    }
}

fn shown(variable: &Value) -> String {
    format!("{} {}", variable["type"], variable["preview"])
}

pub fn compare(before: &(Value, Value), after: &(Value, Value)) -> Value {
    let sources = |cells: &Value| -> Vec<String> {
        cells
            .as_array()
            .map(|cells| cells.iter().map(source).collect())
            .unwrap_or_default()
    };
    let (old, new) = (sources(&before.1), sources(&after.1));
    let cells: Vec<Value> = (0..old.len().max(new.len()))
        .filter_map(|at| {
            let (a, b) = (
                old.get(at).map(String::as_str),
                new.get(at).map(String::as_str),
            );
            change(a, b).map(|kind| json!({ "index": at, "change": kind, "before": a, "after": b }))
        })
        .collect();
    let named = |entry: &Value| -> BTreeMap<String, Value> {
        entry["variables"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str().map(|name| (name.to_owned(), v.clone())))
            .collect()
    };
    let (a, b) = (named(&before.0), named(&after.0));
    let mut names: Vec<&String> = a.keys().chain(b.keys()).collect();
    names.sort();
    names.dedup();
    let variables: Vec<Value> = names
        .into_iter()
        .filter_map(|name| {
            let (x, y) = (a.get(name).map(shown), b.get(name).map(shown));
            change(x.as_deref(), y.as_deref()).map(|kind| {
                json!({ "name": name, "change": kind, "before": a.get(name), "after": b.get(name) })
            })
        })
        .collect();
    json!({ "cells": cells, "variables": variables })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variable(name: &str, preview: &str) -> Value {
        json!({ "name": name, "type": "int", "preview": preview })
    }

    #[test]
    fn records_lists_prunes_and_compares_snapshots() {
        let root = std::env::temp_dir().join(format!("sera-history-{}", std::process::id()));
        let history = History::of(&root, Path::new("C:/data/review.ipynb"));
        history.clear().unwrap();
        let first = history.begin().unwrap();
        let cells = json!([{ "cell_type": "code", "source": ["x = 1\n", "x"] }]);
        history
            .record(
                json!({ "id": first, "variables": [variable("x", "1"), variable("y", "2")] }),
                &cells,
            )
            .unwrap();
        let second = history.begin().unwrap();
        assert!(second > first);
        let changed = json!([
            { "cell_type": "code", "source": "x = 5\nx" },
            { "cell_type": "markdown", "source": "# notes" }
        ]);
        history
            .record(
                json!({ "id": second, "variables": [variable("x", "5"), variable("z", "3")] }),
                &changed,
            )
            .unwrap();
        assert_eq!(history.list().len(), 2);
        let diff = compare(&history.get(first).unwrap(), &history.get(second).unwrap());
        assert_eq!(diff["cells"][0]["change"], "changed");
        assert_eq!(diff["cells"][1]["change"], "added");
        let kinds: Vec<_> = diff["variables"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                format!(
                    "{}:{}",
                    v["name"].as_str().unwrap(),
                    v["change"].as_str().unwrap()
                )
            })
            .collect();
        assert_eq!(kinds, ["x:changed", "y:removed", "z:added"]);
        for _ in 0..KEEP {
            let id = history.begin().unwrap();
            fs::write(history.state(id), b"state").unwrap();
            history.record(json!({ "id": id }), &cells).unwrap();
        }
        assert_eq!(history.list().len(), KEEP);
        assert!(history.get(first).is_err());
        assert!(!history.cells(first).exists());
        assert_eq!(label(&changed[1]), "# notes");
        history.clear().unwrap();
        assert!(history.list().is_empty());
    }
}
