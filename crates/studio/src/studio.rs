use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use sera_desktop_core::{script::Memo, Dataset, DatasetId, Session};

use crate::{
    crashes::Crashes,
    download::Downloads,
    journal::{Actor, Journal},
    library::Library,
    live::Live,
    loads::Loads,
    menu::Menus,
    notebook::Kernels,
    pipelines::Pipelines,
    plugins::Plugins,
    python::Flows,
    recovery::Recovery,
    schedules::Schedules,
    settings::Settings,
    shapes::Shapes,
    streams::Streams,
    update::Updates,
    windows::{Exit, Launch},
    Fault,
};

#[derive(Default)]
pub struct Studio {
    session: Mutex<Session>,
    pub settings: Settings,
    pub shapes: Shapes,
    pub recovery: Recovery,
    pub menus: Menus,
    pub journal: Journal,
    pub downloads: Downloads,
    pub live: Live,
    pub pipelines: Pipelines,
    pub launch: OnceLock<Launch>,
    pub exit: Exit,
    pub plugins: Plugins,
    pub crashes: Crashes,
    pub kernels: Kernels,
    pub loads: Loads,
    pub flows: Flows,
    pub memo: Memo,
    pub updates: Arc<Updates>,
    pub streams: Streams,
    pub library: Library,
    pub schedules: Schedules,
}

impl Studio {
    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn actor(&self) -> Actor {
        Actor::current()
            .or_else(|| self.live.actor())
            .unwrap_or_else(Actor::local)
    }
}

pub fn dataset(session: &Session, id: usize) -> Result<&Dataset, Fault> {
    session
        .dataset(DatasetId(id))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))
}
