mod dataset;

use std::path::{Path, PathBuf};

use crate::{
    cache::{Cache, Disk, Fingerprint, Usage},
    source::{self, SourceError, Watch, MAP_THRESHOLD},
    store::Table,
};

pub use dataset::{Dataset, DatasetId, Producer};

pub const DEFAULT_BUDGET: usize = 512 << 20;

pub struct Pending(PathBuf, Option<String>, usize, Fingerprint, Option<Disk>);

impl Pending {
    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn watch(&self) -> Watch {
        Watch::new(self.2)
    }

    pub fn read(&self, watch: &Watch) -> Result<Table, SourceError> {
        let disk = self
            .4
            .as_ref()
            .filter(|_| self.2 == usize::MAX && self.large());
        if let Some(table) = disk.and_then(|disk| disk.load(self.3)) {
            watch.begin(1);
            watch.finish();
            return Ok(table);
        }
        let table = source::open_watched(&self.0, self.1.as_deref(), watch)?;
        if let Some(disk) = disk {
            drop(disk.store(self.3, &table));
        }
        Ok(table)
    }

    fn large(&self) -> bool {
        std::fs::metadata(&self.0).is_ok_and(|meta| meta.len() >= MAP_THRESHOLD)
    }
}

pub struct Session {
    cache: Cache<crate::store::Table>,
    disk: Option<Disk>,
    datasets: Vec<Dataset>,
    next: usize,
}

impl Default for Session {
    fn default() -> Self {
        Self::with_budget(DEFAULT_BUDGET)
    }
}

impl Session {
    pub fn with_budget(budget: usize) -> Self {
        Self {
            cache: Cache::with_budget(budget),
            disk: None,
            datasets: Vec::new(),
            next: 0,
        }
    }

    pub fn attach(&mut self, disk: Disk) {
        self.disk = Some(disk);
    }

    pub fn disk(&self) -> Option<&Disk> {
        self.disk.as_ref()
    }

    pub fn open(&mut self, path: &Path) -> Result<DatasetId, SourceError> {
        self.open_section(path, None)
    }

    pub fn open_section(
        &mut self,
        path: &Path,
        section: Option<&str>,
    ) -> Result<DatasetId, SourceError> {
        match self.lookup(path, section, usize::MAX)? {
            Ok(id) => Ok(id),
            Err(pending) => {
                let table = pending.read(&pending.watch())?;
                Ok(self.admit(pending, table))
            }
        }
    }

    pub fn lookup(
        &mut self,
        path: &Path,
        section: Option<&str>,
        rows: usize,
    ) -> Result<Result<DatasetId, Pending>, SourceError> {
        let stamp = stamp(path)?;
        let fingerprint = match rows {
            usize::MAX => Fingerprint::of(&(stamp, section)),
            rows => Fingerprint::of(&(stamp, section, rows)),
        };
        if let Some(open) = self.datasets.iter().find(|d| d.fingerprint == fingerprint) {
            return Ok(Ok(open.id));
        }
        let pending = Pending(
            path.to_owned(),
            section.map(str::to_owned),
            rows,
            fingerprint,
            self.disk.clone(),
        );
        Ok(match self.cache.get(fingerprint) {
            Some(table) => Ok(self.insert(pending, table)),
            None => Err(pending),
        })
    }

    pub fn admit(&mut self, pending: Pending, table: Table) -> DatasetId {
        if let Some(open) = self.datasets.iter().find(|d| d.fingerprint == pending.3) {
            return open.id;
        }
        let table = self.cache.insert(pending.3, table);
        self.insert(pending, table)
    }

    fn insert(&mut self, pending: Pending, table: std::sync::Arc<Table>) -> DatasetId {
        let id = DatasetId(self.next);
        self.next += 1;
        self.datasets
            .push(Dataset::new(id, &pending.0, pending.3, table).in_section(pending.1.as_deref()));
        id
    }

