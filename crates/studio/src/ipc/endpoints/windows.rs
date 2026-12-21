use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{
    ipc::{Endpoint, Fault},
    windows::Launch,
    Studio,
};

fn open(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let project = args.get("path").and_then(Value::as_str).map(PathBuf::from);
    let process = Launch::spawn(project.as_deref())?;
    Ok(json!({ "process": process }))
}

fn launch(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let launch = studio.launch.get().cloned().unwrap_or_default();
    Ok(json!({ "detached": launch.detached, "project": launch.project }))
}

inventory::submit! { Endpoint("windows.open", open) }
inventory::submit! { Endpoint("windows.launch", launch) }
