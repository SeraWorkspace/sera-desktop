use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};

use sera_desktop_core::plugin::{
    self, calls, capability, point, setting, Entry, Plugin, Problem, API,
};

use crate::{
    crashes,
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    notebook::interpreters,
    plugins::{catalog, origin, python, Failure, Plugins},
    Studio,
};

const SHOWN_ERRORS: usize = 20;
const SHOWN_CALLS: usize = 40;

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

fn errors(plugin: &Plugin) -> Vec<Value> {
    let logged = calls::of(&plugin.manifest.id);
    let failed: Vec<_> = logged.iter().filter(|call| call.error.is_some()).collect();
    failed
        .iter()
        .skip(failed.len().saturating_sub(SHOWN_ERRORS))
        .map(|call| {
            json!({
                "at": call.at,
                "function": call.function,
                "line": call.line,
                "message": call.error,
            })
        })
        .collect()
}

fn timings(studio: &Studio, plugin: &Plugin) -> Vec<Value> {
    if !Plugins::developer(&studio.settings) {
        return Vec::new();
    }
    let logged = calls::of(&plugin.manifest.id);
    logged
        .iter()
        .skip(logged.len().saturating_sub(SHOWN_CALLS))
        .map(|call| {
            json!({
                "at": call.at,
                "function": call.function,
                "took": call.took.as_secs_f64() * 1000.0,
                "line": call.line,
                "error": call.error,
            })
        })
        .collect()
}

fn described(studio: &Studio, plugin: &Plugin, loaded: bool) -> Value {
    let manifest = &plugin.manifest;
    let state = Plugins::state(&studio.settings, &manifest.id);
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
        "language": plugin.language.id(),
        "code": plugin.language.file(),
        "runs": plugin.language.capability(),
        "environment": json!({
            "frame": manifest.environment.frame,
            "packages": manifest.environment.packages,
        }),
        "loaded": loaded,
        "enabled": Plugins::enabled(&studio.settings, &manifest.id),
        "origin": state.get("origin"),
        "errors": errors(plugin),
        "calls": timings(studio, plugin),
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
        "contributes": manifest.contributes.iter().map(|(point, items)| (point.clone(), json!(items.iter().enumerate().map(|(at, item)| {
            let mut item = item.clone();
            item["id"] = json!(plugin.contribution(point, at));
            item
        }).collect::<Vec<_>>()))).collect::<Map<String, Value>>(),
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
    let loaded = studio.plugins.loaded();
    let plugins: Vec<_> = plugin::installed()
        .into_iter()
        .map(|plugin| described(studio, plugin, true))
        .chain(
            loaded
                .off
                .iter()
                .map(|plugin| described(studio, plugin, false)),
        )
        .collect();
    Ok(json!({
        "api": API.to_string(),
        "folder": Plugins::folder(&studio.settings),
        "safe": Plugins::safe(&studio.settings),
        "developer": Plugins::developer(&studio.settings),
        "plugins": plugins,
        "failures": loaded.failures.iter().map(failure).collect::<Vec<_>>(),
        "capabilities": capability::all().iter().map(|c| json!({ "id": c.id(), "title": c.title(), "description": c.description() })).collect::<Vec<_>>(),
        "settingTypes": setting::kinds().map(|k| json!({ "name": k.name(), "description": k.description() })).collect::<Vec<_>>(),
        "points": point::all().iter().map(|p| json!({ "id": p.id(), "title": p.title(), "description": p.description() })).collect::<Vec<_>>(),
        "origins": origin::all().map(|o| json!({ "id": o.id(), "title": o.title() })).collect::<Vec<_>>(),
    }))
}

fn with<T>(studio: &Studio, id: &str, use_it: impl FnOnce(&Plugin) -> T) -> Result<T, Fault> {
    if let Some(plugin) = plugin::find(id) {
        return Ok(use_it(plugin));
    }
    let loaded = studio.plugins.loaded();
    loaded
        .off
        .iter()
        .find(|plugin| plugin.manifest.id == id)
        .map(use_it)
        .ok_or_else(|| Fault::new(format!("no plugin named {id}")))
}

