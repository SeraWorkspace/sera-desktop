mod dataset;

use std::path::Path;

use crate::{
    cache::{Cache, Fingerprint, Usage},
    source::{self, SourceError},
};

pub use dataset::{Dataset, DatasetId};

pub const DEFAULT_BUDGET: usize = 512 << 20;

pub struct Session {
    cache: Cache<crate::store::Table>,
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
            datasets: Vec::new(),
            next: 0,
        }
    }

    pub fn open(&mut self, path: &Path) -> Result<DatasetId, SourceError> {
        self.open_section(path, None)
    }

    pub fn open_section(
        &mut self,
        path: &Path,
        section: Option<&str>,
    ) -> Result<DatasetId, SourceError> {
        let fingerprint = Fingerprint::of(&(stamp(path)?, section));
        if let Some(open) = self.datasets.iter().find(|d| d.fingerprint == fingerprint) {
            return Ok(open.id);
        }
        let table = self
            .cache
            .get_or_insert_with(fingerprint, || source::open_section(path, section))?;
        let id = DatasetId(self.next);
        self.next += 1;
        self.datasets
            .push(Dataset::new(id, path, fingerprint, table).in_section(section));
        Ok(id)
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
    fn reports_unsupported_and_missing_files() {
        let mut session = Session::default();
        assert!(matches!(
            session.open(Path::new("x.parquet")),
            Err(SourceError::Unsupported(_))
        ));
        assert!(matches!(
            session.open(Path::new("nope.csv")),
            Err(SourceError::Io(_))
        ));
    }
}
