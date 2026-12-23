use std::collections::HashMap;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn enable(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let states: HashMap<String, bool> = arg(args, "states")?;
    let changed = studio
        .menus
        .enable(&states)
        .map_err(|e| Fault::new(format!("menu: {e}")))?;
    Ok(json!({ "changed": changed }))
}

fn label(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let words: HashMap<String, String> = arg(args, "words")?;
    let changed = studio
        .menus
        .label(&words)
        .map_err(|e| Fault::new(format!("menu: {e}")))?;
    Ok(json!({ "changed": changed }))
}

inventory::submit! { Endpoint("menu.enable", enable) }
inventory::submit! { Endpoint("menu.label", label) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn ignores_states_before_the_menu_exists() {
        let studio = Studio::default();
        let done = dispatch(
            &studio,
            "menu.enable",
            &json!({ "states": { "file.open": false } }),
        )
        .unwrap();
        assert_eq!(done["changed"], json!(0));
    }

    #[test]
    fn labels_nothing_before_the_menu_exists() {
        let studio = Studio::default();
        let done = dispatch(
            &studio,
            "menu.label",
            &json!({ "words": { "File": "Fichier" } }),
        )
        .unwrap();
        assert_eq!(done["changed"], json!(0));
    }
}
