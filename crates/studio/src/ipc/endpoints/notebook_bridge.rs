use std::{path::Path, sync::Arc, time::Instant};

use serde_json::{json, Value};

use sera_desktop_core::{code, DatasetId, Fingerprint, Producer, Table};

use super::{
    notebooks::{name as title, path},
    scripts, summary,
};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    notebook::{self, bridge, interpreters},
    studio::dataset,
    Studio,
};

const LIBRARIES: [&str; 3] = ["", "pandas", "polars"];

fn variable(args: &Value) -> Result<String, Fault> {
    let name: String = arg(args, "name")?;
    match notebook::identifier(&name) {
        true => Ok(name),
        false => Err(Fault::new(format!("{name} is not a Python variable name"))),
    }
}

fn library(args: &Value) -> Result<&'static str, Fault> {
    let wanted = args["library"].as_str().unwrap_or_default();
    LIBRARIES
        .iter()
        .find(|known| **known == wanted)
        .copied()
        .ok_or_else(|| Fault::new(format!("{wanted} is not pandas or polars")))
}

struct Picked(Arc<Table>, Fingerprint, Value);

impl Picked {
    fn take(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let raw = args["raw"].as_bool().unwrap_or(false);
        let session = studio.session();
        let dataset = dataset(&session, arg(args, "id")?)?;
        Ok(match raw {
            true => Self(
                dataset.source.clone(),
                dataset.fingerprint,
                summary(dataset),
            ),
            false => Self(dataset.table.clone(), dataset.state, summary(dataset)),
        })
    }
}

fn send(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let name = variable(args)?;
    let library = library(args)?;
    let Picked(table, state, summary) = Picked::take(studio, args)?;
    let interpreter = interpreters::chosen(&studio.settings, &path, None);
    let kernel = studio.kernels.get(&path, &interpreter)?;
    let started = Instant::now();
    let reply = bridge::Parcel(&table, state).send(&kernel, &name, library)?;
    let (rows, columns) = table.shape();
    Ok(json!({
        "name": name,
        "notebook": title(&path),
        "library": reply["library"],
        "format": reply["format"],
        "table": reply["table"],
        "rows": rows,
        "columns": columns,
        "state": state.to_string(),
        "elapsed": started.elapsed().as_secs_f64(),
        "dataset": summary,
        "detail": format!("{} → {name}", summary["name"].as_str().unwrap_or_default()),
        "kernel": { "running": true, "interpreter": interpreter },
    }))
}

fn warm(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let library = library(args)?;
    let interpreter = interpreters::chosen(&studio.settings, &path, None);
    let kernel = studio.kernels.get(&path, &interpreter)?;
    let ready = notebook::lock(&kernel).warm(library)?;
    Ok(
        json!({ "ready": ready["ready"], "kernel": { "running": true, "interpreter": interpreter } }),
    )
}

fn rebuild(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name = variable(args)?;
    let wanted = match library(args)? {
        "" => "pandas",
        chosen => chosen,
    };
    let dialect =
        code::find(wanted).ok_or_else(|| Fault::new(format!("unknown dialect {wanted}")))?;
    let grammar = dialect.grammar();
    let raw = args["raw"].as_bool().unwrap_or(false);
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let (extra, read) = grammar.read(&dataset.path, dataset.section.as_deref());
    let steps = match raw {
        true => Vec::new(),
        false => grammar.processes(&dataset.scripted, &dataset.processes),
    };
    let rename = (name != "df").then(|| format!("{name} = df"));
    let head: Vec<&str> = [Some(grammar.import), extra]
        .into_iter()
        .flatten()
        .collect();
    let body: Vec<String> = [
        vec![head.join("\n"), read],
        steps,
        rename.into_iter().collect(),
    ]
    .concat();
    Ok(
        json!({ "code": body.join("\n"), "steps": dataset.processes.iter().filter(|p| p.enabled).count() }),
    )
}

