use std::{
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use sera_desktop_core::{repro::Snapshot, Fingerprint};

use crate::{ipc::endpoints::scripts::Pipeline, Fault, Settings};

const FOLDER: &str = "captures";
const INDEX: &str = "index.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Capture {
    pub id: String,
    pub number: usize,
    pub name: String,
    pub taken: u128,
    pub data: String,
    pub result: String,
    pub rows: usize,
    pub columns: usize,
    pub environment: BTreeMap<String, String>,
    pub pipeline: Pipeline,
    pub processes: Value,
}

fn hex(text: &str) -> Fingerprint {
    Fingerprint(u64::from_str_radix(text, 16).unwrap_or_default())
}

impl Capture {
    pub fn label(&self) -> String {
        match self.name.trim() {
            "" => format!("run {}", self.number),
            name => format!("run {} · {name}", self.number),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            data: hex(&self.data),
            result: hex(&self.result),
            shape: (self.rows, self.columns),
            environment: self.environment.clone(),
        }
    }

    pub fn recorded(mut self, snapshot: &Snapshot) -> Self {
        self.data = snapshot.data.to_string();
        self.result = snapshot.result.to_string();
        (self.rows, self.columns) = snapshot.shape;
        self.environment = snapshot.environment.clone();
        self
    }
}

pub struct Captures(PathBuf);

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

impl Captures {
    pub fn new(settings: &Settings) -> Self {
        Self(settings.directory().join(FOLDER))
    }

    fn index(&self, key: &str) -> PathBuf {
        self.0.join(Fingerprint::of(key).to_string()).join(INDEX)
    }

    pub fn list(&self, key: &str) -> Vec<Capture> {
        fs::read_to_string(self.index(key))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write(&self, key: &str, list: &[Capture]) -> io::Result<()> {
        let index = self.index(key);
        if let Some(folder) = index.parent() {
            fs::create_dir_all(folder)?;
        }
        let staging = index.with_extension("tmp");
        fs::write(&staging, serde_json::to_vec_pretty(list)?)?;
        fs::rename(staging, index)
    }

    pub fn keep(&self, key: &str, capture: Capture) -> Result<Capture, Fault> {
        let mut list = self.list(key);
        let taken = now();
        let number = list.iter().map(|c| c.number).max().unwrap_or(0) + 1;
        let kept = Capture {
            id: Fingerprint::of(&(key, taken, number, &capture.result)).to_string(),
            number,
            taken,
            name: capture.name.trim().to_owned(),
            ..capture
        };
        list.push(kept.clone());
        self.write(key, &list)?;
        Ok(kept)
    }

    pub fn find(&self, key: &str, id: &str) -> Result<Capture, Fault> {
        self.list(key)
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| Fault::new("this run record no longer exists"))
    }

    pub fn remove(&self, key: &str, id: &str) -> Result<Capture, Fault> {
        let (gone, kept): (Vec<Capture>, Vec<Capture>) =
            self.list(key).into_iter().partition(|c| c.id == id);
        let capture = gone
            .into_iter()
            .next()
            .ok_or_else(|| Fault::new("this run record no longer exists"))?;
        self.write(key, &kept)?;
        Ok(capture)
    }
}
