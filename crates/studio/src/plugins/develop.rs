use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    fs,
    hash::{Hash, Hasher},
    io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use super::{Plugins, KEY};
use crate::{Settings, Studio};

pub const EVENT: &str = "plugins.reloaded";
pub const EVERY: Duration = Duration::from_millis(700);
const DEVELOPER: &str = "pluginsDeveloper";
const FOLDER: &str = "folder";

fn walk(root: &Path, at: &Path, hasher: &mut DefaultHasher) {
    let mut entries: Vec<_> = fs::read_dir(at)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| !name.starts_with('.'))
        })
        .collect();
    entries.sort();
    entries.iter().for_each(|path| match path.is_dir() {
        true => walk(root, path, hasher),
        false => {
            path.strip_prefix(root).unwrap_or(path).hash(hasher);
            if let Ok(meta) = fs::metadata(path) {
                meta.len().hash(hasher);
                meta.modified().ok().hash(hasher);
            }
        }
    });
}

pub fn fingerprint(root: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    walk(root, root, &mut hasher);
    hasher.finish()
}

#[derive(Default)]
pub struct Seen(HashMap<PathBuf, u64>);

impl Seen {
    fn changed(&mut self, folder: &Path) -> bool {
        let now = fingerprint(folder);
        self.0
            .insert(folder.to_owned(), now)
            .is_some_and(|was| was != now)
    }

    fn settle(&mut self, folders: &[PathBuf]) {
        self.0 = folders
            .iter()
            .map(|folder| (folder.clone(), fingerprint(folder)))
            .collect();
    }
}

impl Plugins {
    pub fn developer(settings: &Settings) -> bool {
        settings
            .get(DEVELOPER)
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    pub fn develop(&self, settings: &Settings, on: bool) -> io::Result<()> {
        settings.set(DEVELOPER, json!(on))
    }

    pub fn linked(settings: &Settings) -> Vec<(String, PathBuf)> {
        settings
            .get(KEY)
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, state)| state["origin"]["kind"] == FOLDER)
            .filter_map(|(id, state)| {
                let from = PathBuf::from(state["origin"]["from"].as_str()?);
                from.is_dir().then_some((id, from))
            })
            .collect()
    }

    pub fn poll(&self, settings: &Settings, seen: &mut Seen) -> Vec<Value> {
        if !Self::developer(settings) {
            seen.0.clear();
            return Vec::new();
        }
        let root = Self::folder(settings);
        let linked = Self::linked(settings);
        let fresh = seen.0.is_empty();
        let mut reloaded: Vec<Value> = linked
            .iter()
            .filter(|(_, from)| seen.changed(from))
            .map(|(id, from)| {
                let done = self.install(settings, &from.to_string_lossy());
                json!({ "id": id, "error": done.err().map(|e| e.to_string()) })
            })
            .collect();
        if reloaded.is_empty() && seen.changed(&root) && !fresh {
            self.load(settings);
            reloaded.push(json!({ "id": null, "error": null }));
        }
        let folders: Vec<PathBuf> = std::iter::once(root)
            .chain(linked.into_iter().map(|(_, from)| from))
            .collect();
        seen.settle(&folders);
        reloaded
    }
}

pub fn watch(handle: AppHandle) {
    let _ = thread::Builder::new()
        .name("sera-plugins".into())
        .spawn(move || {
            let mut seen = Seen::default();
            loop {
                thread::sleep(EVERY);
                let studio = handle.state::<Studio>();
                let reloaded = studio.plugins.poll(&studio.settings, &mut seen);
                if !reloaded.is_empty() {
                    let _ = handle.emit(EVENT, reloaded);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::origin;
    use sera_desktop_core::plugin;

    #[test]
    fn reinstalls_a_linked_folder_when_its_files_change() {
        let _serial = super::super::tests::serial();
        let root = std::env::temp_dir().join(format!("sera-develop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let source = root.join("work").join("live-kit");
        fs::create_dir_all(&source).unwrap();
        let manifest = |version: &str| {
            format!(
                r#"{{ "id": "live-kit", "name": "Live kit", "version": "{version}", "api": "^2", "transforms": [{{ "function": "twice" }}] }}"#
            )
        };
        fs::write(source.join(plugin::MANIFEST), manifest("1.0.0")).unwrap();
        fs::write(
            source.join(plugin::CODE),
            "fn twice(name) { this.map(name, |v| v * 2.0); }",
        )
        .unwrap();
        let studio = Studio::default();
        studio
            .settings
            .attach(&root.join("config").join("settings.json"));
        studio
            .plugins
            .install(&studio.settings, &source.to_string_lossy())
            .unwrap();
        assert_eq!(origin::of(&source.to_string_lossy()).unwrap().id(), FOLDER);
        let mut seen = Seen::default();
        assert!(studio.plugins.poll(&studio.settings, &mut seen).is_empty());
        studio.plugins.develop(&studio.settings, true).unwrap();
        assert!(studio.plugins.poll(&studio.settings, &mut seen).is_empty());
        fs::write(source.join(plugin::MANIFEST), manifest("1.0.1")).unwrap();
        let reloaded = studio.plugins.poll(&studio.settings, &mut seen);
        assert_eq!(reloaded, [json!({ "id": "live-kit", "error": null })]);
        assert_eq!(plugin::find("live-kit").unwrap().manifest.version, "1.0.1");
        assert!(studio.plugins.poll(&studio.settings, &mut seen).is_empty());
        fs::write(source.join(plugin::CODE), "fn twice(name) {").unwrap();
        let broken = studio.plugins.poll(&studio.settings, &mut seen);
        assert!(broken[0]["error"].as_str().unwrap().contains("main.rhai"));
        studio.plugins.develop(&studio.settings, false).unwrap();
        fs::write(source.join(plugin::CODE), "fn twice(name) { this }").unwrap();
        assert!(studio.plugins.poll(&studio.settings, &mut seen).is_empty());
        studio
            .plugins
            .uninstall(&studio.settings, "live-kit")
            .unwrap();
    }
}
