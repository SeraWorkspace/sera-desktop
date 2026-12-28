use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use sera_desktop_core::schedule::{self, Book, History, Run, Scheduler};

use crate::Settings;

pub const EVENT: &str = "schedules";
pub const NOTICE: &str = "schedules:notice";
pub const PAUSED: &str = "Scheduled runs are paused";

const FOLDER: &str = "schedules";
const PULSE: Duration = Duration::from_secs(20);

type Listener = Box<dyn Fn(&[Run]) + Send + Sync>;

#[derive(Default)]
pub struct Schedules {
    folder: Mutex<Option<PathBuf>>,
    listener: Mutex<Option<Listener>>,
    scheduler: Scheduler,
}

impl Schedules {
    pub fn attach(&self, settings: &Settings) {
        self.at(settings.directory().join(FOLDER));
    }

    pub fn at(&self, folder: PathBuf) {
        *self.lock_folder() = Some(folder);
    }

    fn lock_folder(&self) -> std::sync::MutexGuard<'_, Option<PathBuf>> {
        self.folder.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn folder(&self) -> PathBuf {
        self.lock_folder()
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("sera-desktop").join(FOLDER))
    }

    pub fn book(&self) -> Book {
        Book::at(&self.folder())
    }

    pub fn history(&self) -> History {
        History::at(&self.folder())
    }

    pub fn listen(&self, listener: Listener) {
        *self.listener.lock().unwrap_or_else(|p| p.into_inner()) = Some(listener);
    }

    pub fn announce(&self, runs: &[Run]) {
        if runs.is_empty() {
            return;
        }

        if let Some(listener) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            listener(runs);
        }
    }

    pub fn tick(&self) -> Result<Vec<Run>, String> {
        self.scheduler
            .tick(&self.book(), &self.history(), schedule::now(), &|run| {
                self.announce(std::slice::from_ref(run))
            })
    }
}

fn pulse(tick: &impl Fn() -> Result<Vec<Run>, String>) -> Option<String> {
    match catch_unwind(AssertUnwindSafe(tick)) {
        Ok(ticked) => ticked.err(),
        Err(_) => Some("a scheduled run stopped unexpectedly, see the crash reports".to_owned()),
    }
}

struct Watch<T, W> {
    tick: T,
    warn: W,
    told: Mutex<Option<String>>,
}

impl<T: Fn() -> Result<Vec<Run>, String>, W: Fn(&str)> Watch<T, W> {
    fn beat(&self) {
        let fault = pulse(&self.tick);
        let mut told = self.told.lock().unwrap_or_else(|p| p.into_inner());

        if let Some(cause) = fault.as_deref().filter(|_| fault != *told) {
            (self.warn)(cause);
        }

        *told = fault;
    }
}

pub fn start(
    tick: impl Fn() -> Result<Vec<Run>, String> + Send + Sync + 'static,
    warn: impl Fn(&str) + Send + Sync + 'static,
) -> std::io::Result<()> {
    let watch = Arc::new(Watch {
        tick,
        warn,
        told: Mutex::default(),
    });

    let beats = move || loop {
        let watch = watch.clone();

        let _ = thread::Builder::new()
            .name("scheduled-runs".into())
            .spawn(move || watch.beat());

        thread::sleep(PULSE);
    };

    thread::Builder::new()
        .name("schedules".into())
        .spawn(beats)
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_that_panics_is_reported() {
        let fault = pulse(&|| panic!("expected by the test"));

        assert!(fault.unwrap().contains("crash reports"));
        assert_eq!(pulse(&|| Err("no folder".into())).unwrap(), "no folder");
        assert!(pulse(&|| Ok(Vec::new())).is_none());
    }

    #[test]
    fn the_same_cause_is_told_once() {
        let told = Mutex::new(Vec::new());

        let watch = Watch {
            tick: || Err("no folder".to_owned()),
            warn: |cause: &str| told.lock().unwrap().push(cause.to_owned()),
            told: Mutex::default(),
        };

        watch.beat();
        watch.beat();

        assert_eq!(*told.lock().unwrap(), ["no folder"]);
    }
}