fn shown(studio: &Studio, id: &str) -> Result<Value, Fault> {
    let loaded = plugin::find(id).is_some();
    with(
        studio,
        id,
        |plugin| json!({ "id": id, "name": plugin.manifest.name, "plugin": described(studio, plugin, loaded) }),
    )
}

fn changed(studio: &Studio, id: &str, key: &str, value: Value) -> Result<Value, Fault> {
    Plugins::remember(&studio.settings, id, key, value)?;
    studio.plugins.load(&studio.settings);
    shown(studio, id)
}

fn configure(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let given: Map<String, Value> = arg(args, "values")?;
    let values = with(studio, &id, |plugin| {
        plugin
            .manifest
            .settings
            .iter()
            .map(|s| {
                let value = given.get(&s.key).unwrap_or(&s.default);
                s.check(value)
                    .map(|checked| (s.key.clone(), checked))
                    .map_err(|message| Fault::new(format!("{}: {message}", s.title)))
            })
            .collect::<Result<Map<_, _>, _>>()
    })??;
    changed(studio, &id, "values", Value::Object(values))
}

fn grant(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let capability: String = arg(args, "capability")?;
    let allowed: bool = arg(args, "granted")?;
    let granted = with(studio, &id, |plugin| {
        if !plugin.manifest.wants(&capability) {
            return Err(Fault::new(format!(
                "{} does not ask for {capability}",
                plugin.manifest.name
            )));
        }
        Ok(plugin
            .manifest
            .capabilities
            .iter()
            .filter(|c| match **c == capability {
                true => allowed,
                false => plugin.allows(c),
            })
            .cloned()
            .collect::<Vec<_>>())
    })??;
    let packages = with(studio, &id, |plugin| {
        match allowed && plugin.language.capability() == Some(capability.as_str()) {
            true => plugin.manifest.environment.packages.clone(),
            false => Vec::new(),
        }
    })?;
    if !packages.is_empty() {
        let interpreter = python::interpreter();
        let installed = interpreters::install(&interpreter, &packages).map_err(Fault::new)?;
        if !installed.ok {
            return Err(Fault::new(format!(
                "could not install {} into {interpreter}: {}",
                packages.join(", "),
                installed.output.lines().last().unwrap_or_default()
            )));
        }
    }
    changed(studio, &id, "granted", json!(granted))
}

fn install(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let from: String = arg(args, "from")?;
    let id = studio.plugins.install(&studio.settings, &from)?;
    shown(studio, &id)
}

fn update(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let id = studio.plugins.update(&studio.settings, &id)?;
    shown(studio, &id)
}

fn uninstall(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let name = with(studio, &id, |plugin| plugin.manifest.name.clone())?;
    studio.plugins.uninstall(&studio.settings, &id)?;
    Ok(json!({ "id": id, "name": name }))
}

fn enable(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let enabled: bool = arg(args, "enabled")?;
    studio.plugins.enable(&studio.settings, &id, enabled)?;
    shown(studio, &id)
}

fn reload(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    studio.plugins.load(&studio.settings);
    list(studio, &Value::Null)
}

fn safe(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let on: bool = arg(args, "on")?;
    studio.plugins.protect(&studio.settings, on)?;
    Ok(json!({ "safe": Plugins::safe(&studio.settings), "detail": if on { "on" } else { "off" } }))
}

fn develop(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let on: bool = arg(args, "on")?;
    studio.plugins.develop(&studio.settings, on)?;
    Ok(json!({ "developer": on, "detail": if on { "on" } else { "off" } }))
}

fn forget(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    calls::forget(&id);
    Ok(json!({ "id": id }))
}

fn browse(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let homepage = with(studio, &id, |plugin| plugin.manifest.homepage.clone())?;
    if !homepage.starts_with("https://") && !homepage.starts_with("http://") {
        return Err(Fault::new(format!("{id} has no web homepage")));
    }
    crashes::browse(&homepage)?;
    Ok(json!({ "id": id, "homepage": homepage }))
}

