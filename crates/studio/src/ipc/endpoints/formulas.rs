use serde_json::{json, Value};

use sera_desktop_core::{
    formula::{self, Formula, Language},
    process,
};

use super::cell;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const GROUPS: [&str; 4] = ["Numbers", "Text", "Dates", "Logic"];
const SAMPLE: usize = 200;
const SHOWN: usize = 8;

fn functions(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut all: Vec<&formula::Function> = formula::functions().collect();
    all.sort_by_key(|f| {
        (
            GROUPS
                .iter()
                .position(|g| *g == f.group())
                .unwrap_or(GROUPS.len()),
            f.name(),
        )
    });
    Ok(json!({
        "groups": GROUPS,
        "functions": all.iter().map(|f| json!({
            "name": f.name(),
            "group": f.group(),
            "signature": f.signature(),
            "summary": f.summary(),
            "example": f.example(),
        })).collect::<Vec<_>>(),
    }))
}

fn shown(value: &formula::Value) -> Value {
    match value {
        formula::Value::Null => Value::Null,
        formula::Value::Number(n) => json!(n),
        formula::Value::Bool(flag) => json!(flag),
        other => json!(other.text().map(|t| t.into_owned())),
    }
}

fn faulted(fault: formula::Fault) -> Value {
    let (start, end) = fault.span();
    json!({ "fault": { "message": fault.message(), "start": start, "end": end } })
}

fn preview(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let expression: String = arg(args, "expression")?;
    let index: Option<usize> = arg(args, "index").ok().flatten();
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let before = &dataset.processes[..index.unwrap_or(usize::MAX).min(dataset.processes.len())];
    let (rows, width) = dataset.scripted.shape();
    let sample: Vec<u32> = (0..rows.min(SAMPLE) as u32).collect();
    let every: Vec<usize> = (0..width).collect();
    let head = dataset.scripted.select(Some(&sample), &every);
    let derived = process::derive(&head, before).table;
    let table = derived.as_ref().unwrap_or(&head);
    let formula = match Formula::parse(&expression) {
        Ok(formula) => formula,
        Err(fault) => return Ok(faulted(fault)),
    };
    let values = match formula.values(table, 0..SHOWN) {
        Ok(values) => values,
        Err(fault) => return Ok(faulted(fault)),
    };
    let columns = formula.columns();
    Ok(json!({
        "type": formula.kind(table).label(),
        "columns": columns,
        "rows": values.iter().enumerate().map(|(row, value)| json!({
            "inputs": columns.iter().map(|name| table.column(name).map_or(Value::Null, |c| cell(c.cell(row)))).collect::<Vec<_>>(),
            "value": shown(value),
        })).collect::<Vec<_>>(),
        "code": Language::ALL.iter().map(|language| (language.id().to_owned(), json!(formula.code(*language)))).collect::<serde_json::Map<_, _>>(),
    }))
}

inventory::submit! { Endpoint("formulas.functions", functions) }
inventory::submit! { Endpoint("formulas.preview", preview) }
inventory::submit! { Grant("formulas.functions", Role::Viewer) }
inventory::submit! { Grant("formulas.preview", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn previews_a_formula_on_the_first_rows_and_after_earlier_formulas() {
        let dir = std::env::temp_dir().join(format!("sera-formulas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        let rows: Vec<String> = (0..730)
            .map(|i| {
                format!(
                    "2024-01-{:02},{},{},{}",
                    i % 28 + 1,
                    ["North", "South"][i % 2],
                    100 + i,
                    40 + i % 7
                )
            })
            .collect();
        std::fs::write(
            &path,
            format!("day,region,revenue,cost\n{}\n", rows.join("\n")),
        )
        .unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let id = opened["id"].clone();
        let listed = dispatch(&studio, "formulas.functions", &Value::Null).unwrap();
        assert!(listed["functions"].as_array().unwrap().len() >= 30);
        assert_eq!(listed["functions"][0]["group"], "Numbers");
        let step = json!({ "action": "formula", "enabled": true, "column": "margin", "value": "revenue - cost" });
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [step] }),
        )
        .unwrap();
        let shown = dispatch(
            &studio,
            "formulas.preview",
            &json!({ "id": id, "expression": "if(margin > 62, \"high\", \"low\")" }),
        )
        .unwrap();
        assert_eq!(shown["type"], "text");
        assert_eq!(shown["columns"], json!(["margin"]));
        assert_eq!(
            shown["rows"][0],
            json!({ "inputs": [60.0], "value": "low" })
        );
        assert_eq!(shown["rows"].as_array().unwrap().len(), 8);
        assert!(shown["code"]["pandas"]
            .as_str()
            .unwrap()
            .starts_with("np.where("));
        let before = dispatch(
            &studio,
            "formulas.preview",
            &json!({ "id": id, "expression": "margin * 2", "index": 0 }),
        )
        .unwrap();
        assert_eq!(before["fault"]["message"], "no column named margin");
        let broken = dispatch(
            &studio,
            "formulas.preview",
            &json!({ "id": id, "expression": "revenue +" }),
        )
        .unwrap();
        assert_eq!(
            broken["fault"],
            json!({ "message": "the formula ends too early", "start": 9, "end": 9 })
        );
        let state = dispatch(&studio, "processes.get", &json!({ "id": id })).unwrap();
        assert_eq!(
            state["columns"],
            json!(["day", "region", "revenue", "cost", "margin"])
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
