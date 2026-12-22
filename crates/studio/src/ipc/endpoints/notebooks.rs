use std::path::{Path, PathBuf};

use base64::Engine;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    notebook::{self, interpreters, sharing},
    Studio,
};

pub(super) fn path(studio: &Studio, args: &Value) -> Result<PathBuf, Fault> {
    let path: PathBuf = arg(args, "path")?;
    match path.extension().and_then(|e| e.to_str()) {
        Some(notebook::EXTENSION) => {
            sharing::allowed(&studio.settings, &studio.actor(), &path)?;
            Ok(path)
        }
        _ => Err(Fault::new(format!(
            "{} is not a .{} notebook",
            path.display(),
            notebook::EXTENSION
        ))),
    }
}

fn remember(studio: &Studio, path: &Path) -> Result<(), Fault> {
    match studio.actor().is_guest() {
        true => Ok(()),
        false => Ok(sharing::remember(&studio.settings, path)?),
    }
}

pub(super) fn name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn kernel(studio: &Studio, path: &Path) -> Value {
    json!({ "running": studio.kernels.running(path), "interpreter": interpreters::chosen(&studio.settings, path, None) })
}

fn opened(studio: &Studio, path: PathBuf, notebook: Value) -> Value {
    json!({ "name": name(&path), "kernel": kernel(studio, &path), "path": path, "notebook": notebook })
}

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let notebook = notebook::read(&path).map_err(Fault::new)?;
    remember(studio, &path)?;
    Ok(opened(studio, path, notebook))
}

fn create(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let notebook = notebook::blank();
    notebook::write(&path, &notebook)?;
    remember(studio, &path)?;
    Ok(opened(studio, path, notebook))
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let bytes = notebook::write(&path, &args["notebook"])?;
    studio.live.edited(&studio.actor(), &path);
    Ok(json!({ "path": path, "bytes": bytes }))
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let code: String = arg(args, "code")?;
    let interpreter = interpreters::chosen(&studio.settings, &path, args["interpreter"].as_str());
    let kernel = studio.kernels.get(&path, &interpreter)?;
    let reply = notebook::run(&kernel, &code);
    if reply.is_err() {
        studio.kernels.stop(&path);
    }
    Ok(json!({ "reply": reply?, "kernel": { "running": true, "interpreter": interpreter } }))
}

fn interrupt(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    Ok(json!({ "interrupted": studio.kernels.interrupt(&path)? }))
}

fn restart(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let stopped = studio.kernels.stop(&path);
    Ok(json!({ "stopped": stopped, "name": name(&path) }))
}

fn interpreters(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let found = interpreters::discover(path.parent().unwrap_or(Path::new(".")));
    Ok(json!({ "found": found, "kernel": kernel(studio, &path) }))
}

fn choose(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let interpreter: String = arg(args, "interpreter")?;
    interpreters::choose(&studio.settings, &path, &interpreter)?;
    studio.kernels.stop(&path);
    Ok(json!({ "name": name(&path), "kernel": kernel(studio, &path) }))
}

fn install(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let packages: Vec<String> = arg(args, "packages")?;
    let interpreter = interpreters::chosen(&studio.settings, &path, None);
    let installed = interpreters::install(&interpreter, &packages).map_err(Fault::new)?;
    Ok(
        json!({ "installed": installed, "packages": packages.join(", "), "interpreter": interpreter }),
    )
}

fn dataset(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let name: String = arg(args, "name")?;
    let kernel = studio
        .kernels
        .existing(&path)
        .ok_or_else(|| Fault::new("the kernel is not running, run the notebook first"))?;
    let file = notebook::dataset(&kernel, &name)?;
    Ok(json!({ "file": file, "name": name }))
}

const EXPORTS: [(&str, bool); 5] = [
    ("png", true),
    ("jpg", true),
    ("jpeg", true),
    ("svg", false),
    ("html", false),
];

fn export(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let target: PathBuf = arg(args, "target")?;
    let content: String = arg(args, "content")?;
    let extension = target
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let binary = EXPORTS
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, binary)| *binary)
        .ok_or_else(|| Fault::new(format!("charts cannot be saved as .{extension}")))?;
    let bytes = match binary {
        true => base64::engine::general_purpose::STANDARD
            .decode(content.trim())
            .map_err(|error| Fault::new(format!("the chart image is damaged: {error}")))?,
        false => content.into_bytes(),
    };
    std::fs::write(&target, &bytes)?;
    Ok(json!({ "target": target, "bytes": bytes.len(), "name": name(&target) }))
}

fn variables(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let found = studio
        .kernels
        .existing(&path)
        .map(|kernel| notebook::variables(&kernel))
        .transpose()?;
    Ok(json!({ "variables": found.unwrap_or_else(|| json!([])) }))
}

inventory::submit! { Endpoint("notebooks.open", open) }
inventory::submit! { Endpoint("notebooks.create", create) }
inventory::submit! { Endpoint("notebooks.save", save) }
inventory::submit! { Endpoint("notebooks.run", run) }
inventory::submit! { Endpoint("notebooks.interrupt", interrupt) }
inventory::submit! { Endpoint("notebooks.restart", restart) }
inventory::submit! { Endpoint("notebooks.interpreters", interpreters) }
inventory::submit! { Endpoint("notebooks.choose", choose) }
inventory::submit! { Endpoint("notebooks.install", install) }
inventory::submit! { Endpoint("notebooks.variables", variables) }
inventory::submit! { Endpoint("notebooks.dataset", dataset) }
inventory::submit! { Endpoint("notebooks.export", export) }
inventory::submit! { Grant("notebooks.open", Role::Viewer) }
inventory::submit! { Grant("notebooks.save", Role::Editor) }
inventory::submit! { Grant("notebooks.run", Role::Editor) }
inventory::submit! { Grant("notebooks.interrupt", Role::Editor) }
inventory::submit! { Grant("notebooks.variables", Role::Viewer) }
inventory::submit! { Trace("notebooks.open", "notebook.open", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.create", "notebook.open", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.restart", "notebook.restart", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.choose", "notebook.kernel", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.install", "notebook.install", Source::Result("/packages")) }
inventory::submit! { Trace("notebooks.export", "notebook.export", Source::Result("/name")) }
