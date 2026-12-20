use serde_json::{json, Value};

use sera_desktop_core::{kernel, source};

use super::shortcuts::catalog;

use crate::{
    ipc::{Endpoint, Fault},
    live::{Grant, Role},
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

fn commands(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(catalog(studio))
}

inventory::submit! { Endpoint("app.info", info) }
inventory::submit! { Endpoint("app.usage", usage) }
inventory::submit! { Endpoint("app.commands", commands) }
inventory::submit! { Grant("app.usage", Role::Viewer) }
