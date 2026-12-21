use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde_json::{Map, Value};

#[derive(Default)]
struct Saved {
    file: Option<PathBuf>,
    values: Map<String, Value>,
}

#[derive(Default)]
pub struct Settings(Mutex<Saved>);

impl Settings {
    fn saved(&self) -> std::sync::MutexGuard<'_, Saved> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn read(file: &Path) -> Option<Map<String, Value>> {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
    }

    pub fn attach(&self, file: &Path) {
        let values = Self::read(file).unwrap_or_default();
        *self.saved() = Saved {
            file: Some(file.to_owned()),
            values,
        };
    }

    pub fn directory(&self) -> PathBuf {
        self.saved()
            .file
            .as_deref()
            .and_then(Path::parent)
            .map_or_else(|| std::env::temp_dir().join("sera-desktop"), Path::to_owned)
    }

    pub fn all(&self) -> Value {
        Value::Object(self.saved().values.clone())
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.saved().values.get(key).cloned()
    }

    pub fn set(&self, key: &str, value: Value) -> std::io::Result<()> {
        let mut saved = self.saved();
        if let Some(values) = saved.file.as_deref().and_then(Self::read) {
            saved.values = values;
        }
        match value {
            Value::Null => saved.values.remove(key),
            value => saved.values.insert(key.to_owned(), value),
        };
        let Some(file) = saved.file.clone() else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(&saved.values)?;
        file.parent().map(std::fs::create_dir_all).transpose()?;
        let staging = file.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&staging, text)?;
        std::fs::rename(staging, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn survives_a_restart_and_forgets_null_keys() {
        let file = std::env::temp_dir()
            .join(format!("sera-settings-{}", std::process::id()))
            .join("settings.json");
        let first = Settings::default();
        first.attach(&file);
        first
            .set("layout", json!({ "left": ["datasets"] }))
            .unwrap();
        first.set("theme", json!("dark")).unwrap();
        first.set("theme", Value::Null).unwrap();
        let second = Settings::default();
        second.attach(&file);
        assert_eq!(second.all(), json!({ "layout": { "left": ["datasets"] } }));
    }

    #[test]
    fn two_windows_keep_each_others_keys() {
        let file = std::env::temp_dir()
            .join(format!("sera-settings-windows-{}", std::process::id()))
            .join("settings.json");
        let (left, right) = (Settings::default(), Settings::default());
        left.attach(&file);
        right.attach(&file);
        left.set("theme", json!("dark")).unwrap();
        right.set("layout", json!("wide")).unwrap();
        assert_eq!(right.all(), json!({ "theme": "dark", "layout": "wide" }));
    }

    #[test]
    fn a_corrupt_file_starts_from_defaults() {
        let file =
            std::env::temp_dir().join(format!("sera-settings-bad-{}.json", std::process::id()));
        std::fs::write(&file, "{ nope").unwrap();
        let settings = Settings::default();
        settings.attach(&file);
        assert_eq!(settings.all(), json!({}));
    }
}
