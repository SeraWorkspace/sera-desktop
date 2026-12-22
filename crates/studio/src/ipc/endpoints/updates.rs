use serde_json::{json, Value};

use crate::{
    ipc::{Endpoint, Fault},
    journal::{Kind, Source, Trace},
    update, Studio,
};

fn status(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(studio.updates.status(&studio.settings))
}

fn check(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    studio.updates.check(&studio.settings)
}

fn download(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    studio.updates.download(&studio.settings)
}

fn cancel(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({ "cancelled": studio.updates.cancel() }))
}

fn page(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    studio.updates.page()?;
    Ok(json!(true))
}

fn install(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    studio.updates.install()?;
    Ok(json!({ "restarting": true }))
}

const CHOICES: [(&str, &str); 2] = [
    ("automatic", update::AUTOMATIC),
    ("prerelease", update::PRERELEASES),
];

fn choose(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    for (key, setting) in CHOICES {
        if let Some(on) = args.get(key).and_then(Value::as_bool) {
            studio.settings.set(setting, json!(on))?;
        }
    }
    Ok(studio.updates.status(&studio.settings))
}

inventory::submit! { Endpoint("updates.status", status) }
inventory::submit! { Endpoint("updates.check", check) }
inventory::submit! { Endpoint("updates.download", download) }
inventory::submit! { Endpoint("updates.cancel", cancel) }
inventory::submit! { Endpoint("updates.install", install) }
inventory::submit! { Endpoint("updates.page", page) }
inventory::submit! { Endpoint("updates.choose", choose) }
inventory::submit! { Kind("app.update", "Downloaded an update") }
inventory::submit! { Trace("updates.download", "app.update", Source::Result("/release/version")) }
