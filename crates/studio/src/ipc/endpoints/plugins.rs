use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};

use sera_desktop_core::plugin::{self, capability, setting, Entry, Plugin, Problem, API};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    plugins::{Failure, Plugins},
    Studio,
};

fn extensions(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .flat_map(|e| e.extensions.iter().map(String::as_str))
        .collect()
}

const PICTURES: [(&str, &str); 5] = [
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
];

fn picture(plugin: &Plugin) -> Option<String> {
    let icon = Some(&plugin.manifest.icon).filter(|icon| !icon.is_empty())?;
    let path = plugin.folder.join(icon);
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let (_, mime) = PICTURES.iter().find(|(known, _)| *known == extension)?;
    let bytes = std::fs::read(&path).ok()?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

fn problem(problem: &Problem) -> Value {
    json!({
        "file": problem.file,
        "line": problem.line,
        "field": problem.field,
        "message": problem.message,
        "text": problem.to_string(),
    })
}

fn described(plugin: &Plugin) -> Value {
    let manifest = &plugin.manifest;
    json!({
        "id": manifest.id,
        "name": manifest.name,
        "version": manifest.version,
        "api": manifest.api.as_ref().map(ToString::to_string),
        "description": manifest.description,
        "author": manifest.author,
        "homepage": manifest.homepage,
        "license": manifest.license,
        "icon": picture(plugin),
        "category": manifest.category,
        "keywords": manifest.keywords,
        "folder": plugin.folder,
        "capabilities": manifest.capabilities.iter().filter_map(|id| capability::find(id)).map(|c| json!({
            "id": c.id(),
            "title": c.title(),
            "description": c.description(),
            "granted": plugin.allows(c.id()),
        })).collect::<Vec<_>>(),
        "requires": manifest.requires.iter().map(|r| json!({ "id": r.id, "range": r.range.to_string() })).collect::<Vec<_>>(),
        "settings": manifest.settings.iter().map(|s| json!({
            "key": s.key,
            "title": s.title,
            "description": s.description,
            "type": s.kind,
            "default": s.default,
            "options": s.options,
            "min": s.min,
            "max": s.max,
            "value": plugin.values.get(&s.key),
        })).collect::<Vec<_>>(),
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

fn failure(failure: &Failure) -> Value {
    json!({
        "folder": failure.folder,
        "error": failure.problem.to_string(),
        "problem": problem(&failure.problem),
    })
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({
        "api": API.to_string(),
        "folder": Plugins::folder(&studio.settings),
        "plugins": plugin::installed().into_iter().map(described).collect::<Vec<_>>(),
        "failures": studio.plugins.failures().iter().map(failure).collect::<Vec<_>>(),
        "capabilities": capability::all().iter().map(|c| json!({ "id": c.id(), "title": c.title(), "description": c.description() })).collect::<Vec<_>>(),
        "settingTypes": setting::kinds().map(|k| json!({ "name": k.name(), "description": k.description() })).collect::<Vec<_>>(),
    }))
}

fn installed(id: &str) -> Result<&'static Plugin, Fault> {
    plugin::find(id).ok_or_else(|| Fault::new(format!("no plugin named {id} is loaded")))
}

fn changed(studio: &Studio, id: &str, key: &str, value: Value) -> Result<Value, Fault> {
    Plugins::remember(&studio.settings, id, key, value)?;
    studio.plugins.load(&studio.settings);
    let plugin = installed(id)?;
    Ok(json!({ "id": id, "name": plugin.manifest.name, "plugin": described(plugin) }))
}

fn configure(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let given: Map<String, Value> = arg(args, "values")?;
    let plugin = installed(&id)?;
    let values = plugin
        .manifest
        .settings
        .iter()
        .map(|s| {
            let value = given.get(&s.key).unwrap_or(&s.default);
            s.check(value)
                .map(|checked| (s.key.clone(), checked))
                .map_err(|message| Fault::new(format!("{}: {message}", s.title)))
        })
        .collect::<Result<Map<_, _>, _>>()?;
    changed(studio, &id, "values", Value::Object(values))
}

fn grant(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let capability: String = arg(args, "capability")?;
    let allowed: bool = arg(args, "granted")?;
    let plugin = installed(&id)?;
    if !plugin.manifest.wants(&capability) {
        return Err(Fault::new(format!(
            "{} does not ask for {capability}",
            plugin.manifest.name
        )));
    }
    let granted: Vec<&String> = plugin
        .manifest
        .capabilities
        .iter()
        .filter(|c| match **c == capability {
            true => allowed,
            false => plugin.allows(c),
        })
        .collect();
    changed(studio, &id, "granted", json!(granted))
}

inventory::submit! { Endpoint("plugins.list", list) }
inventory::submit! { Endpoint("plugins.configure", configure) }
inventory::submit! { Endpoint("plugins.grant", grant) }
inventory::submit! { Kind("plugins.configure", "Changed a plugin's settings") }
inventory::submit! { Kind("plugins.grant", "Changed a plugin's permissions") }
inventory::submit! { Trace("plugins.configure", "plugins.configure", Source::Result("/name")) }
inventory::submit! { Trace("plugins.grant", "plugins.grant", Source::Result("/name")) }
