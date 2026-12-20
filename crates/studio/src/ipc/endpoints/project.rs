use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use sera_desktop_core::{Dataset, DatasetId, Session};

use super::{
    processes::{decode, steps},
    summary,
};
use crate::{
    ipc::{arg, Endpoint, Fault},
    project::{relative, resolve, Entry, Origin, Project, EXTENSION},
    samples, Studio,
};

fn folder(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

fn entry(base: &Path, dataset: &Dataset) -> Result<Entry, Fault> {
    let origin = samples::at(&dataset.path).map_or_else(
        || Origin::File(relative(base, &dataset.path)),
        |sample| Origin::Sample(sample.id().to_owned()),
    );
    let processes =
        serde_json::from_value(steps(dataset)).map_err(|e| Fault::new(e.to_string()))?;
    Ok(Entry { origin, processes })
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut path: PathBuf = arg(args, "path")?;
    if path.extension().is_none() {
        path.set_extension(EXTENSION);
    }
    let active: Option<usize> = arg(args, "active").ok();
    let session = studio.session();
    let datasets = session.datasets();
    let entries = datasets
        .iter()
        .map(|dataset| entry(folder(&path), dataset))
        .collect::<Result<Vec<_>, _>>()?;
    let active = active.and_then(|id| datasets.iter().position(|d| d.id.0 == id));
    let chart = args.get("chart").cloned().unwrap_or(Value::Null);
    std::fs::write(&path, Project::new(entries, active, chart).text())?;
    Ok(json!({ "path": path, "datasets": datasets.len() }))
}

fn locate(base: &Path, origin: &Origin) -> Result<PathBuf, Fault> {
    match origin {
        Origin::File(stored) => Ok(resolve(base, stored)),
        Origin::Sample(id) => samples::find(id)
            .ok_or_else(|| Fault::new(format!("no sample named {id}")))?
            .materialize()
            .map_err(Fault::from),
    }
}

fn load(session: &mut Session, path: &Path, entry: &Entry) -> Result<DatasetId, Fault> {
    let id = session.open(path)?;
    let processes =
        decode(serde_json::to_value(&entry.processes).map_err(|e| Fault::new(e.to_string()))?)?;
    if let Some(dataset) = session.dataset_mut(id) {
        dataset.process(processes);
    }
    Ok(id)
}

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let project = Project::parse(&std::fs::read_to_string(&path)?)?;
    let base = folder(&path);
    let mut session = studio.session();
    let previous: Vec<DatasetId> = session.datasets().iter().map(|d| d.id).collect();
    previous.into_iter().for_each(|id| {
        session.close(id);
    });
    let mut opened = Vec::new();
    let mut missing = Vec::new();
    for (index, entry) in project.datasets.iter().enumerate() {
        let located = locate(base, &entry.origin);
        match located.and_then(|file| load(&mut session, &file, entry).map(|id| (file, id))) {
            Ok((_, id)) => opened.push((index, id)),
            Err(fault) => missing.push(json!({
                "index": index,
                "path": locate(base, &entry.origin).ok(),
                "reason": fault.to_string(),
            })),
        }
    }
    let active = project
        .active
        .and_then(|index| opened.iter().find(|(i, _)| *i == index))
        .or(opened.first())
        .map(|(_, id)| id.0);
    Ok(json!({
        "path": path,
        "chart": project.chart,
        "active": active,
        "datasets": session.datasets().iter().map(summary).collect::<Vec<_>>(),
        "missing": missing,
    }))
}

inventory::submit! { Endpoint("project.save", save) }
inventory::submit! { Endpoint("project.open", open) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn saves_and_reopens_datasets_processes_and_chart() {
        let dir = std::env::temp_dir().join(format!("sera-project-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let csv = dir.join("data").join("tiny.csv");
        std::fs::write(&csv, "city,sales\nParis,3\nLyon,5\nNice,1\n").unwrap();
        let studio = Studio::default();
        let file = dispatch(&studio, "datasets.open", &json!({ "path": csv })).unwrap();
        let sample = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": file["id"], "processes": [{ "action": "keep_where", "column": "sales", "operator": "gt", "value": "2" }] }),
        )
        .unwrap();
        let chart = json!({ "family": "bar", "bindings": { "labels": "city" }, "title": "Sales" });
        let saved = dispatch(
            &studio,
            "project.save",
            &json!({ "path": dir.join("q3"), "active": sample["id"], "chart": chart }),
        )
        .unwrap();
        let path = PathBuf::from(saved["path"].as_str().unwrap());
        assert_eq!(path.extension().unwrap(), "sera");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"file\": \"data/tiny.csv\""));
        assert!(text.contains("\"sample\": \"retail_sales\""));

        let fresh = Studio::default();
        let opened = dispatch(&fresh, "project.open", &json!({ "path": path })).unwrap();
        assert_eq!(opened["chart"], chart);
        assert_eq!(opened["missing"], json!([]));
        let datasets = opened["datasets"].as_array().unwrap();
        assert_eq!(datasets.len(), 2);
        assert_eq!(
            (
                datasets[0]["rows"].as_u64(),
                datasets[0]["processes"].as_u64()
            ),
            (Some(2), Some(1))
        );
        assert_eq!(opened["active"], datasets[1]["id"]);

        std::fs::remove_file(&csv).unwrap();
        let reopened =
            dispatch(&Studio::default(), "project.open", &json!({ "path": path })).unwrap();
        assert_eq!(reopened["datasets"].as_array().unwrap().len(), 1);
        assert_eq!(reopened["missing"][0]["index"], json!(0));
    }
}