    pub fn reload(&mut self, id: DatasetId) -> Result<bool, SourceError> {
        let Some(dataset) = self.dataset(id) else {
            return Ok(false);
        };
        let (path, section) = (dataset.path.clone(), dataset.section.clone());
        let fingerprint = Fingerprint::of(&(stamp(&path)?, section.as_deref()));
        if fingerprint == dataset.fingerprint {
            return Ok(false);
        }
        let table = self.cache.get_or_insert_with(fingerprint, || {
            source::open_section(&path, section.as_deref())
        })?;
        if let Some(dataset) = self.dataset_mut(id) {
            dataset.reload(fingerprint, table);
        }
        Ok(true)
    }

    pub fn produce(
        &mut self,
        path: &Path,
        producer: Producer,
    ) -> Result<(DatasetId, bool), SourceError> {
        let fingerprint = Fingerprint::of(&(stamp(path)?, producer.key()));
        let table = self.cache.insert(fingerprint, source::open(path)?);
        let made = self
            .datasets
            .iter_mut()
            .find(|d| d.producer.as_ref() == Some(&producer));
        if let Some(dataset) = made {
            dataset.path = path.to_owned();
            dataset.reload(fingerprint, table);
            return Ok((dataset.id, false));
        }
        let id = DatasetId(self.next);
        self.next += 1;
        let mut dataset = Dataset::new(id, path, fingerprint, table);
        dataset.producer = Some(producer);
        self.datasets.push(dataset);
        Ok((id, true))
    }

    pub fn retire(&mut self, owner: &Path, kept: &[String]) -> Vec<DatasetId> {
        let gone: Vec<DatasetId> = self
            .datasets
            .iter()
            .filter(|d| {
                d.producer
                    .as_ref()
                    .is_some_and(|p| p.owner() == owner && !kept.iter().any(|k| k == p.name()))
            })
            .map(|d| d.id)
            .collect();
        self.datasets.retain(|d| !gone.contains(&d.id));
        gone
    }

    pub fn close(&mut self, id: DatasetId) -> bool {
        let before = self.datasets.len();
        self.datasets.retain(|d| d.id != id);
        before != self.datasets.len()
    }

    pub fn dataset(&self, id: DatasetId) -> Option<&Dataset> {
        self.datasets.iter().find(|d| d.id == id)
    }

    pub fn dataset_mut(&mut self, id: DatasetId) -> Option<&mut Dataset> {
        self.datasets.iter_mut().find(|d| d.id == id)
    }

    pub fn datasets(&self) -> &[Dataset] {
        &self.datasets
    }

    pub fn usage(&self) -> Usage {
        self.cache.usage()
    }
}

pub fn fingerprint(path: &Path, section: Option<&str>) -> Result<Fingerprint, SourceError> {
    Ok(Fingerprint::of(&(stamp(path)?, section)))
}

