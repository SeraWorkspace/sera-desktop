mod kernel;

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use serde::Serialize;
use serde_json::{json, ser::PrettyFormatter, Serializer, Value};

pub use kernel::Kernel;

pub const EXTENSION: &str = "ipynb";

pub type Shared = Arc<Mutex<Kernel>>;

#[derive(Default)]
pub struct Kernels(Mutex<HashMap<PathBuf, Shared>>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Kernels {
    pub fn get(&self, path: &Path, interpreter: &str) -> io::Result<Shared> {
        let mut kernels = lock(&self.0);
        let running = kernels
            .get(path)
            .filter(|kernel| {
                let mut kernel = lock(kernel);
                kernel.interpreter == interpreter && kernel.alive()
            })
            .cloned();
        match running {
            Some(kernel) => Ok(kernel),
            None => {
                let kernel = Arc::new(Mutex::new(Kernel::start(
                    interpreter,
                    path.parent().unwrap_or(Path::new(".")),
                )?));
                kernels.insert(path.to_owned(), kernel.clone());
                Ok(kernel)
            }
        }
    }

    pub fn running(&self, path: &Path) -> bool {
        lock(&self.0)
            .get(path)
            .is_some_and(|kernel| lock(kernel).alive())
    }

    pub fn stop(&self, path: &Path) -> bool {
        lock(&self.0).remove(path).is_some()
    }
}

pub fn run(kernel: &Shared, code: &str) -> io::Result<Value> {
    lock(kernel).execute(code)
}

pub fn blank() -> Value {
    json!({
        "cells": [{ "cell_type": "code", "execution_count": null, "metadata": {}, "outputs": [], "source": [] }],
        "metadata": {
            "kernelspec": { "display_name": "Python 3", "language": "python", "name": "python3" },
            "language_info": { "name": "python" }
        },
        "nbformat": 4,
        "nbformat_minor": 5
    })
}

pub fn check(notebook: &Value) -> Result<(), String> {
    let major = notebook["nbformat"].as_u64().unwrap_or_default();
    match (major, notebook["cells"].is_array()) {
        (4, true) => Ok(()),
        (4, false) => Err("the notebook has no cells list".into()),
        _ => Err(format!(
            "only nbformat 4 notebooks can be opened, this one is version {major}"
        )),
    }
}

pub fn read(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let notebook: Value = serde_json::from_str(&text)
        .map_err(|error| format!("{} is not valid JSON: {error}", path.display()))?;
    check(&notebook).map(|_| notebook)
}

pub fn text(notebook: &Value) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut serializer = Serializer::with_formatter(&mut bytes, PrettyFormatter::with_indent(b" "));
    notebook.serialize(&mut serializer)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn write(path: &Path, notebook: &Value) -> io::Result<u64> {
    check(notebook).map_err(io::Error::other)?;
    let bytes = text(notebook)?;
    let staging = path.with_extension(format!("{EXTENSION}.{}.tmp", std::process::id()));
    fs::write(&staging, &bytes)?;
    fs::rename(&staging, path)?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn python() -> Option<&'static str> {
        let name = crate::python::interpreter();
        std::process::Command::new(name)
            .arg("--version")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|_| name)
    }

    #[test]
    fn writes_notebooks_the_way_jupyter_does() {
        let path = std::env::temp_dir().join(format!("sera-notebook-{}.ipynb", std::process::id()));
        write(&path, &blank()).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.starts_with("{\n \"cells\": [") && saved.ends_with("}\n"));
        assert_eq!(read(&path).unwrap(), blank());
        assert!(check(&json!({ "nbformat": 3, "worksheets": [] }))
            .unwrap_err()
            .contains("version 3"));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_kernel_keeps_state_between_cells_and_reports_errors() {
        let Some(python) = python() else { return };
        let kernels = Kernels::default();
        let path = std::env::temp_dir().join("sera-kernel-test.ipynb");
        let kernel = kernels.get(&path, python).unwrap();
        let first = run(&kernel, "x = 20\nprint('hello')\nx + 1").unwrap();
        assert_eq!(first["outputs"][0]["text"], "hello\n");
        assert_eq!(first["outputs"][1]["data"]["text/plain"], "21");
        assert_eq!(first["outputs"][1]["execution_count"], 1);
        let second = run(&kernel, "y = x * 2\nraise ValueError(y)").unwrap();
        let error = &second["outputs"][0];
        assert_eq!(
            (error["ename"].as_str(), error["evalue"].as_str()),
            (Some("ValueError"), Some("40"))
        );
        assert!(!error["traceback"].to_string().contains("kernel"));
        let third = run(&kernel, "class C:\n    html = '<b>c</b>'\nC()").unwrap();
        assert_eq!(third["outputs"][0]["data"]["text/html"], "<b>c</b>");
        assert!(run(&kernel, "exit()").is_ok());
        assert!(kernels.running(&path));
        assert!(kernels.stop(&path) && !kernels.running(&path));
    }
}
