use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::Value;

use crate::cache::Fingerprint;

use super::{process::bounded, Outcome, Target};

const RUNNER: &str = include_str!("runner.py");
const PYTHON: &str = "SERA_PYTHON";
const SHOWN: usize = 40;

static LAUNCHED: AtomicU64 = AtomicU64::new(0);

fn interpreter(target: &Target) -> String {
    let fallback = match cfg!(windows) {
        true => "python",
        false => "python3",
    };

    target
        .interpreter
        .clone()
        .filter(|name| !name.trim().is_empty())
        .or_else(|| std::env::var(PYTHON).ok())
        .unwrap_or_else(|| fallback.to_owned())
}

fn source(cell: &Value) -> String {
    match &cell["source"] {
        Value::String(text) => text.clone(),
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

pub fn cells(path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let notebook: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;

    let cells = notebook["cells"]
        .as_array()
        .ok_or_else(|| format!("{} is not a Jupyter notebook", path.display()))?;

    Ok(cells
        .iter()
        .filter(|cell| cell["cell_type"] == "code")
        .map(source)
        .collect())
}

pub fn scratch(path: &Path, suffix: &str) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let launched = LAUNCHED.fetch_add(1, Ordering::Relaxed);

    std::env::temp_dir().join(format!(
        "sera-scheduled-{stem}-{}-{launched}-{suffix}.json",
        std::process::id()
    ))
}

fn unstarted(python: &str, error: std::io::Error) -> String {
    format!("{python} cannot be started: {error}. Install Python or set {PYTHON} to its path")
}

fn overrun(minutes: f64) -> String {
    format!(
        "the notebook was stopped at its time limit of {minutes} minute{}: \
         raise the limit of the schedule or shorten the notebook",
        if minutes == 1.0 { "" } else { "s" }
    )
}

pub struct Ran {
    pub cells: usize,
    pub printed: String,
    pub error: Option<String>,
}

pub fn launch(target: &Target, capture: Option<&Path>) -> Result<Ran, String> {
    let path = Path::new(&target.path);
    let code = cells(path)?;
    let cells_file = scratch(path, "cells");

    fs::write(
        &cells_file,
        serde_json::to_string(&code).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("{}: {e}", cells_file.display()))?;

    let folder = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    let python = interpreter(target);
    let mut command = Command::new(&python);

    command
        .arg("-c")
        .arg(RUNNER)
        .arg(&cells_file)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUNBUFFERED", "1")
        .current_dir(folder);

    if let Some(capture) = capture {
        command.arg(capture);
    }

    let (printed, errors) = (scratch(path, "printed"), scratch(path, "errors"));
    let ended = bounded(&mut command, target.patience(), [&printed, &errors])
        .map_err(|e| unstarted(&python, e));

    let _ = fs::remove_file(&cells_file);
    let ended = ended?;

    let error = match ended.status {
        None => Some(overrun(target.minutes())),
        Some(status) if status.success() => None,
        Some(status) => Some(
            ended
                .errors
                .lines()
                .last()
                .map_or_else(|| format!("the notebook stopped: {status}"), str::to_owned),
        ),
    };

    Ok(Ran {
        cells: code.len(),
        printed: ended.printed,
        error,
    })
}

pub fn echo(target: &Target, ran: &Ran, log: &mut Vec<String>) {
    let lines: Vec<&str> = ran.printed.lines().collect();

    log.push(format!("{}: {} code cells", target.path, ran.cells));
    log.extend(
        lines[lines.len().saturating_sub(SHOWN)..]
            .iter()
            .map(|line| line.to_string()),
    );
}

pub fn run(target: &Target, log: &mut Vec<String>) -> Result<Outcome, String> {
    let ran = launch(target, None)?;

    echo(target, &ran, log);

    if let Some(error) = ran.error {
        return Err(error);
    }

    Ok(Outcome {
        rows: ran.cells as u64,
        fingerprints: vec![Fingerprint::bytes(ran.printed.as_bytes())],
        ..Outcome::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_code_cells_in_both_source_shapes() {
        let path = std::env::temp_dir().join(format!("sera-nb-{}.ipynb", std::process::id()));

        let notebook = json!({
            "cells": [
                { "cell_type": "markdown", "source": "# Title" },
                { "cell_type": "code", "source": ["x = 1\n", "print(x)"] },
                { "cell_type": "code", "source": "print(x + 1)" }
            ]
        });

        fs::write(&path, notebook.to_string()).unwrap();

        assert_eq!(cells(&path).unwrap(), ["x = 1\nprint(x)", "print(x + 1)"]);

        fs::write(&path, "{}").unwrap();
        assert!(cells(&path).unwrap_err().contains("not a Jupyter notebook"));
    }

    #[test]
    fn the_interpreter_can_be_chosen_per_job() {
        let target = Target {
            interpreter: Some("py-custom".into()),
            ..Target::default()
        };

        assert_eq!(interpreter(&target), "py-custom");
    }

    #[test]
    fn a_missing_python_says_how_to_choose_one() {
        let path = scratch(Path::new("empty.ipynb"), "test");

        fs::write(&path, json!({ "cells": [] }).to_string()).unwrap();

        let target = Target {
            path: path.display().to_string(),
            interpreter: Some("no-such-python".into()),
            ..Target::default()
        };

        let error = run(&target, &mut Vec::new()).unwrap_err();

        assert!(error.starts_with("no-such-python cannot be started"));
        assert!(error.contains(PYTHON));
    }
}
