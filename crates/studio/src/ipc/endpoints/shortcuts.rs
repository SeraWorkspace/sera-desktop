use std::collections::HashMap;

use serde_json::{json, Value};

use sera_desktop_core::command::{
    self,
    shortcut::{normalize, Keymap},
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    Studio,
};

const KEY: &str = "shortcuts";

fn overrides(studio: &Studio) -> HashMap<String, Option<String>> {
    studio
        .settings
        .get(KEY)
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

pub fn keymap(studio: &Studio) -> Keymap {
    Keymap::new(&overrides(studio))
}

fn shown(shortcut: &str) -> String {
    shortcut.replace(
        "Mod",
        if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        },
    )
}

pub fn catalog(studio: &Studio) -> Value {
    let keymap = keymap(studio);
    command::all()
        .iter()
        .map(|c| {
            json!({
                "id": c.id(),
                "title": c.title(),
                "shortcut": keymap.get(c.id()),
                "default": c.shortcut(),
            })
        })
        .collect()
}

fn store(studio: &Studio, overrides: HashMap<String, Option<String>>) -> Result<Value, Fault> {
    studio.settings.set(KEY, json!(overrides))?;
    studio
        .menus
        .rebind(&keymap(studio))
        .map_err(|e| Fault::new(format!("menu: {e}")))?;
    Ok(catalog(studio))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let found = command::find(&id).ok_or_else(|| Fault::new(format!("no command named {id}")))?;
    let wanted: Option<String> = arg(args, "shortcut").ok().flatten();
    let shortcut = wanted
        .as_deref()
        .map(normalize)
        .transpose()
        .map_err(|e| Fault::new(e.to_string()))?;
    if let Some(owner) = shortcut
        .as_deref()
        .and_then(|s| keymap(studio).owner(s, found.id()))
    {
        return Err(Fault::new(format!(
            "{} is already used by “{}”",
            shown(shortcut.as_deref().unwrap_or_default()),
            owner.title()
        )));
    }
    let mut all = overrides(studio);
    match shortcut.as_deref() == found.shortcut() {
        true => all.remove(&id),
        false => all.insert(id, shortcut),
    };
    store(studio, all)
}

fn reset(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut all = overrides(studio);
    match arg::<String>(args, "id") {
        Ok(id) => {
            all.remove(&id);
        }
        Err(_) => all.clear(),
    }
    let keymap = Keymap::new(&all);
    if let Some((a, b)) = keymap.conflicts().first() {
        return Err(Fault::new(format!(
            "resetting would give “{}” and “{}” the same shortcut, change one of them first",
            a.title(),
            b.title()
        )));
    }
    store(studio, all)
}

inventory::submit! { Endpoint("shortcuts.set", set) }
inventory::submit! { Endpoint("shortcuts.reset", reset) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn find<'a>(catalog: &'a Value, id: &str) -> &'a Value {
        catalog
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
    }

    #[test]
    fn rebinds_reports_conflicts_and_resets() {
        let studio = Studio::default();
        let moved = dispatch(
            &studio,
            "shortcuts.set",
            &json!({ "id": "data.cache", "shortcut": "ctrl+shift+j" }),
        )
        .unwrap();
        assert_eq!(find(&moved, "data.cache")["shortcut"], json!("Mod+Shift+J"));
        let clash = dispatch(
            &studio,
            "shortcuts.set",
            &json!({ "id": "data.stats", "shortcut": "Mod+O" }),
        )
        .unwrap_err();
        assert!(clash.to_string().contains("Open dataset or project"));
        assert!(dispatch(
            &studio,
            "shortcuts.set",
            &json!({ "id": "data.stats", "shortcut": "K" })
        )
        .is_err());
        let cleared = dispatch(
            &studio,
            "shortcuts.set",
            &json!({ "id": "view.palette", "shortcut": null }),
        )
        .unwrap();
        assert_eq!(find(&cleared, "view.palette")["shortcut"], Value::Null);
        assert_eq!(
            find(&cleared, "view.palette")["default"],
            json!("Mod+Shift+P")
        );
        dispatch(
            &studio,
            "shortcuts.set",
            &json!({ "id": "data.stats", "shortcut": "Mod+Shift+P" }),
        )
        .unwrap();
        assert!(
            dispatch(&studio, "shortcuts.reset", &json!({ "id": "view.palette" }))
                .unwrap_err()
                .to_string()
                .contains("Column statistics")
        );
        let fresh = dispatch(&studio, "shortcuts.reset", &json!({})).unwrap();
        assert_eq!(fresh, catalog(&Studio::default()));
    }
}