fn produced(studio: &Studio, notebook: &Path, frame: &Value) -> Result<Value, Fault> {
    let name: String = arg(frame, "name")?;
    let file: std::path::PathBuf = arg(frame, "file")?;
    let (id, previous) = {
        let mut session = studio.session();
        let previous = session
            .datasets()
            .iter()
            .find(|d| {
                d.producer
                    .as_ref()
                    .is_some_and(|p| p.owner() == notebook && p.name() == name)
            })
            .map(|d| d.path.clone());
        let (id, _) = session.produce(&file, Producer(name, notebook.to_owned()))?;
        (id, previous)
    };
    previous
        .filter(|old| *old != file)
        .map(std::fs::remove_file);
    let scripts = studio
        .session()
        .dataset(id)
        .map(|d| d.scripts.clone())
        .unwrap_or_default();
    Ok(scripts::rerun(studio, id.0, scripts, false)?["dataset"].clone())
}

fn publish(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let Some(kernel) = studio.kernels.existing(&path) else {
        return Ok(json!({ "datasets": [], "retired": [] }));
    };
    let names: Option<Vec<String>> = arg(args, "names").ok().flatten();
    if names.as_ref().is_some_and(Vec::is_empty) {
        return Ok(json!({ "datasets": [], "retired": [] }));
    }
    let started = Instant::now();
    let dumped = bridge::dump(&kernel, &path, names.as_deref())?;
    let datasets = dumped["frames"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|frame| produced(studio, &path, frame))
        .collect::<Result<Vec<_>, _>>()?;
    let alive: Vec<String> = arg(&dumped, "alive").unwrap_or_default();
    let retired = studio.session().retire(&path, &alive);
    Ok(json!({
        "datasets": datasets,
        "retired": retired.iter().map(|id| id.0).collect::<Vec<_>>(),
        "elapsed": started.elapsed().as_secs_f64(),
    }))
}

fn retire(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let retired = studio.session().retire(&path, &[]);
    Ok(json!({ "retired": retired.iter().map(|id| id.0).collect::<Vec<_>>() }))
}

fn frames(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let session = studio.session();
    let made: Vec<Value> = session
        .datasets()
        .iter()
        .filter(|d| d.producer.as_ref().is_some_and(|p| p.owner() == path))
        .map(summary)
        .collect();
    Ok(json!({ "datasets": made }))
}

fn located(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let wanted: std::path::PathBuf = arg(args, "source")?;
    let section: Option<String> = arg(args, "section").ok().flatten();
    let session = studio.session();
    let found = session
        .datasets()
        .iter()
        .find(|d| d.producer.is_none() && d.path == wanted && d.section == section)
        .map(|d| d.id);
    Ok(json!({ "id": found.map(|DatasetId(id)| id) }))
}

