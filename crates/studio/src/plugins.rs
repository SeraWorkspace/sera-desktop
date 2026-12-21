use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use sera_desktop_core::plugin::{self, Plugin};

use crate::Settings;

const FOLDER: &str = "plugins";

#[derive(Clone, Debug)]
pub struct Failure {
    pub folder: PathBuf,
    pub error: String,
}

#[derive(Default)]
pub struct Plugins(OnceLock<Vec<Failure>>);

impl Plugins {
    pub fn folder(settings: &Settings) -> PathBuf {
        settings.directory().join(FOLDER)
    }

    pub fn load(&self, root: &Path) {
        let failures = plugin::folders(root)
            .into_iter()
            .filter_map(|folder| match Plugin::load(&folder) {
                Ok(loaded) => {
                    plugin::install(loaded);
                    None
                }
                Err(error) => Some(Failure { folder, error }),
            })
            .collect();
        let _ = self.0.set(failures);
    }

    pub fn failures(&self) -> &[Failure] {
        self.0.get().map_or(&[], Vec::as_slice)
    }
}
