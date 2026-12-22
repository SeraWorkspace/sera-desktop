use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use serde_json::{json, Map, Value};

use sera_desktop_core::plugin::{self, Plugin, Problem};

use crate::Settings;

const FOLDER: &str = "plugins";
const KEY: &str = "plugins";

#[derive(Clone, Debug)]
pub struct Failure {
    pub folder: PathBuf,
    pub problem: Problem,
}

#[derive(Default)]
pub struct Plugins(Mutex<Vec<Failure>>);

impl Plugins {
    pub fn folder(settings: &Settings) -> PathBuf {
        settings.directory().join(FOLDER)
    }

    fn failed(&self) -> MutexGuard<'_, Vec<Failure>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn states(settings: &Settings) -> Map<String, Value> {
        settings
            .get(KEY)
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default()
    }

    pub fn state(settings: &Settings, id: &str) -> Value {
        Self::states(settings)
            .get(id)
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    pub fn remember(settings: &Settings, id: &str, key: &str, value: Value) -> std::io::Result<()> {
        let mut states = Self::states(settings);
        let state = states.entry(id.to_owned()).or_insert_with(|| json!({}));
        if let Some(fields) = state.as_object_mut() {
            fields.insert(key.to_owned(), value);
        }
        settings.set(KEY, Value::Object(states))
    }

    fn prepared(settings: &Settings, plugin: Plugin) -> Plugin {
        let state = Self::state(settings, &plugin.manifest.id);
        let granted: Vec<String> =
            serde_json::from_value(state["granted"].clone()).unwrap_or_default();
        let values = state["values"].as_object().cloned().unwrap_or_default();
        plugin.grant(&granted).configure(&values)
    }

    pub fn load(&self, settings: &Settings) {
        self.load_from(settings, &Self::folder(settings));
    }

    pub fn load_from(&self, settings: &Settings, root: &Path) {
        let mut failures = Vec::new();
        let loaded = plugin::folders(root)
            .into_iter()
            .filter_map(|folder| match Plugin::load(&folder) {
                Ok(plugin) => Some(Self::prepared(settings, plugin)),
                Err(problem) => {
                    failures.push(Failure { folder, problem });
                    None
                }
            })
            .collect();
        let (ready, unmet) = plugin::settle(loaded);
        plugin::clear();
        ready.into_iter().for_each(|plugin| {
            plugin::install(plugin);
        });
        failures.extend(unmet.into_iter().map(|(plugin, problem)| Failure {
            folder: plugin.folder,
            problem,
        }));
        *self.failed() = failures;
    }

    pub fn failures(&self) -> Vec<Failure> {
        self.failed().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ipc::dispatch, Studio};

    #[test]
    fn grants_and_values_live_in_the_settings_and_change_without_a_restart() {
        let root = std::env::temp_dir().join(format!("sera-studio-plugins-{}", std::process::id()));
        let folder = root.join(FOLDER).join("tuned");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(plugin::MANIFEST),
            r#"{ "id": "studio-tuned", "name": "Tuned", "version": "1.0.0", "api": "^2", "capabilities": ["files", "network"], "settings": [{ "key": "factor", "type": "number", "default": 2, "max": 10 }] }"#,
        )
        .unwrap();
        std::fs::write(folder.join(plugin::CODE), "").unwrap();
        let broken = root.join(FOLDER).join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(plugin::MANIFEST), "{").unwrap();
        let studio = Studio::default();
        studio.settings.attach(&root.join("settings.json"));
        Plugins::remember(
            &studio.settings,
            "studio-tuned",
            "granted",
            json!(["files"]),
        )
        .unwrap();
        Plugins::remember(
            &studio.settings,
            "studio-tuned",
            "values",
            json!({ "factor": 5 }),
        )
        .unwrap();
        studio.plugins.load(&studio.settings);
        let tuned = plugin::find("studio-tuned").unwrap();
        assert!(tuned.allows("files"));
        assert_eq!(tuned.values["factor"], json!(5.0));
        assert_eq!(studio.plugins.failures()[0].problem.file, plugin::MANIFEST);
        let call = |endpoint: &str, args: Value| dispatch(&studio, endpoint, &args);
        let granted = call(
            "plugins.grant",
            json!({ "id": "studio-tuned", "capability": "network", "granted": true }),
        )
        .unwrap();
        let shown: Vec<_> = granted["plugin"]["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["granted"].as_bool().unwrap())
            .collect();
        assert_eq!(shown, [true, true]);
        call(
            "plugins.grant",
            json!({ "id": "studio-tuned", "capability": "files", "granted": false }),
        )
        .unwrap();
        let tuned = plugin::find("studio-tuned").unwrap();
        assert!(!tuned.allows("files") && tuned.allows("network"));
        assert!(call(
            "plugins.grant",
            json!({ "id": "studio-tuned", "capability": "python", "granted": true }),
        )
        .is_err());
        call(
            "plugins.configure",
            json!({ "id": "studio-tuned", "values": { "factor": 7 } }),
        )
        .unwrap();
        assert_eq!(
            plugin::find("studio-tuned").unwrap().values["factor"],
            json!(7.0)
        );
        let refused = call(
            "plugins.configure",
            json!({ "id": "studio-tuned", "values": { "factor": 70 } }),
        )
        .unwrap_err();
        assert!(refused.to_string().contains("maximum"));
        assert_eq!(
            Plugins::state(&studio.settings, "studio-tuned")["granted"],
            json!(["network"])
        );
    }
}
