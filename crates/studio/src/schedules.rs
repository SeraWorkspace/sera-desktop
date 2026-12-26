use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use sera_desktop_core::schedule::{self, Book, History, Run};

use crate::Settings;

pub const EVENT: &str = "schedules";
pub const NOTICE: &str = "schedules:notice";
pub const PAUSED: &str = "Scheduled runs are paused";

const FOLDER: &str = "schedules";
const PULSE: Duration = Duration::from_secs(20);

type Listener = Box<dyn Fn(&[Run]) + Send + Sync>;

struct Turn<'a>(&'a AtomicBool);

impl<'a> Turn<'a> {
    fn take(running: &'a AtomicBool) -> Option<Self> {
        (!running.swap(true, Ordering::AcqRel)).then_some(Self(running))
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Default)]
pub struct Schedules {
    folder: Mutex<Option<PathBuf>>,
    listener: Mutex<Option<Listener>>,
    running: AtomicBool,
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
        let Some(_turn) = Turn::take(&self.running) else {
            return Ok(Vec::new());
        };

        let runs = schedule::tick(&self.book(), &self.history(), schedule::now())?;

        self.announce(&runs);
        Ok(runs)
    }
}

fn pulse(tick: &impl Fn() -> Result<Vec<Run>, String>) -> Option<String> {
    match catch_unwind(AssertUnwindSafe(tick)) {
        Ok(ticked) => ticked.err(),
        Err(_) => Some("a scheduled run stopped unexpectedly, see the crash reports".to_owned()),
    }
}

pub fn start(
    tick: impl Fn() -> Result<Vec<Run>, String> + Send + 'static,
    warn: impl Fn(&str) + Send + 'static,
) -> std::io::Result<()> {
    let watch = move || {
        let mut told = None;

        loop {
            let fault = pulse(&tick);

            if let Some(cause) = fault.as_deref().filter(|_| fault != told) {
                warn(cause);
            }

            told = fault;
            thread::sleep(PULSE);
        }
    };

    thread::Builder::new()
        .name("schedules".into())
        .spawn(watch)
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_that_panics_gives_its_turn_back() {
        let running = AtomicBool::new(false);

        let fault = pulse(&|| {
            let _turn = Turn::take(&running);

            panic!("expected by the test")
        });

        assert!(fault.unwrap().contains("crash reports"));
        assert!(Turn::take(&running).is_some());
        assert_eq!(pulse(&|| Err("no folder".into())).unwrap(), "no folder");
        assert!(pulse(&|| Ok(Vec::new())).is_none());
    }
}
