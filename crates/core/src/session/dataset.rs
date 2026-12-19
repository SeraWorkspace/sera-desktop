use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{cache::Fingerprint, store::Table};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DatasetId(pub usize);

pub struct Dataset {
    pub id: DatasetId,
    pub path: PathBuf,
    pub fingerprint: Fingerprint,
    pub table: Arc<Table>,
}

impl Dataset {
    pub fn new(id: DatasetId, path: &Path, fingerprint: Fingerprint, table: Arc<Table>) -> Self {
        Self {
            id,
            path: path.to_owned(),
            fingerprint,
            table,
        }
    }

    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    }
}
