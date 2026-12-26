use std::{collections::HashMap, time::Instant};

use serde_json::{json, Value};

use sera_desktop_core::{
    pivot::{self, Pivot, Spec},
    shape::{Aggregate, Grain},
    sink, Cell, Fingerprint, Table, TableBuilder,
};

use super::combine::written;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const KEY: &str = "pivots";
const DISTINCT: usize = 200;

fn spec(args: &Value) -> Result<Spec, Fault> {
    serde_json::from_value(args["spec"].clone()).map_err(|e| Fault::new(format!("pivot: {e}")))
}

fn table(studio: &Studio, args: &Value) -> Result<(std::sync::Arc<Table>, String), Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;

    Ok((dataset.table.clone(), dataset.name()))
}

fn catalog(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let aggregates: Vec<Value> = Aggregate::all()
        .iter()
        .map(|a| json!({ "id": a.id(), "title": a.title() }))
        .collect();

    let shows: Vec<Value> = pivot::shows()
        .map(|s| json!({ "id": s.id(), "title": s.title() }))
        .collect();

    let grains: Vec<Value> = Grain::all()
        .iter()
        .map(|g| json!({ "id": g.id(), "title": g.title() }))
        .collect();

    Ok(json!({ "aggregates": aggregates, "shows": shows, "grains": grains }))
}

fn computed(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = spec(args)?;
    let (table, _) = table(studio, args)?;

    let started = Instant::now();
    let pivot = pivot::compute(&table, &asked).map_err(Fault::new)?;
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;

    let mut answer = json!(pivot);
    answer["elapsed"] = json!(elapsed);

    Ok(answer)
}

fn values(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "column")?;
    let (table, _) = table(studio, args)?;

    let column = table
        .column(&name)
        .ok_or_else(|| Fault::new(format!("no column named {name}")))?;

    let mut counts: HashMap<String, usize> = HashMap::new();

    (0..column.len())
        .map(|row| column.cell(row))
        .filter(|cell| *cell != Cell::Empty)
        .for_each(|cell| *counts.entry(cell.to_string()).or_default() += 1);

    let mut all: Vec<(String, usize)> = counts.into_iter().collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all.truncate(DISTINCT);

    Ok(json!({ "values": all.iter().map(|(v, n)| json!([v, n])).collect::<Vec<_>>() }))
}

fn drill(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = spec(args)?;
    let row: Vec<u32> = arg(args, "row")?;
    let column: Vec<u32> = arg(args, "column")?;
    let labels: Vec<String> = arg(args, "labels")?;
    let (table, name) = table(studio, args)?;

    let rows = pivot::matching(&table, &asked, &row, &column).map_err(Fault::new)?;
    let every: Vec<usize> = (0..table.shape().1).collect();
    let picked = table.select(Some(&rows), &every);

    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    let title = [vec![stem.to_owned()], labels].concat().join(" ");
    let stamp = Fingerprint::of(&(&title, &rows)).to_string();

    let opened = written(studio, &title, &stamp, &picked)?;

    Ok(json!({ "dataset": opened, "rows": rows.len() }))
}

fn code(_: &Studio, args: &Value) -> Result<Value, Fault> {
    Ok(json!({ "code": pivot::pandas(&spec(args)?) }))
}

fn sheet(pivot: &Pivot, spec: &Spec) -> Table {
    let row_names = spec.rows.iter().map(|f| f.column.clone());

    let value_names = pivot.columns.iter().flat_map(|column| {
        let head = match column.labels.is_empty() {
            true => "Total".to_owned(),
            false => column.labels.join(" "),
        };

        pivot
            .values
            .iter()
            .map(move |value| format!("{head} · {value}"))
    });

    let names: Vec<String> = row_names.chain(value_names).collect();
    let mut builder = TableBuilder::new(names);

    for (header, line) in pivot.rows.iter().zip(&pivot.cells) {
        let labels = (0..spec.rows.len()).map(|at| {
            header.labels.get(at).cloned().unwrap_or_else(|| {
                if at == header.level {
                    "Total".into()
                } else {
                    String::new()
                }
            })
        });

        let numbers = line
            .iter()
            .map(|cell| cell.map_or(String::new(), |n| n.to_string()));

        builder.push_row(labels.chain(numbers));
    }

    builder.finish()
}

fn export(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = spec(args)?;
    let path: std::path::PathBuf = arg(args, "path")?;
    let (table, _) = table(studio, args)?;

    let pivot = pivot::compute(&table, &asked).map_err(Fault::new)?;
    let workbook = sink::find("xlsx").ok_or_else(|| Fault::new("no Excel writer"))?;

    let bytes = workbook
        .bytes(&sheet(&pivot, &asked))
        .map_err(|e| Fault::new(e.to_string()))?;

    std::fs::write(&path, bytes).map_err(|e| Fault::new(e.to_string()))?;

    Ok(json!({ "path": path, "rows": pivot.rows.len() }))
}

