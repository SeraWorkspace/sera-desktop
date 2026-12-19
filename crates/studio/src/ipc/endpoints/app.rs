use serde_json::{json, Value};

use sera_desktop_core::{command, kernel, source};

use crate::{
    ipc::{Endpoint, Fault},
    Studio,
};

fn info(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "kernel": kernel::best().name(),
        "kernels": kernel::all().filter(|k| k.available()).map(|k| k.name()).collect::<Vec<_>>(),
        "extensions": source::extensions(),
    }))
}

fn usage(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let usage = studio.session().usage();
    Ok(json!({
        "entries": usage.entries,
        "used": usage.used,
        "budget": usage.budget,
        "hits": usage.hits,
        "misses": usage.misses,
    }))
}

fn commands(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(command::all()
        .iter()
        .map(|c| json!({ "id": c.id(), "title": c.title(), "shortcut": c.shortcut() }))
        .collect())
}

inventory::submit! { Endpoint("app.info", info) }
inventory::submit! { Endpoint("app.usage", usage) }
inventory::submit! { Endpoint("app.commands", commands) }
