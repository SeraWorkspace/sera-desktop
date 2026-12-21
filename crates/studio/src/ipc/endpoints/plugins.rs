use serde_json::{json, Value};

use sera_desktop_core::plugin::{self, Entry, Plugin};

use crate::{
    ipc::{Endpoint, Fault},
    plugins::Plugins,
    Studio,
};

fn extensions(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .flat_map(|e| e.extensions.iter().map(String::as_str))
        .collect()
}

fn described(plugin: &Plugin) -> Value {
    let manifest = &plugin.manifest;
    json!({
        "name": manifest.name,
        "version": manifest.version,
        "description": manifest.description,
        "folder": plugin.folder,
        "sources": extensions(&manifest.sources),
        "exporters": extensions(&manifest.exporters),
        "transforms": manifest.transforms.iter().map(|t| json!({ "name": t.function, "signature": t.title, "description": t.description })).collect::<Vec<_>>(),
        "commands": manifest.commands.iter().map(|c| json!({
            "id": plugin.command(c),
            "title": c.title,
            "code": format!("table.{}();", c.function),
        })).collect::<Vec<_>>(),
    })
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({
        "folder": Plugins::folder(&studio.settings),
        "plugins": plugin::installed().into_iter().map(described).collect::<Vec<_>>(),
        "failures": studio.plugins.failures().iter().map(|f| json!({ "folder": f.folder, "error": f.error })).collect::<Vec<_>>(),
    }))
}

inventory::submit! { Endpoint("plugins.list", list) }
