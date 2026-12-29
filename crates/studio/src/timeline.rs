use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

use sera_desktop_core::{sink, source, timeline::Timeline, Fingerprint, Table};

use crate::{Fault, Settings};

const FOLDER: &str = "timeline";
const INDEX: &str = "timeline.json";
const OBJECTS: &str = "objects";
const UNSAVED: &str = "unsaved";
const STAGED: &str = "tmp";
const RECORDING: &str = "timeline.recording";

pub const RESTORED: &str = "restored";
pub const RESTORE: &str = "restore.sera";
pub const TABLE: &str = "parquet";
pub const STATE: &str = "json";
pub const LIMIT: usize = 400;
pub const BUDGET: u64 = 2 * 1024 * 1024 * 1024;

pub fn recording(settings: &Settings) -> bool {
    settings.get(RECORDING) != Some(Value::Bool(false))
}

pub fn switch(settings: &Settings, on: bool) -> io::Result<()> {
    let value = match on {
        true => Value::Null,
        false => Value::Bool(false),
    };

    settings.set(RECORDING, value)
}

#[derive(Default)]
pub struct Timelines(Mutex<()>);

impl Timelines {
    pub fn hold(&self) -> MutexGuard<'_, ()> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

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

fn same(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

fn removed(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn files(folder: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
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

    pub fn every(settings: &Settings) -> Vec<Self> {
        fs::read_dir(settings.directory().join(FOLDER))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .map(Self)
            .collect()
    }

    pub fn erase(&self, open: &[PathBuf]) -> Result<usize, Fault> {
        let open: BTreeSet<String> = open.iter().map(|path| same(path)).collect();
        let indexes = [INDEX, RESTORE].map(|name| self.0.join(name));
        let objects = files(&self.0.join(OBJECTS));
        let copies: Vec<PathBuf> = files(&self.0.join(RESTORED)).collect();
        let (kept, spare): (Vec<_>, Vec<_>) = copies
            .into_iter()
            .partition(|path| open.contains(&same(path)));

        for path in indexes.into_iter().chain(objects).chain(spare) {
            removed(&path).map_err(|e| {
                Fault::new(format!(
                    "{} could not be erased, close what uses it and erase again: {e}",
                    path.display()
                ))
            })?;
        }

        Ok(kept.len())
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

    pub fn load(&self) -> Result<Timeline, Fault> {
        let path = self.0.join(INDEX);
        let unreadable = |cause: String| {
            Fault::new(format!(
                "the timeline cannot be read, so nothing is recorded: {cause}. Restore or rename {} to start again",
                path.display()
            ))
        };

        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| unreadable(e.to_string())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Timeline::default()),
            Err(e) => Err(unreadable(e.to_string())),
        }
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

    pub fn prune(&self, timeline: &mut Timeline, limit: usize, budget: u64) {
        let halved = |limit: &usize| (*limit > 1).then_some(limit / 2);
        let fits = |store: &Self| store.usage().1 <= budget;

        for limit in std::iter::successors(Some(limit), halved) {
            if timeline.moments.len() <= limit && fits(self) {
                break;
            }

            self.sweep(&timeline.trim(limit));

            if fits(self) {
                break;
            }
        }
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

        assert_eq!(store.load().unwrap(), timeline);
        assert_eq!(store.sweep(&timeline.objects()), 1);
        assert!(store.text(&second).is_err());

        fs::write(store.folder().join(INDEX), "{ broken").unwrap();

        let refused = store.load().err().unwrap().to_string();

        assert!(refused.starts_with("the timeline cannot be read"));
        assert!(refused.contains(INDEX));
        assert_eq!(unsaved.load().unwrap(), Timeline::default());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn erasing_leaves_only_the_copies_an_open_dataset_reads() {
        let dir = std::env::temp_dir().join(format!("sera-timeline-erase-{}", std::process::id()));
        let settings = Settings::default();

        settings.attach(&dir.join("settings.json"));

        let store = Store::new(&settings, None);
        let copies = store.folder().join(RESTORED);
        let (read, spare) = (copies.join("read.parquet"), copies.join("spare.parquet"));

        store.put(b"{}", STATE).unwrap();
        store.save(&Timeline::default()).unwrap();
        fs::create_dir_all(&copies).unwrap();
        fs::write(&read, "rows").unwrap();
        fs::write(&spare, "rows").unwrap();
        fs::write(store.folder().join(INDEX), "{ broken").unwrap();

        let opened = PathBuf::from(read.to_string_lossy().replace('\\', "/"));

        assert_eq!(Store::every(&settings).len(), 1);
        assert_eq!(store.erase(&[opened]).unwrap(), 1);
        assert_eq!(store.usage(), (0, 0));
        assert_eq!(store.load().unwrap(), Timeline::default());
        assert!(read.exists());
        assert!(!spare.exists());
        assert_eq!(store.erase(&[]).unwrap(), 0);
        assert!(!read.exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_oldest_moments_leave_when_the_store_is_over_its_budget() {
        let dir = std::env::temp_dir().join(format!("sera-timeline-prune-{}", std::process::id()));
        let settings = Settings::default();

        settings.attach(&dir.join("settings.json"));

        let store = Store::new(&settings, None);
        let mut timeline = Timeline::default();

        for at in 0..8u8 {
            let id = store.put(&[at; 100], STATE).unwrap();

            timeline.record(id, Vec::new(), Vec::new(), at.into());
        }

        store.prune(&mut timeline, 8, 1_000);

        assert_eq!(timeline.moments.len(), 8);

        let first = timeline.moments[0].id.clone();

        timeline.checkpoint(&first, "kept");
        store.prune(&mut timeline, 8, 350);

        assert_eq!(timeline.moments.len(), 3);
        assert_eq!(timeline.moments[0].name, "kept");
        assert_eq!(store.usage(), (3, 300));

        let _ = fs::remove_dir_all(dir);
    }
}
