use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use serde_json::Value;

use sera_desktop_core::Fingerprint;

const STEPS: &str = "steps.jsonl";
const FOLDER: &str = "sera-flow";
const STALE: Duration = Duration::from_secs(7 * 24 * 3600);

#[derive(Default)]
pub struct Flows {
    running: Mutex<HashMap<String, Vec<Value>>>,
    last: Mutex<HashMap<usize, Vec<Value>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Flows {
    pub fn track(&self, ticket: &str, lines: Vec<Value>) {
        lock(&self.running).insert(ticket.to_owned(), lines);
    }

    pub fn finish(&self, ticket: &str) {
        lock(&self.running).remove(ticket);
    }

    pub fn progress(&self, ticket: &str) -> Option<Vec<Value>> {
        lock(&self.running).get(ticket).cloned()
    }

    pub fn swap(&self, dataset: usize, lines: Vec<Value>) -> Vec<Value> {
        lock(&self.last).insert(dataset, lines).unwrap_or_default()
    }
}

pub fn read(output: &Path) -> Vec<Value> {
    fs::read_to_string(output.join(STEPS))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

pub fn plan(lines: &[Value]) -> Value {
    lines
        .iter()
        .find_map(|line| line.get("plan").cloned())
        .unwrap_or_else(|| Value::Array(Vec::new()))
}

pub fn steps(lines: &[Value]) -> Vec<Value> {
    lines
        .iter()
        .filter(|line| line.get("index").is_some())
        .cloned()
        .collect()
}

pub fn given(lines: &[Value]) -> Value {
    lines
        .iter()
        .find_map(|line| line.get("given").cloned())
        .unwrap_or_else(|| Value::Array(Vec::new()))
}

pub fn cache(seed: Fingerprint) -> PathBuf {
    std::env::temp_dir().join(FOLDER).join(seed.to_string())
}

pub fn forget(seed: Fingerprint) -> usize {
    let folder = cache(seed);
    let removed = fs::read_dir(&folder).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|e| e == "pickle"))
            .count()
    });
    let _ = fs::remove_dir_all(folder);
    removed
}

pub fn prune() {
    let Ok(entries) = fs::read_dir(std::env::temp_dir().join(FOLDER)) else {
        return;
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|at| at.elapsed().ok())
                .is_some_and(|age| age > STALE)
        })
        .for_each(|entry| {
            let _ = fs::remove_dir_all(entry.path());
        });
}
