use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use sera_desktop_core::{sink, source, Fingerprint, Table};

use crate::{Fault, Settings};

const FOLDER: &str = "versions";
const INDEX: &str = "index.json";
const FORMAT: &str = "parquet";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Meta {
    pub id: String,
    pub number: usize,
    pub name: String,
    pub saved: u128,
    pub rows: usize,
    pub columns: usize,
    pub bytes: u64,
    pub source: String,
}

impl Meta {
    pub fn label(&self) -> String {
        match self.name.trim() {
            "" => format!("version {}", self.number),
            name => format!("v{} · {name}", self.number),
        }
    }

    fn file(&self) -> String {
        format!("{}.{FORMAT}", self.id)
    }
}

pub struct Versions(PathBuf);

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn plain(text: &str) -> String {
    text.chars()
        .map(|c| match c.is_alphanumeric() || " -_".contains(c) {
            true => c,
            false => '-',
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

impl Versions {
    pub fn new(settings: &Settings) -> Self {
        Self(settings.directory().join(FOLDER))
    }

    fn folder(&self, key: &str) -> PathBuf {
        self.0.join(Fingerprint::of(key).to_string())
    }

    pub fn list(&self, key: &str) -> Vec<Meta> {
        fs::read_to_string(self.folder(key).join(INDEX))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write(&self, key: &str, list: &[Meta]) -> io::Result<()> {
        let folder = self.folder(key);
        fs::create_dir_all(&folder)?;
        let staging = folder.join(format!("{INDEX}.tmp"));
        fs::write(&staging, serde_json::to_vec_pretty(list)?)?;
        fs::rename(staging, folder.join(INDEX))
    }

    pub fn save(&self, key: &str, name: &str, table: &Table) -> Result<Meta, Fault> {
        let mut list = self.list(key);
        let sink = sink::find(FORMAT).ok_or_else(|| Fault::new("no parquet writer"))?;
        let bytes = sink.bytes(table)?;
        let saved = now();
        let (rows, columns) = table.shape();
        let number = list.iter().map(|m| m.number).max().unwrap_or(0) + 1;
        let meta = Meta {
            id: Fingerprint::of(&(key, saved, number, &bytes)).to_string(),
            number,
            name: name.trim().to_owned(),
            saved,
            rows,
            columns,
            bytes: bytes.len() as u64,
            source: key.to_owned(),
        };
        let folder = self.folder(key);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(meta.file()), bytes)?;
        list.push(meta.clone());
        self.write(key, &list)?;
        Ok(meta)
    }

    pub fn find(&self, key: &str, id: &str) -> Result<Meta, Fault> {
        self.list(key)
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| Fault::new("this version no longer exists"))
    }

    pub fn path(&self, key: &str, meta: &Meta) -> PathBuf {
        self.folder(key).join(meta.file())
    }

    pub fn load(&self, key: &str, id: &str) -> Result<(Meta, Table), Fault> {
        let meta = self.find(key, id)?;
        let table = source::open(&self.path(key, &meta))?;
        Ok((meta, table))
    }

    pub fn restore(&self, key: &str, id: &str, data: &Path) -> Result<PathBuf, Fault> {
        let meta = self.find(key, id)?;
        let stem = data
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let target = self.0.join("restored").join(format!(
            "{} {}.{FORMAT}",
            plain(&stem),
            plain(&meta.label())
        ));
        fs::create_dir_all(target.parent().unwrap_or(&self.0))?;
        fs::copy(self.path(key, &meta), &target)?;
        Ok(target)
    }

    pub fn remove(&self, key: &str, id: &str) -> Result<Meta, Fault> {
        let (gone, kept): (Vec<Meta>, Vec<Meta>) =
            self.list(key).into_iter().partition(|m| m.id == id);
        let meta = gone
            .into_iter()
            .next()
            .ok_or_else(|| Fault::new("this version no longer exists"))?;
        let _ = fs::remove_file(self.path(key, &meta));
        self.write(key, &kept)?;
        Ok(meta)
    }
}
