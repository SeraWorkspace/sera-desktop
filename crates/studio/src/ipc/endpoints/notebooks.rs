use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    notebook, python, Studio,
};

fn path(args: &Value) -> Result<PathBuf, Fault> {
    let path: PathBuf = arg(args, "path")?;
    match path.extension().and_then(|e| e.to_str()) {
        Some(notebook::EXTENSION) => Ok(path),
        _ => Err(Fault::new(format!(
            "{} is not a .{} notebook",
            path.display(),
            notebook::EXTENSION
        ))),
    }
}

fn opened(studio: &Studio, path: PathBuf, notebook: Value) -> Value {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    json!({
        "path": path,
        "name": name,
        "notebook": notebook,
        "kernel": { "running": studio.kernels.running(&path), "interpreter": python::chosen(&studio.settings, None) },
    })
}

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(args)?;
    let notebook = notebook::read(&path).map_err(Fault::new)?;
    Ok(opened(studio, path, notebook))
}

fn create(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(args)?;
    let notebook = notebook::blank();
    notebook::write(&path, &notebook)?;
    Ok(opened(studio, path, notebook))
}

fn save(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(args)?;
    let bytes = notebook::write(&path, &args["notebook"])?;
    Ok(json!({ "path": path, "bytes": bytes }))
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(args)?;
    let code: String = arg(args, "code")?;
    let interpreter = python::chosen(&studio.settings, args["interpreter"].as_str());
    let kernel = studio.kernels.get(&path, &interpreter)?;
    let reply = notebook::run(&kernel, &code);
    if reply.is_err() {
        studio.kernels.stop(&path);
    }
    Ok(json!({ "reply": reply?, "kernel": { "running": true, "interpreter": interpreter } }))
}

fn interrupt(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(args)?;
    Ok(json!({ "interrupted": studio.kernels.interrupt(&path)? }))
}

fn restart(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(args)?;
    let stopped = studio.kernels.stop(&path);
    Ok(
        json!({ "stopped": stopped, "name": path.file_name().map(|n| n.to_string_lossy().into_owned()) }),
    )
}

inventory::submit! { Endpoint("notebooks.open", open) }
inventory::submit! { Endpoint("notebooks.create", create) }
inventory::submit! { Endpoint("notebooks.save", save) }
inventory::submit! { Endpoint("notebooks.run", run) }
inventory::submit! { Endpoint("notebooks.interrupt", interrupt) }
inventory::submit! { Endpoint("notebooks.restart", restart) }
inventory::submit! { Trace("notebooks.open", "notebook.open", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.create", "notebook.open", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.restart", "notebook.restart", Source::Result("/name")) }