fn keyed(studio: &Studio, args: &Value) -> Result<String, Fault> {
    let session = studio.session();

    Ok(dataset(&session, arg(args, "id")?)?.key())
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let key = keyed(studio, args)?;
    let saved = studio
        .settings
        .get(KEY)
        .and_then(|all| all.get(&key).cloned());

    Ok(json!({ "spec": saved }))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = spec(args)?;
    let key = keyed(studio, args)?;
    let mut all = studio.settings.get(KEY).unwrap_or_else(|| json!({}));

    if let Some(map) = all.as_object_mut() {
        map.insert(key, json!(asked));
    }

    studio.settings.set(KEY, all)?;

    Ok(json!({ "spec": asked }))
}

inventory::submit! { Endpoint("pivot.catalog", catalog) }

inventory::submit! { Endpoint("pivot.compute", computed) }

inventory::submit! { Endpoint("pivot.values", values) }

inventory::submit! { Endpoint("pivot.drill", drill) }

inventory::submit! { Endpoint("pivot.code", code) }

inventory::submit! { Endpoint("pivot.export", export) }

inventory::submit! { Endpoint("pivot.get", get) }

inventory::submit! { Endpoint("pivot.set", set) }

inventory::submit! { Grant("pivot.catalog", Role::Viewer) }

inventory::submit! { Grant("pivot.compute", Role::Viewer) }

inventory::submit! { Grant("pivot.values", Role::Viewer) }

inventory::submit! { Grant("pivot.code", Role::Viewer) }

inventory::submit! { Grant("pivot.get", Role::Viewer) }

inventory::submit! { Grant("pivot.drill", Role::Editor) }

inventory::submit! { Grant("pivot.export", Role::Editor) }

inventory::submit! { Grant("pivot.set", Role::Editor) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn computes_drills_exports_and_remembers_a_pivot() {
        let dir = std::env::temp_dir().join(format!("sera-pivot-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("config")).unwrap();

        let path = dir.join("sales.csv");
        let rows: Vec<String> = (0..730)
            .map(|i| {
                let day = format!("2024-{:02}-{:02}", i % 12 + 1, i % 28 + 1);
                format!("{day},{},{}", ["North", "South"][i % 2], i % 10)
            })
            .collect();

        std::fs::write(&path, format!("day,region,sales\n{}\n", rows.join("\n"))).unwrap();

        let studio = Studio::default();
        studio
            .settings
            .attach(&dir.join("config").join("settings.json"));

        let call = |name: &str, args: Value| dispatch(&studio, name, &args).unwrap();
        let opened = call("datasets.open", json!({ "path": path }));
        let id = opened["id"].clone();

        let asked = json!({
            "rows": [{ "column": "region" }],
            "columns": [{ "column": "day", "grain": "quarter" }],
            "values": [{ "column": "sales", "aggregate": "sum" }],
        });

        let pivot = call("pivot.compute", json!({ "id": id, "spec": asked }));
        let total: i64 = (0..730).map(|i| (i % 10) as i64).sum();

        assert_eq!(pivot["rows"].as_array().unwrap().len(), 3);
        assert_eq!(pivot["columns"].as_array().unwrap().len(), 5);
        assert_eq!(pivot["cells"][2][4], json!(total as f64));

        let north = &pivot["rows"][0];
        let first = &pivot["columns"][0];

        let drilled = call(
            "pivot.drill",
            json!({
                "id": id,
                "spec": asked,
                "row": north["codes"],
                "column": first["codes"],
                "labels": ["North", "Q1 2024"],
            }),
        );

        let expected = (0..730).filter(|i| i % 2 == 0 && i % 12 < 3).count();
        assert_eq!(drilled["rows"], expected);

        let workbook = dir.join("pivot.xlsx");
        let exported = call(
            "pivot.export",
            json!({ "id": id, "spec": asked, "path": workbook }),
        );

        assert_eq!(exported["rows"], 3);
        assert!(std::fs::metadata(&workbook).unwrap().len() > 0);

        call("pivot.set", json!({ "id": id, "spec": asked }));
        let saved = call("pivot.get", json!({ "id": id }));

        assert_eq!(saved["spec"]["rows"][0]["column"], "region");

        let code = call("pivot.code", json!({ "spec": asked }));
        assert!(code["code"].as_str().unwrap().contains("pd.pivot_table("));

        std::fs::remove_dir_all(dir).ok();
    }
}
