use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};

use crate::Settings;

const FOLDER: &str = "recovery";
const SNAPSHOT: &str = "session.sera";
const STATE: &str = "state.json";
const MARKER: &str = "running";
const WINDOW: &str = "window";

#[derive(Default)]
pub struct Recovery {
    pending: AtomicBool,
    window: OnceLock<String>,
}

impl Recovery {
    pub fn detach(&self) {
        let _ = self.window.set(format!("{WINDOW}-{}", std::process::id()));
    }

    pub fn folder(&self, settings: &Settings) -> PathBuf {
        let root = settings.directory().join(FOLDER);
        self.window
            .get()
            .map_or_else(|| root.clone(), |window| root.join(window))
    }

    pub fn snapshot(&self, settings: &Settings) -> PathBuf {
        self.folder(settings).join(SNAPSHOT)
    }

    pub fn state(&self, settings: &Settings) -> PathBuf {
        self.folder(settings).join(STATE)
    }

    pub fn start(&self, settings: &Settings) -> std::io::Result<()> {
        let folder = self.folder(settings);
        let crashed = folder.join(MARKER).exists() && folder.join(SNAPSHOT).exists();
        self.pending.store(crashed, Ordering::SeqCst);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join(MARKER), std::process::id().to_string())
    }

    pub fn finish(&self, settings: &Settings) {
        self.discard(settings);
        let _ = std::fs::remove_file(self.folder(settings).join(MARKER));
        if self.window.get().is_some() {
            let _ = std::fs::remove_dir(self.folder(settings));
        }
    }

    pub fn discard(&self, settings: &Settings) {
        let _ = std::fs::remove_file(self.snapshot(settings));
        let _ = std::fs::remove_file(self.state(settings));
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
        std::fs::write(recovery.snapshot(&settings), "{}").unwrap();
        recovery.finish(&settings);
        recovery.start(&settings).unwrap();
        assert!(!recovery.pending());
        std::fs::write(recovery.snapshot(&settings), "{}").unwrap();
        let next = Recovery::default();
        next.start(&settings).unwrap();
        assert!(next.pending());
        next.discard(&settings);
        assert!(!next.pending() && !recovery.snapshot(&settings).exists());
    }

    #[test]
    fn a_detached_window_keeps_its_own_folder() {
        let settings = Settings::default();
        settings.attach(
            &std::env::temp_dir()
                .join(format!("sera-recovery-window-{}", std::process::id()))
                .join("settings.json"),
        );
        let main = Recovery::default();
        main.start(&settings).unwrap();
        std::fs::write(main.snapshot(&settings), "{}").unwrap();
        let window = Recovery::default();
        window.detach();
        window.start(&settings).unwrap();
        assert!(!window.pending());
        assert_ne!(window.folder(&settings), main.folder(&settings));
        window.finish(&settings);
        assert!(!window.folder(&settings).exists() && main.snapshot(&settings).exists());
        main.finish(&settings);
    }
}