fn stamp(path: &Path) -> Result<Fingerprint, SourceError> {
    source::for_path(path)?;
    let meta = std::fs::metadata(path).map_err(SourceError::io)?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let canonical = std::fs::canonicalize(path).map_err(SourceError::io)?;
    Ok(Fingerprint::of(&(canonical, meta.len(), modified)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Kind;

    fn fixture(name: &str, text: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sera-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn opens_a_dataset_once_and_serves_it_from_the_cache() {
        let path = fixture("sales.csv", "region,sales\nnorth,3\nsouth,5\n");
        let mut session = Session::default();
        let first = session.open(&path).unwrap();
        let again = session.open(&path).unwrap();
        assert_eq!(first, again);
        assert_eq!(session.datasets().len(), 1);
        let dataset = session.dataset(first).unwrap();
        assert_eq!(dataset.table.kind("sales"), Some(Kind::Numeric));
        assert_eq!(dataset.name(), "sales.csv");
        assert!(session.close(first));
        let reopened = session.open(&path).unwrap();
        assert_ne!(first, reopened);
        assert_eq!(session.usage().hits, 1);
    }

    #[test]
    fn reloads_a_file_that_changed_on_disk_and_keeps_its_id() {
        let path = fixture("live.csv", "n\n1\n2\n");
        let mut session = Session::default();
        let id = session.open(&path).unwrap();
        assert!(!session.reload(id).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "n\n1\n2\n3\n").unwrap();
        assert!(session.reload(id).unwrap());
        assert_eq!(session.dataset(id).unwrap().source.shape(), (3, 1));
        assert_eq!(session.open(&path).unwrap(), id);
        assert!(!session.reload(DatasetId(99)).unwrap());
    }

    #[test]
    fn reads_outside_the_session_and_keeps_previews_apart() {
        let path = fixture("big.csv", "n\n1\n2\n3\n4\n");
        let mut session = Session::default();
        let Err(preview) = session.lookup(&path, None, 2).unwrap() else {
            panic!("a new file needs a read");
        };
        let table = preview.read(&preview.watch()).unwrap();
        assert_eq!(table.shape(), (2, 1));
        let head = session.admit(preview, table);
        assert_eq!(session.lookup(&path, None, 2).unwrap().ok(), Some(head));
        let full = session.open(&path).unwrap();
        assert_ne!(head, full);
        assert_eq!(session.dataset(full).unwrap().source.shape(), (4, 1));
        assert!(session.close(full));
        assert!(session.lookup(&path, None, usize::MAX).unwrap().is_ok());
        let Err(again) = session.lookup(&path, None, 3).unwrap() else {
            panic!("another budget is another read");
        };
        let watch = again.watch();
        watch.cancel();
        assert_eq!(again.read(&watch).unwrap_err(), SourceError::Cancelled);
        assert_eq!(again.path(), path);
    }

    #[test]
    fn a_second_session_reads_a_large_file_from_the_disk_cache() {
        let rows: String = (0..150_000).map(|i| format!("{i},r{}\n", i % 9)).collect();
        let path = fixture("large.csv", &format!("n,region\n{rows}"));
        let dir = std::env::temp_dir().join(format!("sera-session-disk-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        let open = || {
            let mut session = Session::default();
            session.attach(Disk::new(&dir, 1 << 30));
            let id = session.open(&path).unwrap();
            let shape = session.dataset(id).unwrap().source.shape();
            (shape, session.disk().unwrap().usage().0)
        };
        assert_eq!(open(), ((150_000, 2), 1));
        assert_eq!(open(), ((150_000, 2), 1));
        let small = fixture("small.csv", "n\n1\n");
        let mut session = Session::default();
        session.attach(Disk::new(&dir, 1 << 30));
        session.open(&small).unwrap();
        assert_eq!(session.disk().unwrap().usage().0, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_producer_replaces_its_dataset_in_place_and_retires_it() {
        let first = fixture("frame-1.csv", "n\n1\n2\n");
        let second = fixture("frame-2.csv", "n\n1\n2\n3\n");
        let mut session = Session::default();
        let owner = Path::new("book.ipynb");
        let made = |name: &str| Producer(name.into(), owner.to_owned());
        let (id, fresh) = session.produce(&first, made("df")).unwrap();
        assert!(fresh);
        assert_eq!(session.dataset(id).unwrap().name(), "df");
        let (again, fresh) = session.produce(&second, made("df")).unwrap();
        assert_eq!((again, fresh), (id, false));
        assert_eq!(session.dataset(id).unwrap().source.shape(), (3, 1));
        let (other, _) = session.produce(&first, made("best")).unwrap();
        assert_eq!(session.retire(owner, &["best".to_owned()]), vec![id]);
        assert_eq!(session.datasets().len(), 1);
        assert_eq!(session.retire(owner, &[]), vec![other]);
    }

    #[test]
    fn reports_unsupported_and_missing_files() {
        let mut session = Session::default();
        assert!(matches!(
            session.open(Path::new("x.orc")),
            Err(SourceError::Unsupported(_))
        ));
        assert!(matches!(
            session.open(Path::new("nope.csv")),
            Err(SourceError::Io(_))
        ));
    }
}
