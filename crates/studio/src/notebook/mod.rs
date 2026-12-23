pub mod bridge;
pub mod history;
pub mod interpreters;
mod kernel;
pub mod memory;
pub mod sharing;

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};

use serde::Serialize;
use serde_json::{json, ser::PrettyFormatter, Serializer, Value};

pub use kernel::{Kernel, Signal};

pub const EXTENSION: &str = "ipynb";

pub type Shared = Arc<Mutex<Kernel>>;

#[derive(Default)]
pub struct Kernels(Mutex<HashMap<PathBuf, (Shared, Signal)>>);

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Kernels {
    pub fn get(&self, path: &Path, interpreter: &str) -> io::Result<Shared> {
        let mut kernels = lock(&self.0);
        let running = kernels
            .get(path)
            .filter(|(_, signal)| signal.interpreter == interpreter && signal.alive())
            .map(|(kernel, _)| kernel.clone());
        match running {
            Some(kernel) => Ok(kernel),
            None => {
                let started = Kernel::start(interpreter, path.parent().unwrap_or(Path::new(".")))?;
                let signal = started.signal();
                let kernel = Arc::new(Mutex::new(started));
                kernels.insert(path.to_owned(), (kernel.clone(), signal));
                Ok(kernel)
            }
        }
    }

    pub fn running(&self, path: &Path) -> bool {
        lock(&self.0)
            .get(path)
            .is_some_and(|(_, signal)| signal.alive())
    }

    pub fn existing(&self, path: &Path) -> Option<Shared> {
        lock(&self.0)
            .get(path)
            .filter(|(_, signal)| signal.alive())
            .map(|(kernel, _)| kernel.clone())
    }

    pub fn interrupt(&self, path: &Path) -> io::Result<bool> {
        let signal = lock(&self.0).get(path).map(|(_, signal)| signal.clone());
        signal.map_or(Ok(false), |signal| signal.interrupt())
    }

    pub fn stop(&self, path: &Path) -> bool {
        lock(&self.0).remove(path).is_some()
    }
}

pub fn run(kernel: &Shared, code: &str) -> io::Result<Value> {
    lock(kernel).execute(code)
}

pub fn variables(kernel: &Shared) -> io::Result<Value> {
    lock(kernel).inspect()
}

pub fn snapshot(kernel: &Shared, target: &Path) -> io::Result<Value> {
    lock(kernel).snapshot(target)
}

pub fn restore(kernel: &Shared, source: &Path) -> io::Result<Value> {
    lock(kernel).restore(source)
}

pub fn memory(kernel: &Shared) -> io::Result<Value> {
    lock(kernel).memory()
}

static SAVED: AtomicU64 = AtomicU64::new(0);

pub fn identifier(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

pub fn dataset(kernel: &Shared, name: &str) -> io::Result<PathBuf> {
    if !identifier(name) {
        return Err(io::Error::other(format!("{name} is not a variable name")));
    }
    let folder = std::env::temp_dir().join("sera-notebooks").join(format!(
        "{}-{}",
        std::process::id(),
        SAVED.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&folder)?;
    lock(kernel).save(name, &folder.join(format!("{name}.csv")))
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
        assert_eq!(first["writes"], json!(["x"]));
        assert_eq!(second["reads"], json!(["x"]));
        assert!(first["memory"]["resident"]
            .as_u64()
            .is_some_and(|bytes| bytes > 0));
        let seen = variables(&kernel).unwrap();
        assert_eq!(seen.as_array().map(Vec::len), Some(2));
        assert_eq!(
            (seen[0]["name"].as_str(), seen[0]["type"].as_str()),
            (Some("x"), Some("int"))
        );
        assert_eq!(seen[1]["preview"], "40");
        assert!(dataset(&kernel, "x")
            .unwrap_err()
            .to_string()
            .contains("not a data frame"));
        assert!(dataset(&kernel, "x; y").is_err());
        assert!(run(&kernel, "exit()").is_ok());
        assert!(kernels.running(&path));
        assert!(kernels.stop(&path) && !kernels.running(&path));
    }

    #[test]
    fn previews_and_saves_data_frames() {
        let Some(python) = python() else { return };
        let kernels = Kernels::default();
        let path = std::env::temp_dir().join("sera-frames-test.ipynb");
        let kernel = kernels.get(&path, python).unwrap();
        let shown = run(&kernel, "import pandas as pd\nframe = pd.DataFrame({'a': [1.5, float('nan')], 'b': ['x', 'y']})\nframe").unwrap();
        if !shown["ok"].as_bool().unwrap_or_default() {
            kernels.stop(&path);
            return;
        }
        let table = &shown["outputs"][0]["data"]["application/vnd.sera.table+json"];
        assert_eq!(table["columns"], json!(["a", "b"]));
        assert_eq!(table["rows"], json!([[1.5, "x"], [null, "y"]]));
        assert_eq!(table["total"], 2);
        let saved = dataset(&kernel, "frame").unwrap();
        assert!(fs::read_to_string(&saved).unwrap().starts_with("a,b"));
        assert_eq!(variables(&kernel).unwrap()[0]["table"], true);
        kernels.stop(&path);
    }

    #[test]
    fn interrupts_a_running_cell_and_keeps_the_variables() {
        let Some(python) = python() else { return };
        let kernels = Kernels::default();
        let path = std::env::temp_dir().join("sera-interrupt-test.ipynb");
        let kernel = kernels.get(&path, python).unwrap();
        run(&kernel, "kept = 7").unwrap();
        assert!(!kernels.interrupt(&path).unwrap());
        let looping = kernel.clone();
        let worker = std::thread::spawn(move || run(&looping, "while True:\n    pass"));
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert!(kernels.interrupt(&path).unwrap());
        let reply = worker.join().unwrap().unwrap();
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["outputs"][0]["ename"], "KeyboardInterrupt");
        assert_eq!(
            run(&kernel, "kept").unwrap()["outputs"][0]["data"]["text/plain"],
            "7"
        );
        kernels.stop(&path);
    }
}