inventory::submit! { Endpoint("notebooks.send", send) }
inventory::submit! { Endpoint("notebooks.rebuild", rebuild) }
inventory::submit! { Endpoint("notebooks.warm", warm) }
inventory::submit! { Endpoint("notebooks.publish", publish) }
inventory::submit! { Endpoint("notebooks.retire", retire) }
inventory::submit! { Endpoint("notebooks.frames", frames) }
inventory::submit! { Endpoint("notebooks.locate", located) }
inventory::submit! { Grant("notebooks.send", Role::Editor) }
inventory::submit! { Grant("notebooks.rebuild", Role::Viewer) }
inventory::submit! { Grant("notebooks.warm", Role::Editor) }
inventory::submit! { Grant("notebooks.publish", Role::Editor) }
inventory::submit! { Grant("notebooks.frames", Role::Viewer) }
inventory::submit! { Grant("notebooks.locate", Role::Viewer) }
inventory::submit! { Kind("notebook.send", "Sent a dataset to a notebook") }
inventory::submit! { Trace("notebooks.send", "notebook.send", Source::Result("/detail")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn a_filtered_dataset_round_trips_through_the_kernel() {
        let dir = std::env::temp_dir().join(format!("sera-bridge-round-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let csv = dir.join("sales.csv");
        let rows: String = (0..400)
            .map(|i| format!("{},{}\n", ["North", "South"][i % 2], i))
            .collect();
        std::fs::write(&csv, format!("region,sales\n{rows}")).unwrap();
        let book = dir.join("review.ipynb");
        let studio = Studio::default();
        dispatch(&studio, "notebooks.create", &json!({ "path": book })).unwrap();
        let id = dispatch(&studio, "datasets.open", &json!({ "path": csv })).unwrap()["id"].clone();
        let keep = json!({ "action": "keep_where", "enabled": true, "column": "region", "operator": "eq", "value": "North", "targets": [], "rows": [] });
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [keep] }),
        )
        .unwrap();
        let code = dispatch(
            &studio,
            "notebooks.rebuild",
            &json!({ "id": id, "name": "north", "library": "pandas" }),
        )
        .unwrap();
        let text = code["code"].as_str().unwrap();
        assert!(text.starts_with("import pandas as pd\ndf = pd.read_csv("));
        assert!(text.contains("== \"north\"") && text.ends_with("north = df"));
        assert!(dispatch(
            &studio,
            "notebooks.send",
            &json!({ "path": book, "id": id, "name": "a b" })
        )
        .is_err());
        let ready = dispatch(
            &studio,
            "notebooks.warm",
            &json!({ "path": book, "library": "pandas" }),
        );
        let Ok(ready) = ready else {
            return;
        };
        assert_eq!(ready["ready"], "pandas");
        let sent = dispatch(
            &studio,
            "notebooks.send",
            &json!({ "path": book, "id": id, "name": "north", "library": "pandas" }),
        )
        .unwrap();
        assert_eq!(
            (sent["rows"].as_u64(), sent["table"]["total"].as_u64()),
            (Some(200), Some(200))
        );
        assert_eq!(sent["detail"], "sales.csv → north");
        let raw = dispatch(
            &studio,
            "notebooks.send",
            &json!({ "path": book, "id": id, "name": "everything", "raw": true }),
        )
        .unwrap();
        assert_eq!(raw["rows"], 400);
        dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": book, "code": "top = north[north['sales'] >= 300]" }),
        )
        .unwrap();
        let back = dispatch(
            &studio,
            "notebooks.publish",
            &json!({ "path": book, "names": ["top"] }),
        )
        .unwrap();
        let made = &back["datasets"][0];
        assert_eq!(
            (made["name"].as_str(), made["rows"].as_u64()),
            (Some("top"), Some(50))
        );
        assert_eq!(made["producer"]["notebook"], "review.ipynb");
        let listed = dispatch(&studio, "datasets.list", &Value::Null).unwrap();
        assert_eq!(listed.as_array().map(Vec::len), Some(2));
        dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": book, "code": "top = top.head(5)" }),
        )
        .unwrap();
        let again = dispatch(
            &studio,
            "notebooks.publish",
            &json!({ "path": book, "names": ["top"] }),
        )
        .unwrap();
        assert_eq!(
            (
                again["datasets"][0]["id"].clone(),
                again["datasets"][0]["rows"].as_u64()
            ),
            (made["id"].clone(), Some(5))
        );
        dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": book, "code": "del top" }),
        )
        .unwrap();
        let gone = dispatch(&studio, "notebooks.publish", &json!({ "path": book })).unwrap();
        assert_eq!(gone["retired"], json!([made["id"]]));
        let found = dispatch(&studio, "notebooks.locate", &json!({ "source": csv })).unwrap();
        assert_eq!(found["id"], id);
        assert!(studio
            .journal
            .entries()
            .iter()
            .any(|e| e["kind"] == "notebook.send"));
        studio.kernels.stop(&book);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
