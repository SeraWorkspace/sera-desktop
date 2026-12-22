use std::{io, path::Path};

use serde_json::{json, Value};

use crate::{journal::Actor, settings::Settings, Fault};

pub const SHARED: &str = "sharedNotebooks";
pub const KNOWN: &str = "knownNotebooks";
const LIMIT: usize = 30;

fn key(path: &Path) -> String {
    path.display().to_string()
}

fn list(settings: &Settings, setting: &str) -> Vec<String> {
    settings
        .get(setting)
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

pub fn shared(settings: &Settings, path: &Path) -> bool {
    list(settings, SHARED).contains(&key(path))
}

pub fn share(settings: &Settings, path: &Path, on: bool) -> io::Result<()> {
    let key = key(path);
    let mut all = list(settings, SHARED);
    all.retain(|known| *known != key);
    if on {
        all.push(key);
    }
    settings.set(SHARED, json!(all))
}

pub fn remember(settings: &Settings, path: &Path) -> io::Result<()> {
    let key = key(path);
    let mut known = list(settings, KNOWN);
    known.retain(|seen| *seen != key);
    known.insert(0, key);
    known.truncate(LIMIT);
    settings.set(KNOWN, json!(known))
}

pub fn allowed(settings: &Settings, actor: &Actor, path: &Path) -> Result<(), Fault> {
    match actor.is_guest() && !shared(settings, path) {
        true => Err(Fault::new("this notebook is private to the host")),
        false => Ok(()),
    }
}

fn entry(path: &str) -> Value {
    let file = Path::new(path);
    json!({
        "path": path,
        "name": file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "exists": file.exists(),
    })
}

pub fn groups(settings: &Settings, actor: &Actor) -> Value {
    let shared = list(settings, SHARED);
    let private: Vec<Value> = match actor.is_guest() {
        true => Vec::new(),
        false => list(settings, KNOWN)
            .iter()
            .filter(|path| !shared.contains(path))
            .map(|path| entry(path))
            .collect(),
    };
    json!({
        "shared": shared.iter().map(|path| entry(path)).collect::<Vec<_>>(),
        "private": private,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_shared_and_private_notebooks_apart() {
        let dir = std::env::temp_dir().join(format!("sera-sharing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let settings = Settings::default();
        settings.attach(&dir.join("settings.json"));
        let (review, budget) = (dir.join("review.ipynb"), dir.join("budget.ipynb"));
        remember(&settings, &review).unwrap();
        remember(&settings, &budget).unwrap();
        share(&settings, &review, true).unwrap();
        let host = Actor::host("Ada");
        let guest = Actor::guest(1, "Bob");
        let seen = groups(&settings, &host);
        assert_eq!(seen["shared"][0]["name"], "review.ipynb");
        assert_eq!(seen["private"][0]["name"], "budget.ipynb");
        assert_eq!(groups(&settings, &guest)["private"], json!([]));
        assert!(allowed(&settings, &guest, &review).is_ok());
        assert!(allowed(&settings, &guest, &budget).is_err());
        assert!(allowed(&settings, &host, &budget).is_ok());
        share(&settings, &review, false).unwrap();
        assert!(allowed(&settings, &guest, &review).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
