use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::cache::Fingerprint;

use super::{
    notebook::{echo, launch, scratch},
    now, stamp, Outcome, Target,
};

const STYLE: &str = include_str!("report.css");

#[derive(Deserialize, Default)]
#[serde(default)]
struct Cell {
    code: String,
    output: String,
    error: Option<String>,
}

fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

fn block(class: &str, text: &str) -> String {
    match text.trim().is_empty() {
        true => String::new(),
        false => format!("<pre class=\"{class}\">{}</pre>", escape(text)),
    }
}

fn section(cell: &Cell) -> String {
    let error = cell.error.as_deref().unwrap_or_default();

    [
        "<section>".to_owned(),
        block("code", &cell.code),
        block("output", &cell.output),
        block("output error", error),
        "</section>".to_owned(),
    ]
    .concat()
}

fn page(title: &str, cells: &[Cell], at: i64) -> String {
    let refreshed = stamp(at);
    let body: String = cells.iter().map(section).collect();

    [
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">".to_owned(),
        format!("<title>{}</title>", escape(title)),
        format!("<style>{STYLE}</style></head><body>"),
        format!("<header><h1>{}</h1>", escape(title)),
        format!(
            "<p>Refreshed {refreshed} · {} code cells</p></header>",
            cells.len()
        ),
        body,
        "</body></html>\n".to_owned(),
    ]
    .concat()
}

fn destination(target: &Target) -> PathBuf {
    match target.export.as_deref().filter(|e| !e.trim().is_empty()) {
        Some(export) => PathBuf::from(export),
        None => Path::new(&target.path).with_extension("html"),
    }
}

pub fn run(target: &Target, log: &mut Vec<String>) -> Result<Outcome, String> {
    let path = Path::new(&target.path);
    let capture = scratch(path, "outputs");

    let ran = launch(target, Some(&capture))?;
    let captured = fs::read_to_string(&capture);

    let _ = fs::remove_file(&capture);

    echo(target, &ran, log);

    let cells: Vec<Cell> = captured
        .map_err(|e| e.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|e| e.to_string()))
        .map_err(|cause| match &ran.error {
            Some(error) => format!("no report was written: {error}"),
            None => format!("no report was written, its outputs cannot be read: {cause}"),
        })?;
    let title = path.file_stem().unwrap_or_default().to_string_lossy();
    let file = destination(target);

    if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }

    fs::write(&file, page(&title, &cells, now()))
        .map_err(|e| format!("{}: {e}", file.display()))?;

    log.push(format!("report saved to {}", file.display()));

    if let Some(error) = ran.error {
        return Err(error);
    }

    Ok(Outcome {
        rows: cells.len() as u64,
        outputs: vec![file.display().to_string()],
        fingerprints: vec![Fingerprint::bytes(ran.printed.as_bytes())],
        ..Outcome::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_page_escapes_code_and_skips_empty_outputs() {
        let cells = [
            Cell {
                code: "print('<b>')".into(),
                output: "<b>\n".into(),
                error: None,
            },
            Cell {
                code: "x = 1".into(),
                ..Cell::default()
            },
        ];

        let html = page("Weekly", &cells, 0);

        assert!(html.contains("<title>Weekly</title>"));
        assert!(html.contains("print('&lt;b&gt;')"));
        assert_eq!(html.matches("class=\"output\"").count(), 1);
        assert!(html.contains("1970-01-01 00:00 UTC"));
    }

    #[test]
    fn the_report_goes_next_to_the_notebook_unless_told_otherwise() {
        let target = Target {
            path: "work/weekly.ipynb".into(),
            ..Target::default()
        };

        assert_eq!(destination(&target), Path::new("work/weekly.html"));

        let target = Target {
            export: Some("out/w.html".into()),
            ..target
        };

        assert_eq!(destination(&target), Path::new("out/w.html"));
    }
}