fn catalog(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let fresh = args["fresh"].as_bool().unwrap_or(false);
    let query = args["query"].as_str().unwrap_or_default();
    let installed: Vec<(String, String)> = plugin::installed()
        .into_iter()
        .map(|plugin| (plugin.manifest.id.clone(), plugin.manifest.version.clone()))
        .chain(
            studio
                .plugins
                .loaded()
                .off
                .iter()
                .map(|plugin| (plugin.manifest.id.clone(), plugin.manifest.version.clone())),
        )
        .collect();
    let version = |id: &str| {
        installed
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, version)| version.as_str())
    };
    Ok(studio.plugins.browse(&studio.settings, fresh, |shelf| {
        json!({
            "address": shelf.address,
            "default": catalog::ADDRESS,
            "categories": shelf.catalog.categories(),
            "plugins": shelf
                .catalog
                .listings
                .iter()
                .filter(|listing| listing.matches(query))
                .map(|listing| Plugins::described(shelf, listing, version(&listing.id)))
                .collect::<Vec<_>>(),
        })
    })?)
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let id = studio.plugins.get(&studio.settings, &id)?;
    shown(studio, &id)
}

fn point(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let address: String = arg(args, "address")?;
    studio.plugins.point(&studio.settings, &address)?;
    Ok(json!({ "address": Plugins::catalog_address(&studio.settings) }))
}

inventory::submit! { Endpoint("plugins.list", list) }
inventory::submit! { Endpoint("plugins.catalog", catalog) }
inventory::submit! { Endpoint("plugins.get", get) }
inventory::submit! { Endpoint("plugins.point", point) }
inventory::submit! { Endpoint("plugins.configure", configure) }
inventory::submit! { Endpoint("plugins.grant", grant) }
inventory::submit! { Endpoint("plugins.install", install) }
inventory::submit! { Endpoint("plugins.update", update) }
inventory::submit! { Endpoint("plugins.uninstall", uninstall) }
inventory::submit! { Endpoint("plugins.enable", enable) }
inventory::submit! { Endpoint("plugins.reload", reload) }
inventory::submit! { Endpoint("plugins.safe", safe) }
inventory::submit! { Endpoint("plugins.develop", develop) }
inventory::submit! { Endpoint("plugins.forget", forget) }
inventory::submit! { Endpoint("plugins.browse", browse) }
inventory::submit! { Kind("plugins.configure", "Changed a plugin's settings") }
inventory::submit! { Kind("plugins.grant", "Changed a plugin's permissions") }
inventory::submit! { Kind("plugins.install", "Installed a plugin") }
inventory::submit! { Kind("plugins.get", "Installed a plugin from the catalog") }
inventory::submit! { Kind("plugins.point", "Changed the plugin catalog address") }
inventory::submit! { Kind("plugins.update", "Updated a plugin") }
inventory::submit! { Kind("plugins.uninstall", "Uninstalled a plugin") }
inventory::submit! { Kind("plugins.enable", "Turned a plugin on or off") }
inventory::submit! { Kind("plugins.safe", "Switched plugin safe mode") }
inventory::submit! { Kind("plugins.develop", "Switched plugin developer mode") }
inventory::submit! { Trace("plugins.configure", "plugins.configure", Source::Result("/name")) }
inventory::submit! { Trace("plugins.grant", "plugins.grant", Source::Result("/name")) }
inventory::submit! { Trace("plugins.install", "plugins.install", Source::Result("/name")) }
inventory::submit! { Trace("plugins.get", "plugins.get", Source::Result("/name")) }
inventory::submit! { Trace("plugins.point", "plugins.point", Source::Result("/address")) }
inventory::submit! { Trace("plugins.update", "plugins.update", Source::Result("/name")) }
inventory::submit! { Trace("plugins.uninstall", "plugins.uninstall", Source::Result("/name")) }
inventory::submit! { Trace("plugins.enable", "plugins.enable", Source::Result("/name")) }
inventory::submit! { Trace("plugins.safe", "plugins.safe", Source::Result("/detail")) }
inventory::submit! { Trace("plugins.develop", "plugins.develop", Source::Result("/detail")) }
