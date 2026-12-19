use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn html(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let html: String = arg(args, "html")?;
    std::fs::write(&path, html.as_bytes())?;
    Ok(json!({ "path": path, "bytes": html.len() }))
}

inventory::submit! { Endpoint("export.html", html) }
