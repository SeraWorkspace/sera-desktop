mod actor;
mod kind;
mod trace;

use std::{
    io::Write,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Value};

pub use actor::Actor;
pub use kind::Kind;
pub use trace::{Source, Trace};

use crate::Settings;

pub const EVENT: &str = "journal";
const FILE: &str = "activity.jsonl";

type Listener = Box<dyn Fn(&Value) + Send + Sync>;

#[derive(Default)]
struct Book {
    file: Option<PathBuf>,
    memory: Vec<Value>,
}

#[derive(Default)]
pub struct Journal {
    book: Mutex<Book>,
    listener: Mutex<Option<Listener>>,
}

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn guard<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Journal {
    pub fn attach(&self, settings: &Settings) {
        guard(&self.book).file = Some(settings.directory().join(FILE));
    }

    pub fn listen(&self, listener: impl Fn(&Value) + Send + Sync + 'static) {
        *guard(&self.listener) = Some(Box::new(listener));
    }

    pub fn record(&self, actor: &Actor, kind: &str, detail: &str) -> std::io::Result<Value> {
        let entry = json!({
            "at": now(),
            "actor": actor.name,
            "role": actor.role,
            "kind": kind,
            "detail": detail,
        });
        let mut book = guard(&self.book);
        match book.file.clone() {
            Some(file) => {
                file.parent().map(std::fs::create_dir_all).transpose()?;
                let mut out = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(file)?;
                writeln!(out, "{entry}")?;
            }
            None => book.memory.push(entry.clone()),
        }
        drop(book);
        if let Some(listener) = guard(&self.listener).as_ref() {
            listener(&entry);
        }
        Ok(entry)
    }

    pub fn entries(&self) -> Vec<Value> {
        let book = guard(&self.book);
        match &book.file {
            Some(file) => std::fs::read_to_string(file)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect(),
            None => book.memory.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_lines_that_survive_a_restart() {
        let settings = Settings::default();
        let dir = std::env::temp_dir().join(format!("sera-journal-{}", std::process::id()));
        settings.attach(&dir.join("settings.json"));
        let _ = std::fs::remove_file(dir.join(FILE));
        let journal = Journal::default();
        journal.attach(&settings);
        let heard = std::sync::Arc::new(Mutex::new(Vec::new()));
        let sink = heard.clone();
        journal.listen(move |entry| guard(&sink).push(entry["kind"].clone()));
        let ada = Actor::new("Ada", "host");
        journal.record(&ada, "dataset.open", "sales.csv").unwrap();
        journal.record(&ada, "chart.change", "bar").unwrap();
        let reopened = Journal::default();
        reopened.attach(&settings);
        let entries = reopened.entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(
            (entries[0]["actor"].clone(), entries[0]["detail"].clone()),
            (json!("Ada"), json!("sales.csv"))
        );
        assert_eq!(
            *guard(&heard),
            vec![json!("dataset.open"), json!("chart.change")]
        );
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(text.lines().count(), 2);
    }
}
