use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub folder: Option<PathBuf>,
    pub manual: bool,
}

impl Options {
    pub fn folder_for(&self, data: &Path) -> PathBuf {
        self.folder.clone().unwrap_or_else(|| {
            data.parent()
                .map_or_else(|| PathBuf::from("."), Path::to_owned)
        })
    }
}

#[derive(Default)]
pub struct Pipelines(Mutex<HashMap<usize, Options>>);

impl Pipelines {
    fn options(&self) -> MutexGuard<'_, HashMap<usize, Options>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, id: usize) -> Options {
        self.options().get(&id).cloned().unwrap_or_default()
    }

    pub fn set(&self, id: usize, options: Options) {
        match options == Options::default() {
            true => self.options().remove(&id),
            false => self.options().insert(id, options),
        };
    }
}
