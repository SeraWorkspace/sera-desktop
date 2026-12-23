use std::{path::Path, sync::Arc};

use crate::{
    sink::{self, Sink},
    store::Table,
};

const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
const DEFAULT: &str = "csv";

#[derive(Clone)]
pub struct Output {
    pub name: String,
    pub sink: &'static Sink,
    pub table: Arc<Table>,
}

fn known() -> String {
    sink::all()
        .map(Sink::extension)
        .collect::<Vec<_>>()
        .join(", ")
}

fn sink_for(extension: &str) -> Result<&'static Sink, String> {
    sink::find(extension)
        .ok_or_else(|| format!("cannot save as {extension}, use one of {}", known()))
}

pub fn target(name: &str, format: Option<&str>) -> Result<(String, &'static Sink), String> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') {
        return Err("an output needs a file name such as clean.csv".into());
    }
    if name.contains(FORBIDDEN) || name.chars().any(char::is_control) {
        return Err(format!(
            "{name} is not a plain file name, outputs are written to the pipeline's folder"
        ));
    }
    let extension = Path::new(name).extension().and_then(|e| e.to_str());
    match (format, extension) {
        (Some(format), Some(extension)) if extension.eq_ignore_ascii_case(format) => {
            Ok((name.to_owned(), sink_for(format)?))
        }
        (Some(format), _) => {
            let sink = sink_for(format)?;
            Ok((format!("{name}.{}", sink.extension()), sink))
        }
        (None, Some(extension)) => Ok((name.to_owned(), sink_for(extension)?)),
        (None, None) => Ok((format!("{name}.{DEFAULT}"), sink_for(DEFAULT)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, format: Option<&str>) -> Result<String, String> {
        target(name, format).map(|(file, _)| file)
    }

    #[test]
    fn accepts_plain_names_and_picks_the_format() {
        assert_eq!(named("clean.csv", None).unwrap(), "clean.csv");
        assert_eq!(named(" clean ", None).unwrap(), "clean.csv");
        assert_eq!(named("clean", Some("json")).unwrap(), "clean.json");
        assert_eq!(named("clean.JSONL", Some("jsonl")).unwrap(), "clean.JSONL");
        assert_eq!(target("q3.tsv", None).unwrap().1.extension(), "tsv");
    }

    #[test]
    fn refuses_paths_hidden_files_and_unknown_formats() {
        ["../x.csv", "a/b.csv", r"C:\x.csv", ".env", "", "x.exe"]
            .iter()
            .for_each(|name| assert!(named(name, None).is_err(), "{name}"));
        assert!(named("x", Some("ods")).unwrap_err().contains("csv"));
        assert_eq!(named("report", Some("xlsx")).unwrap(), "report.xlsx");
    }
}
