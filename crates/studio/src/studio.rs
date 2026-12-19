use std::sync::{Mutex, MutexGuard};

use sera_desktop_core::{Dataset, DatasetId, Session};

use crate::Fault;

#[derive(Default)]
pub struct Studio(Mutex<Session>);

impl Studio {
    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub fn dataset(session: &Session, id: usize) -> Result<&Dataset, Fault> {
    session
        .dataset(DatasetId(id))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))
}
