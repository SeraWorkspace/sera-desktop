pub mod catalog;
pub mod develop;
pub mod origin;
pub mod python;

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Map, Value};

use sera_desktop_core::plugin::{self, calls, Plugin, Problem};

use crate::Settings;

pub const EVENT: &str = "plugins";
const FOLDER: &str = "plugins";
const KEY: &str = "plugins";
const SAFE: &str = "pluginsSafeMode";
const SAFE_ENV: &str = "SERA_DESKTOP_SAFE_MODE";
const STAGING: &str = ".staging";

#[derive(Clone, Debug)]
pub struct Failure {
    pub folder: PathBuf,
    pub problem: Problem,
}

#[derive(Default)]
pub struct Loaded {
    pub failures: Vec<Failure>,
    pub off: Vec<Plugin>,
}

type Listener = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct Plugins(
    Mutex<Loaded>,
    Mutex<Option<Listener>>,
    Mutex<Option<catalog::Shelf>>,
);

fn guard<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn other(error: impl ToString) -> io::Error {
    io::Error::other(error.to_string())
}

impl Plugins {
    pub fn folder(settings: &Settings) -> PathBuf {
        settings.directory().join(FOLDER)
    }

    pub fn loaded(&self) -> MutexGuard<'_, Loaded> {
        guard(&self.0)
    }

    pub fn listen(&self, listener: impl Fn() + Send + Sync + 'static) {
        *guard(&self.1) = Some(Box::new(listener));
    }

    fn changed(&self) {
        if let Some(listener) = guard(&self.1).as_ref() {
            listener();
        }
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

    pub fn remember(settings: &Settings, id: &str, key: &str, value: Value) -> io::Result<()> {
        let mut states = Self::states(settings);
        let state = states.entry(id.to_owned()).or_insert_with(|| json!({}));
        if let Some(fields) = state.as_object_mut() {
            fields.insert(key.to_owned(), value);
        }
        settings.set(KEY, Value::Object(states))
    }

    fn forget(settings: &Settings, id: &str) -> io::Result<()> {
        let mut states = Self::states(settings);
        states.remove(id);
        settings.set(KEY, Value::Object(states))
    }

    pub fn enabled(settings: &Settings, id: &str) -> bool {
        Self::state(settings, id)["enabled"]
            .as_bool()
            .unwrap_or(true)
    }

    pub fn safe(settings: &Settings) -> bool {
        std::env::var_os(SAFE_ENV).is_some_and(|value| value != "0")
            || settings
                .get(SAFE)
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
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
        python::attach(crate::python::chosen(settings, None));
        let mut failures = Vec::new();
        let found: Vec<Plugin> = plugin::folders(root)
            .into_iter()
            .filter_map(|folder| match Plugin::load(&folder) {
                Ok(plugin) => Some(Self::prepared(settings, plugin)),
                Err(problem) => {
                    failures.push(Failure { folder, problem });
                    None
                }
            })
            .collect();
        let safe = Self::safe(settings);
        let (on, off): (Vec<_>, Vec<_>) = found
            .into_iter()
            .partition(|plugin| !safe && Self::enabled(settings, &plugin.manifest.id));
        let (ready, unmet) = plugin::settle(on);
        plugin::clear();
        ready.into_iter().for_each(|plugin| {
            plugin::install(plugin);
        });
        failures.extend(unmet.into_iter().map(|(plugin, problem)| Failure {
            folder: plugin.folder,
            problem,
        }));
        *self.loaded() = Loaded { failures, off };
        self.changed();
    }

    pub fn failures(&self) -> Vec<Failure> {
        self.loaded().failures.clone()
    }

    pub fn located(&self, id: &str) -> Option<PathBuf> {
        plugin::find(id)
            .map(|plugin| plugin.folder.clone())
            .or_else(|| {
                self.loaded()
                    .off
                    .iter()
                    .find(|plugin| plugin.manifest.id == id)
                    .map(|plugin| plugin.folder.clone())
            })
    }

    pub fn install(&self, settings: &Settings, from: &str) -> io::Result<String> {
        let from = from.trim();
        let origin = origin::of(from).ok_or_else(|| {
            other(format!(
                "{from} is not a plugin folder, a .seraplugin archive or a git repository"
            ))
        })?;
        self.stage(
            settings,
            |into| origin.fetch(from, into),
            json!({ "kind": origin.id(), "from": from }),
        )
    }

    pub fn stage(
        &self,
        settings: &Settings,
        fetch: impl FnOnce(&Path) -> Result<PathBuf, String>,
        origin: Value,
    ) -> io::Result<String> {
        let root = Self::folder(settings);
        let staging = root.join(STAGING);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let into = staging.join(format!("{}-{stamp}", std::process::id()));
        fs::create_dir_all(&into)?;
        let placed = fetch(&into).map_err(other).and_then(|found| {
            let plugin = Plugin::load(&found).map_err(other)?;
            let id = plugin.manifest.id.clone();
            let target = self.located(&id).unwrap_or_else(|| root.join(&id));
            if target.exists() {
                fs::remove_dir_all(&target)?;
            }
            fs::rename(&found, &target)?;
            Ok(id)
        });
        let _ = fs::remove_dir_all(&staging);
        let id = placed?;
        Self::remember(settings, &id, "origin", origin)?;
        calls::forget(&id);
        self.load(settings);
        Ok(id)
    }

    pub fn update(&self, settings: &Settings, id: &str) -> io::Result<String> {
        let origin = Self::state(settings, id)["origin"].clone();
        if origin["kind"] == catalog::KIND {
            return self.get(settings, id);
        }
        let from = origin["from"].as_str().ok_or_else(|| {
            other(format!(
                "{id} was added by hand, there is nothing to update it from"
            ))
        })?;
        self.install(settings, from)
    }

    pub fn uninstall(&self, settings: &Settings, id: &str) -> io::Result<()> {
        let folder = self
            .located(id)
            .ok_or_else(|| other(format!("no plugin named {id}")))?;
        fs::remove_dir_all(folder)?;
        Self::forget(settings, id)?;
        calls::forget(id);
        self.load(settings);
        Ok(())
    }

    pub fn enable(&self, settings: &Settings, id: &str, enabled: bool) -> io::Result<()> {
        self.located(id)
            .ok_or_else(|| other(format!("no plugin named {id}")))?;
        Self::remember(settings, id, "enabled", json!(enabled))?;
        self.load(settings);
        Ok(())
    }

    pub fn protect(&self, settings: &Settings, on: bool) -> io::Result<()> {
        settings.set(SAFE, json!(on))?;
        self.load(settings);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ipc::dispatch, Studio};

    static SERIAL: Mutex<()> = Mutex::new(());

    pub(super) fn serial() -> MutexGuard<'static, ()> {
        guard(&SERIAL)
    }

    #[test]
    fn grants_and_values_live_in_the_settings_and_change_without_a_restart() {
        let _serial = serial();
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

    fn studio(name: &str) -> (Studio, PathBuf) {
        let root = std::env::temp_dir().join(format!("sera-manager-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let studio = Studio::default();
        studio
            .settings
            .attach(&root.join("config").join("settings.json"));
        (studio, root)
    }

    fn source(root: &Path, version: &str) -> PathBuf {
        let folder = root.join(format!("source-{version}"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join(plugin::MANIFEST),
            format!(
                r#"{{ "id": "managed", "name": "Managed", "version": "{version}", "api": "^2", "capabilities": ["files"], "transforms": [{{ "function": "twice" }}] }}"#
            ),
        )
        .unwrap();
        fs::write(
            folder.join(plugin::CODE),
            "fn twice(name) { this.map(name, |v| v * 2.0); }",
        )
        .unwrap();
        folder
    }

    #[test]
    fn installs_turns_off_updates_and_uninstalls_without_a_restart() {
        let _serial = serial();
        let (studio, root) = studio("lifecycle");
        let call = |endpoint: &str, args: Value| dispatch(&studio, endpoint, &args);
        let folder = source(&root, "1.0.0");
        let installed = call("plugins.install", json!({ "from": folder })).unwrap();
        assert_eq!(installed["plugin"]["loaded"], json!(true));
        assert_eq!(installed["plugin"]["origin"]["kind"], json!("folder"));
        let placed = Plugins::folder(&studio.settings).join("managed");
        assert!(placed.join(plugin::CODE).is_file());
        assert!(!Plugins::folder(&studio.settings).join(STAGING).exists());
        let off = call(
            "plugins.enable",
            json!({ "id": "managed", "enabled": false }),
        )
        .unwrap();
        assert_eq!(off["plugin"]["loaded"], json!(false));
        assert!(plugin::find("managed").is_none());
        call(
            "plugins.grant",
            json!({ "id": "managed", "capability": "files", "granted": true }),
        )
        .unwrap();
        call(
            "plugins.enable",
            json!({ "id": "managed", "enabled": true }),
        )
        .unwrap();
        assert!(plugin::find("managed").unwrap().allows("files"));
        let archive = root.join("managed-2.0.0.seraplugin");
        fs::write(
            &archive,
            plugin::archive::pack(&source(&root, "2.0.0")).unwrap(),
        )
        .unwrap();
        let updated = call("plugins.install", json!({ "from": archive })).unwrap();
        assert_eq!(updated["plugin"]["version"], json!("2.0.0"));
        assert_eq!(updated["plugin"]["origin"]["kind"], json!("archive"));
        assert!(plugin::find("managed").unwrap().allows("files"));
        assert_eq!(plugin::folders(&Plugins::folder(&studio.settings)).len(), 1);
        call("plugins.update", json!({ "id": "managed" })).unwrap();
        call("plugins.safe", json!({ "on": true })).unwrap();
        assert!(plugin::find("managed").is_none());
        let listed = call("plugins.list", json!({})).unwrap();
        assert_eq!(
            (
                listed["safe"].clone(),
                listed["plugins"][0]["loaded"].clone()
            ),
            (json!(true), json!(false))
        );
        call("plugins.safe", json!({ "on": false })).unwrap();
        assert!(plugin::find("managed").is_some());
        let gone = call("plugins.uninstall", json!({ "id": "managed" })).unwrap();
        assert_eq!(gone["name"], json!("Managed"));
        assert!(!placed.exists() && plugin::find("managed").is_none());
        assert_eq!(Plugins::state(&studio.settings, "managed"), json!({}));
    }

    #[test]
    fn a_broken_plugin_is_refused_before_it_replaces_anything() {
        let _serial = serial();
        let (studio, root) = studio("refused");
        let call = |endpoint: &str, args: Value| dispatch(&studio, endpoint, &args);
        let broken = root.join("broken");
        fs::create_dir_all(&broken).unwrap();
        fs::write(
            broken.join(plugin::MANIFEST),
            r#"{ "name": "Broken", "api": "^9" }"#,
        )
        .unwrap();
        fs::write(broken.join(plugin::CODE), "").unwrap();
        let refused = call("plugins.install", json!({ "from": broken })).unwrap_err();
        assert!(refused.to_string().contains("plugin API"));
        assert!(plugin::folders(&Plugins::folder(&studio.settings)).is_empty());
        assert!(!Plugins::folder(&studio.settings).join(STAGING).exists());
        let nowhere = call("plugins.install", json!({ "from": root.join("missing") })).unwrap_err();
        assert!(nowhere.to_string().contains("is not a plugin folder"));
        let manual = call("plugins.update", json!({ "id": "ghost" })).unwrap_err();
        assert!(manual.to_string().contains("by hand"));
    }
}
