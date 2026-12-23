use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};

use serde_json::{json, Map, Value};

use sera_desktop_core::{flow, Fingerprint};

use super::FLOW;

const STEPS: &str = "steps.jsonl";
const FOLDER: &str = "sera-flow";
const CONTROL: &str = "control.txt";
const SCRIPT: &str = "script.py";
const PLAN: &str = "--plan";
const STALE: Duration = Duration::from_secs(7 * 24 * 3600);
const STOP: &str = "stop";
const WORDS: [&str; 4] = ["continue", "step", "finish", STOP];
const SITE: [&str; 9] = [
    "label",
    "name",
    "code",
    "line",
    "end",
    "file",
    "function",
    "section",
    "statement",
];

#[derive(Default)]
struct Ticket {
    lines: Vec<Value>,
    output: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Flows {
    running: Mutex<HashMap<String, Ticket>>,
    last: Mutex<HashMap<usize, Vec<Value>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Flows {
    pub fn begin(&self, ticket: &str) -> Arc<AtomicBool> {
        let mut running = lock(&self.running);
        let entry = running.entry(ticket.to_owned()).or_default();
        entry.cancel.store(false, Ordering::SeqCst);
        entry.cancel.clone()
    }

    pub fn track(&self, ticket: &str, lines: Vec<Value>, output: &Path) {
        let mut running = lock(&self.running);
        let entry = running.entry(ticket.to_owned()).or_default();
        entry.lines = lines;
        entry.output = Some(output.to_owned());
    }

    pub fn finish(&self, ticket: &str) {
        lock(&self.running).remove(ticket);
    }

    pub fn progress(&self, ticket: &str) -> Option<Vec<Value>> {
        lock(&self.running)
            .get(ticket)
            .map(|entry| entry.lines.clone())
    }

    pub fn control(&self, ticket: &str, word: &str) -> io::Result<bool> {
        if !WORDS.contains(&word) {
            return Err(io::Error::other(format!("unknown control {word}")));
        }
        let running = lock(&self.running);
        let Some(entry) = running.get(ticket) else {
            return Ok(false);
        };
        if word == STOP {
            entry.cancel.store(true, Ordering::SeqCst);
            return Ok(true);
        }
        let Some(output) = &entry.output else {
            return Ok(false);
        };
        fs::write(output.join(CONTROL), word)?;
        Ok(true)
    }

    pub fn swap(&self, dataset: usize, nodes: Vec<Value>) -> Vec<Value> {
        lock(&self.last).insert(dataset, nodes).unwrap_or_default()
    }
}

pub fn read(output: &Path) -> Vec<Value> {
    fs::read_to_string(output.join(STEPS))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

pub struct Lines<'a>(pub &'a [Value]);

fn kind(role: &str, name: &str) -> Value {
    json!(flow::classify(role, name).id())
}

fn merge(into: &mut Map<String, Value>, from: &Value) {
    if let Some(fields) = from.as_object() {
        fields.iter().for_each(|(key, value)| {
            into.insert(key.clone(), value.clone());
        });
    }
}

impl Lines<'_> {
    fn sites(&self) -> Vec<Value> {
        let planned = self
            .0
            .iter()
            .filter_map(|line| line["plan"]["sites"].as_array());
        let imported = self.0.iter().filter_map(|line| line["sites"].as_array());
        planned
            .chain(imported)
            .flatten()
            .map(|site| {
                let mut site = site.clone();
                site["kind"] = kind(
                    site["role"].as_str().unwrap_or_default(),
                    site["name"].as_str().unwrap_or_default(),
                );
                site
            })
            .collect()
    }

    pub fn plan(&self) -> Value {
        let mut plan = self
            .0
            .iter()
            .find_map(|line| line.get("plan").cloned())
            .unwrap_or_else(|| json!({ "sections": [], "statements": [], "sites": [] }));
        plan["sites"] = Value::Array(self.sites());
        plan
    }

    fn known(&self) -> HashMap<String, Value> {
        let statements = self
            .0
            .iter()
            .filter_map(|line| line["plan"]["statements"].as_array())
            .flatten()
            .filter_map(|statement| {
                let id = statement["node"].as_str()?.to_owned();
                Some((
                    id,
                    json!({
                        "label": statement["title"],
                        "code": statement["code"],
                        "line": statement["line"],
                        "end": statement["end"],
                        "section": statement["section"],
                        "statement": statement["index"],
                        "file": SCRIPT,
                    }),
                ))
            });
        self.sites()
            .into_iter()
            .filter_map(|site| Some((site["id"].as_str()?.to_owned(), site)))
            .chain(statements)
            .collect()
    }

    pub fn nodes(&self) -> Vec<Value> {
        let known = self.known();
        let mut order: Vec<String> = Vec::new();
        let mut merged: HashMap<String, Map<String, Value>> = HashMap::new();
        self.0
            .iter()
            .filter_map(|line| Some((line["node"].as_str()?, line)))
            .for_each(|(id, line)| {
                let entry = merged.entry(id.to_owned()).or_insert_with(|| {
                    order.push(id.to_owned());
                    Map::new()
                });
                merge(entry, line);
            });
        order
            .into_iter()
            .filter_map(|id| {
                let mut node = merged.remove(&id)?;
                let site = known.get(&id).cloned().unwrap_or(Value::Null);
                let given = id.strip_prefix("in:").map(|name| json!(name));
                SITE.iter().for_each(|key| {
                    let value = given
                        .clone()
                        .filter(|_| matches!(*key, "label" | "name"))
                        .unwrap_or_else(|| site[*key].clone());
                    node.entry(*key).or_insert(value);
                });
                let role = node["role"].as_str().unwrap_or_default().to_owned();
                let name = node["name"].as_str().unwrap_or_default().to_owned();
                node.insert("kind".into(), kind(&role, &name));
                node.remove("first");
                Some(Value::Object(node))
            })
            .collect()
    }

    pub fn statements(&self) -> Vec<Value> {
        let mut found: Vec<Value> = Vec::new();
        self.0
            .iter()
            .filter(|line| line.get("statement").is_some() && line.get("node").is_none())
            .for_each(|line| {
                let index = &line["statement"];
                match found.iter_mut().find(|known| known["statement"] == *index) {
                    Some(known) => *known = line.clone(),
                    None => found.push(line.clone()),
                }
            });
        found
    }

    pub fn state(&self) -> Value {
        let mut running: Option<&Value> = None;
        let mut paused: Option<&Value> = None;
        let mut stopped = false;
        self.0.iter().for_each(|line| {
            if line.get("enter").is_some() {
                running = Some(&line["enter"]);
            } else if line.get("paused").is_some() {
                paused = Some(line);
                running = Some(&line["paused"]);
            } else if line.get("resumed").is_some() {
                paused = None;
            } else if line.get("stopped").is_some() {
                stopped = true;
            } else if line.get("node").is_some() && running == Some(&line["node"]) {
                running = None;
            }
        });
        json!({ "running": running, "paused": paused, "stopped": stopped })
    }

    pub fn summary(&self) -> Value {
        json!({
            "plan": self.plan(),
            "nodes": self.nodes(),
            "statements": self.statements(),
            "state": self.state(),
        })
    }
}

pub fn kinds() -> Value {
    json!(flow::kinds()
        .into_iter()
        .map(|kind| json!({ "id": kind.id(), "label": kind.label(), "icon": kind.icon() }))
        .collect::<Vec<_>>())
}

pub fn plan(interpreter: &str, code: &str) -> io::Result<Value> {
    let folder = std::env::temp_dir().join(format!("sera-flow-plan-{}", std::process::id()));
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(FLOW.0), FLOW.1)?;
    fs::write(folder.join(SCRIPT), code)?;
    let output = Command::new(interpreter)
        .arg(folder.join(FLOW.0))
        .arg(folder.join(SCRIPT))
        .arg(PLAN)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("could not start {interpreter}: {error}"),
            )
        })?;
    let found: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        io::Error::other(super::clip(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    })?;
    let lines = [json!({ "plan": found })];
    let mut plan = Lines(&lines).plan();
    plan["error"] = found["error"].clone();
    Ok(plan)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_node_records_with_their_sites_and_reads_the_run_state() {
        let statement = json!({ "index": 0, "node": "sab", "title": "x = rows", "line": 1, "end": 1, "section": 0, "code": "x = rows" });
        let site = json!({ "id": "ab.0", "role": "call", "name": "merge", "label": "a.merge(b)", "line": 2 });
        let lines = vec![
            json!({ "plan": { "sections": [], "statements": [statement], "sites": [site] } }),
            json!({ "node": "in:df", "role": "source", "inputs": [] }),
            json!({ "statement": 0, "running": true }),
            json!({ "enter": "ab.0" }),
            json!({ "node": "ab.0", "role": "call", "calls": 1, "inputs": ["in:df"], "first": true }),
            json!({ "node": "ab.0", "role": "call", "calls": 3, "inputs": ["in:df"] }),
            json!({ "node": "sab", "role": "statement", "inputs": [] }),
            json!({ "statement": 0, "ok": true }),
            json!({ "enter": "ab.1" }),
            json!({ "paused": "ab.1", "inputs": [] }),
        ];
        let lines = Lines(&lines);
        let nodes = lines.nodes();
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0]["label"], json!("df"));
        assert_eq!(nodes[0]["kind"], json!("source"));
        assert_eq!(nodes[1]["calls"], json!(3));
        assert_eq!(nodes[1]["label"], json!("a.merge(b)"));
        assert_eq!(nodes[1]["kind"], json!("combine"));
        assert!(nodes[1].get("first").is_none());
        assert_eq!(nodes[2]["label"], json!("x = rows"));
        assert_eq!(nodes[2]["kind"], json!("statement"));
        assert_eq!(
            lines.statements(),
            vec![json!({ "statement": 0, "ok": true })]
        );
        let state = lines.state();
        assert_eq!(state["running"], json!("ab.1"));
        assert_eq!(state["paused"]["paused"], json!("ab.1"));
        assert_eq!(lines.plan()["sites"][0]["kind"], json!("combine"));
        let flows = Flows::default();
        let cancel = flows.begin("t");
        assert!(!flows.control("t", "continue").unwrap());
        assert!(flows.control("t", STOP).unwrap() && cancel.load(Ordering::SeqCst));
        assert!(flows.control("t", "jump").is_err());
    }
}
