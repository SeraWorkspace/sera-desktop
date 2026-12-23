use std::{path::Path, sync::Arc};

use serde_json::{json, Value};

use sera_desktop_core::{
    process,
    repro::{Drift, Snapshot},
    script::{self, Limits},
    Table,
};

use super::{processes, scripts::Pipeline};
use crate::{
    captures::{Capture, Captures},
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

fn shown(capture: &Capture) -> Value {
    json!({
        "id": capture.id,
        "number": capture.number,
        "name": capture.name,
        "label": capture.label(),
        "taken": capture.taken,
        "rows": capture.rows,
        "columns": capture.columns,
        "data": capture.data,
        "result": capture.result,
        "environment": capture.environment,
        "scripts": capture.pipeline.scripts().iter().filter(|s| s.enabled).count(),
        "processes": processes::decode(capture.processes.clone()).map_or(0, |all| all.iter().filter(|p| p.enabled).count()),
        "pipeline": capture.pipeline,
        "steps": capture.processes,
    })
}

fn drift(drift: &Drift) -> Value {
    match drift {
        Drift::Data { before, after } | Drift::Result { before, after } => {
            json!({ "kind": drift.kind(), "before": before, "after": after })
        }
        Drift::Shape { before, after } => json!({
            "kind": drift.kind(),
            "before": { "rows": before.0, "columns": before.1 },
            "after": { "rows": after.0, "columns": after.1 },
        }),
        Drift::Component {
            name,
            before,
            after,
        } => json!({ "kind": drift.kind(), "name": name, "before": before, "after": after }),
    }
}

fn plain(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

struct Replayed {
    snapshot: Snapshot,
    faults: Vec<String>,
}

fn replay(
    source: &Table,
    tables: Vec<(String, Arc<Table>)>,
    capture: &Capture,
) -> Result<Replayed, Fault> {
    let outcome = script::run_with(
        source,
        &capture.pipeline.scripts(),
        Limits::default(),
        tables,
    );
    let scripted = outcome.table.as_ref().unwrap_or(source);
    let processed = process::apply(scripted, &processes::decode(capture.processes.clone())?);
    let result = processed.table.as_ref().unwrap_or(scripted);
    let faults = outcome
        .faults
        .iter()
        .map(|f| f.message.clone())
        .chain(processed.faults.into_iter().map(|(_, fault)| fault))
        .collect();
    Ok(Replayed {
        snapshot: Snapshot::take(source, result),
        faults,
    })
}

fn key(studio: &Studio, args: &Value) -> Result<String, Fault> {
    Ok(dataset(&studio.session(), arg(args, "id")?)?.key())
}

fn list(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let key = key(studio, args)?;
    let all = Captures::new(&studio.settings).list(&key);
    Ok(json!(all.iter().rev().map(shown).collect::<Vec<_>>()))
}

fn take(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let name: String = arg(args, "name").ok().flatten().unwrap_or_default();
    let (key, capture, label) = {
        let session = studio.session();
        let open = dataset(&session, id)?;
        let capture = Capture {
            name,
            pipeline: Pipeline::of(open, &studio.pipelines.get(id), plain),
            processes: processes::steps(open),
            ..Capture::default()
        }
        .recorded(&Snapshot::take(&open.source, &open.table));
        (open.key(), capture, open.name())
    };
    let kept = Captures::new(&studio.settings).keep(&key, capture)?;
    Ok(json!({ "capture": shown(&kept), "name": format!("{label} {}", kept.label()) }))
}

fn compare(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let wanted: String = arg(args, "capture")?;
    let (key, source, tables) = {
        let session = studio.session();
        let open = dataset(&session, id)?;
        let tables = session
            .datasets()
            .iter()
            .filter(|d| d.id.0 != id)
            .map(|d| (d.name(), d.table.clone()))
            .collect();
        (open.key(), open.source.clone(), tables)
    };
    let capture = Captures::new(&studio.settings).find(&key, &wanted)?;
    let replayed = replay(&source, tables, &capture)?;
    let drifts = capture.snapshot().drifts(&replayed.snapshot);
    Ok(json!({
        "capture": shown(&capture),
        "same": drifts.is_empty() && replayed.faults.is_empty(),
        "drifts": drifts.iter().map(drift).collect::<Vec<_>>(),
        "faults": replayed.faults,
        "rows": replayed.snapshot.shape.0,
        "columns": replayed.snapshot.shape.1,
        "environment": replayed.snapshot.environment,
    }))
}

fn remove(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let wanted: String = arg(args, "capture")?;
    let key = key(studio, args)?;
    let gone = Captures::new(&studio.settings).remove(&key, &wanted)?;
    Ok(json!({ "capture": shown(&gone), "name": gone.label() }))
}

inventory::submit! { Endpoint("captures.list", list) }
inventory::submit! { Endpoint("captures.take", take) }
inventory::submit! { Endpoint("captures.compare", compare) }
inventory::submit! { Endpoint("captures.remove", remove) }
inventory::submit! { Grant("captures.list", Role::Viewer) }
inventory::submit! { Grant("captures.compare", Role::Viewer) }
inventory::submit! { Grant("captures.take", Role::Editor) }
inventory::submit! { Kind("dataset.capture", "Recorded a reproducible run") }
inventory::submit! { Kind("dataset.uncapture", "Removed a run record") }
inventory::submit! { Trace("captures.take", "dataset.capture", Source::Result("/name")) }
inventory::submit! { Trace("captures.remove", "dataset.uncapture", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn records_and_replays_a_run_then_names_what_drifted() {
        let dir = std::env::temp_dir().join(format!("sera-captures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let path = dir.join("sales.csv");
        std::fs::write(&path, "city,n\nParis,3\nLyon,5\nNice,1\n").unwrap();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let id = opened["id"].clone();
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [{ "action": "keep_where", "enabled": true, "column": "n", "operator": "gt", "value": "2" }] }),
        )
        .unwrap();
        let taken = dispatch(
            &studio,
            "captures.take",
            &json!({ "id": id, "name": "baseline" }),
        )
        .unwrap();
        assert_eq!(taken["capture"]["label"], json!("run 1 · baseline"));
        assert_eq!(taken["capture"]["processes"], json!(1));
        let capture = taken["capture"]["id"].clone();
        let same = dispatch(
            &studio,
            "captures.compare",
            &json!({ "id": id, "capture": capture }),
        )
        .unwrap();
        assert_eq!(same["same"], json!(true), "{same}");
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [] }),
        )
        .unwrap();
        let still = dispatch(
            &studio,
            "captures.compare",
            &json!({ "id": id, "capture": capture }),
        )
        .unwrap();
        assert_eq!(
            still["same"],
            json!(true),
            "the record keeps its own steps: {still}"
        );
        std::fs::write(&path, "city,n\nParis,3\nLyon,5\nNice,19\n").unwrap();
        dispatch(&studio, "datasets.reload", &json!({ "id": id })).unwrap();
        let drifted = dispatch(
            &studio,
            "captures.compare",
            &json!({ "id": id, "capture": capture }),
        )
        .unwrap();
        let kinds: Vec<_> = drifted["drifts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["kind"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(kinds, ["data", "shape", "result"], "{drifted}");
        let list = dispatch(&studio, "captures.list", &json!({ "id": id })).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1);
        dispatch(
            &studio,
            "captures.remove",
            &json!({ "id": id, "capture": capture }),
        )
        .unwrap();
        let list = dispatch(&studio, "captures.list", &json!({ "id": id })).unwrap();
        assert!(list.as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
