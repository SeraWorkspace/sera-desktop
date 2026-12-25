use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use sera_desktop_core::{sink, source, timeline::Timeline, Fingerprint, Table};

use crate::{Fault, Settings};

const FOLDER: &str = "timeline";
const INDEX: &str = "timeline.json";
const OBJECTS: &str = "objects";
const UNSAVED: &str = "unsaved";
const STAGED: &str = "tmp";

pub const TABLE: &str = "parquet";
pub const STATE: &str = "json";
pub const LIMIT: usize = 400;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn encode(table: &Table) -> Result<Vec<u8>, Fault> {
    let sink = sink::find(TABLE).ok_or_else(|| Fault::new("no parquet writer"))?;

    Ok(sink.bytes(table)?)
}

pub fn seal(table: &Table) -> Result<String, Fault> {
    let bytes = encode(table)?;

    Ok(Fingerprint::bytes(&bytes).to_string())
}

fn staged(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let staging = path.with_extension(STAGED);

    fs::write(&staging, bytes)?;
    fs::rename(staging, path)
}

pub struct Store(PathBuf);

impl Store {
    pub fn new(settings: &Settings, project: Option<&Path>) -> Self {
        let key = project.map_or_else(
            || UNSAVED.to_owned(),
            |path| path.to_string_lossy().to_lowercase(),
        );
        let folder = Fingerprint::of(&key).to_string();

        Self(settings.directory().join(FOLDER).join(folder))
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    fn objects(&self) -> impl Iterator<Item = fs::DirEntry> {
        fs::read_dir(self.0.join(OBJECTS))
            .into_iter()
            .flatten()
            .flatten()
    }

    pub fn load(&self) -> Timeline {
        fs::read_to_string(self.0.join(INDEX))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, timeline: &Timeline) -> io::Result<()> {
        fs::create_dir_all(&self.0)?;

        staged(&self.0.join(INDEX), &serde_json::to_vec(timeline)?)
    }

    pub fn object(&self, id: &str, extension: &str) -> PathBuf {
        self.0.join(OBJECTS).join(format!("{id}.{extension}"))
    }

    pub fn put(&self, bytes: &[u8], extension: &str) -> io::Result<String> {
        let id = Fingerprint::bytes(bytes).to_string();
        let path = self.object(&id, extension);

        if !path.exists() {
            fs::create_dir_all(self.0.join(OBJECTS))?;
            staged(&path, bytes)?;
        }

        Ok(id)
    }

    pub fn text(&self, id: &str) -> Result<String, Fault> {
        fs::read_to_string(self.object(id, STATE))
            .map_err(|_| Fault::new("this moment is no longer stored"))
    }

    pub fn table(&self, id: &str) -> Result<Table, Fault> {
        Ok(source::open(&self.object(id, TABLE))?)
    }

    pub fn sweep(&self, used: &BTreeSet<String>) -> usize {
        let unused = |path: &PathBuf| {
            path.file_stem()
                .is_some_and(|stem| !used.contains(&*stem.to_string_lossy()))
        };

        self.objects()
            .map(|entry| entry.path())
            .filter(unused)
            .filter(|path| fs::remove_file(path).is_ok())
            .count()
    }

    pub fn usage(&self) -> (usize, u64) {
        self.objects()
            .filter_map(|entry| entry.metadata().ok())
            .fold((0, 0), |(count, bytes), meta| {
                (count + 1, bytes + meta.len())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sera_desktop_core::timeline::Data;

    #[test]
    fn objects_are_stored_once_and_swept_when_unused() {
        let dir = std::env::temp_dir().join(format!("sera-timeline-store-{}", std::process::id()));
        let settings = Settings::default();

        settings.attach(&dir.join("settings.json"));

        let store = Store::new(&settings, Some(Path::new("C:/Work/Q3.sera")));
        let same = Store::new(&settings, Some(Path::new("c:/work/q3.sera")));
        let unsaved = Store::new(&settings, None);

        assert_eq!(store.folder(), same.folder());
        assert_ne!(store.folder(), unsaved.folder());

        let first = store.put(b"{\"a\":1}", STATE).unwrap();
        let again = store.put(b"{\"a\":1}", STATE).unwrap();
        let second = store.put(b"{\"a\":2}", STATE).unwrap();

        assert_eq!(again, first);
        assert_eq!(store.usage().0, 2);
        assert_eq!(store.text(&first).unwrap(), "{\"a\":1}");

        let mut timeline = Timeline::default();

        timeline.record(first.clone(), vec![Data::default()], Vec::new(), 1);
        store.save(&timeline).unwrap();

        assert_eq!(store.load(), timeline);
        assert_eq!(store.sweep(&timeline.objects()), 1);
        assert!(store.text(&second).is_err());

        let _ = fs::remove_dir_all(dir);
    }
}
