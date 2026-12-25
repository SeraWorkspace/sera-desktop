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
    Ok(json!({
        "detached": launch.detached,
        "project": launch.project,
        "export": launch.export,
    }))
}

const STATUS: &str = "SERA_DESKTOP_STATUS";

fn finish(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ok = args["ok"].as_bool().unwrap_or(false);
    let message = args["message"].as_str().unwrap_or_default();

    if let Some(path) = std::env::var_os(STATUS) {
        std::fs::write(path, message)?;
    }

    let code = if ok { 0 } else { 1 };
    let exited = studio.exit.now(code);

    Ok(json!({ "exited": exited, "code": code }))
}

inventory::submit! { Endpoint("windows.open", open) }

inventory::submit! { Endpoint("windows.finish", finish) }
inventory::submit! { Endpoint("windows.launch", launch) }
