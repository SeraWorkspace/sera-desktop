use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use crate::Settings;

const FOLDER: &str = "recovery";
const SNAPSHOT: &str = "session.sera";
const STATE: &str = "state.json";
const MARKER: &str = "running";

#[derive(Default)]
pub struct Recovery {
    pending: AtomicBool,
}

impl Recovery {
    pub fn folder(settings: &Settings) -> PathBuf {
        settings.directory().join(FOLDER)
    }

    pub fn snapshot(settings: &Settings) -> PathBuf {
        Self::folder(settings).join(SNAPSHOT)
    }

    pub fn state(settings: &Settings) -> PathBuf {
        Self::folder(settings).join(STATE)
    }

    pub fn start(&self, settings: &Settings) -> std::io::Result<()> {
        let folder = Self::folder(settings);
        let crashed = folder.join(MARKER).exists() && folder.join(SNAPSHOT).exists();
        self.pending.store(crashed, Ordering::SeqCst);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join(MARKER), std::process::id().to_string())
    }

    pub fn finish(&self, settings: &Settings) {
        self.discard(settings);
        let _ = std::fs::remove_file(Self::folder(settings).join(MARKER));
    }

    pub fn discard(&self, settings: &Settings) {
        let _ = std::fs::remove_file(Self::snapshot(settings));
        let _ = std::fs::remove_file(Self::state(settings));
        self.settle();
    }

    pub fn pending(&self) -> bool {
        self.pending.load(Ordering::SeqCst)
    }

    pub fn settle(&self) {
        self.pending.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unclean_exit_with_a_snapshot_is_pending() {
        let settings = Settings::default();
        settings.attach(
            &std::env::temp_dir()
                .join(format!("sera-recovery-{}", std::process::id()))
                .join("settings.json"),
        );
        let recovery = Recovery::default();
        recovery.start(&settings).unwrap();
        assert!(!recovery.pending());
        std::fs::write(Recovery::snapshot(&settings), "{}").unwrap();
        recovery.finish(&settings);
        recovery.start(&settings).unwrap();
        assert!(!recovery.pending());
        std::fs::write(Recovery::snapshot(&settings), "{}").unwrap();
        let next = Recovery::default();
        next.start(&settings).unwrap();
        assert!(next.pending());
        next.discard(&settings);
        assert!(!next.pending() && !Recovery::snapshot(&settings).exists());
    }
}
