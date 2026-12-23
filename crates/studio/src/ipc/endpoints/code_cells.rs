use serde_json::{json, Value};

use sera_desktop_core::{
    code::{rename, statements, Grammar},
    Dataset,
};

use super::code::dialect;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    notebook::identifier,
    studio::dataset,
    Studio,
};

struct Piece {
    part: &'static str,
    script: Option<String>,
    title: String,
    lines: Vec<String>,
    steps: usize,
    missed: usize,
}

impl Piece {
    fn new(part: &'static str, title: String, lines: Vec<String>, steps: usize) -> Self {
        Self {
            part,
            script: None,
            title,
            lines,
            steps,
            missed: 0,
        }
    }

    fn code(&self, grammar: &Grammar, variable: &str) -> String {
        let head = match self.part {
            "read" | "all" => Vec::new(),
            _ => vec![grammar.import.to_owned(), String::new()],
        };
        let text = [head, self.lines.clone()].concat().join("\n");
        match variable {
            "df" => text,
            _ => rename(&text, "df", variable),
        }
    }

    fn json(&self, grammar: &Grammar, variable: &str) -> Value {
        json!({
            "part": self.part,
            "script": self.script,
            "title": self.title,
            "code": self.code(grammar, variable),
            "steps": self.steps,
            "missed": self.missed,
        })
    }
}

fn read(dataset: &Dataset, grammar: &Grammar) -> Piece {
    let (extra, line) = grammar.read(&dataset.path, dataset.section.as_deref());
    let imports: Vec<String> = [Some(grammar.import), extra]
        .into_iter()
        .flatten()
        .map(str::to_owned)
        .collect();
    let lines = [imports, vec![String::new(), line]].concat();
    Piece::new("read", format!("Read {}", dataset.name()), lines, 1)
}

fn scripts(dataset: &Dataset, grammar: &Grammar) -> Vec<Piece> {
    dataset
        .scripts
        .iter()
        .filter(|script| script.enabled)
        .map(|script| {
            let (lines, missed) = grammar.script(&dataset.source, &script.code);
            Piece {
                script: Some(script.name.clone()),
                missed,
                ..Piece::new(
                    "script",
                    format!("Script {}", script.name),
                    lines,
                    statements(&script.code).len(),
                )
            }
        })
        .collect()
}

fn processes(dataset: &Dataset, grammar: &Grammar) -> Piece {
    let lines = grammar.processes(&dataset.scripted, &dataset.processes);
    let steps = dataset.processes.iter().filter(|p| p.enabled).count();
    Piece::new(
        "processes",
        "Filters and processes".to_owned(),
        lines,
        steps,
    )
}

fn all(pieces: &[Piece]) -> Piece {
    let lines = pieces
        .iter()
        .filter(|piece| !piece.lines.is_empty())
        .map(|piece| piece.lines.join("\n"))
        .collect::<Vec<_>>()
        .join("\n\n");
    Piece {
        missed: pieces.iter().map(|piece| piece.missed).sum(),
        ..Piece::new(
            "all",
            "Everything in one cell".to_owned(),
            vec![lines],
            pieces.iter().map(|piece| piece.steps).sum(),
        )
    }
}

fn cells(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let dialect = dialect(args)?;
    let variable: String = arg(args, "variable").unwrap_or_else(|_| "df".to_owned());
    if !identifier(&variable) {
        return Err(Fault::new(format!("{variable} is not a Python name")));
    }
    let grammar = dialect.grammar();
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let mut pieces = vec![read(dataset, grammar)];
    pieces.extend(scripts(dataset, grammar));
    pieces.push(processes(dataset, grammar));
    let whole = all(&pieces);
    pieces.push(whole);
    Ok(json!({
        "dataset": dataset.name(),
        "variable": variable,
        "dialect": dialect.id(),
        "cells": pieces.iter().map(|piece| piece.json(grammar, &variable)).collect::<Vec<_>>(),
    }))
}

inventory::submit! { Endpoint("code.cells", cells) }
inventory::submit! { Grant("code.cells", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn turns_scripts_and_processes_into_cells_on_a_variable() {
        let dir = std::env::temp_dir().join(format!("sera-code-cells-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        std::fs::write(&path, "region,sales\nNorth,3\nSouth,5\n").unwrap();
        let studio = Studio::default();
        let id =
            dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();
        let steps = json!([{ "name": "Tidy", "code": "table.lower(\"region\");\nlet n = table.rows;\ntable.add(\"twice\", |row| row.sales * 2);" }]);
        dispatch(
            &studio,
            "scripts.set",
            &json!({ "id": id, "pipeline": { "steps": steps } }),
        )
        .unwrap();
        let step = json!({ "action": "keep_where", "enabled": true, "column": "sales", "operator": "gt", "value": "4", "targets": [], "rows": [] });
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [step] }),
        )
        .unwrap();
        let found = dispatch(
            &studio,
            "code.cells",
            &json!({ "id": id, "dialect": "pandas", "variable": "sales" }),
        )
        .unwrap();
        let cells = found["cells"].as_array().unwrap();
        let parts: Vec<_> = cells.iter().map(|c| c["part"].as_str().unwrap()).collect();
        assert_eq!(parts, ["read", "script", "processes", "all"]);
        let code = |at: usize| cells[at]["code"].as_str().unwrap().to_owned();
        assert!(code(0).starts_with("import pandas as pd\n\nsales = pd.read_csv("));
        assert!(code(1).contains(r#"sales["region"] = sales["region"].str.lower()"#));
        assert!(code(1).contains("# let n = table.rows"));
        assert!(code(1).contains(r#"sales["twice"] = (sales["sales"] * 2)"#));
        assert_eq!(cells[1]["missed"], json!(1));
        assert_eq!(cells[1]["script"], json!("Tidy"));
        assert!(code(2).contains("keep = pd.Series(True, index=sales.index)"));
        assert!(code(3).contains("sales = sales[keep]") && code(3).contains("read_csv"));
        assert!(dispatch(
            &studio,
            "code.cells",
            &json!({ "id": id, "dialect": "polars", "variable": "2x" })
        )
        .is_err());
        let polars = dispatch(
            &studio,
            "code.cells",
            &json!({ "id": id, "dialect": "polars" }),
        )
        .unwrap();
        assert!(polars["cells"][1]["code"]
            .as_str()
            .unwrap()
            .contains("df = df.with_columns(pl.col(\"region\").str.to_lowercase())"));
    }
}
