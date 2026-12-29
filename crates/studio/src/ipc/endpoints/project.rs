use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use sera_desktop_core::{canvas, Dataset, DatasetId, Session};

use super::{
    processes::{decode, steps},
    scripts::{install, Pipeline},
    summary,
};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    project::{relative, resolve, search, Entry, Origin, Project, Tab, Tile, EXTENSION},
    samples, Studio,
};

fn folder(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

fn entry(studio: &Studio, base: &Path, dataset: &Dataset) -> Result<Entry, Fault> {
    let origin = samples::at(&dataset.path).map_or_else(
        || Origin::File(relative(base, &dataset.path)),
        |sample| Origin::Sample(sample.id().to_owned()),
    );
    let processes =
        serde_json::from_value(steps(dataset)).map_err(|e| Fault::new(e.to_string()))?;
    let options = studio.pipelines.get(dataset.id.0);
    Ok(Entry {
        origin,
        section: dataset.section.clone(),
        processes,
        pipeline: Pipeline::of(dataset, &options, |folder| relative(base, folder)),
        formats: dataset.looks.clone(),
        paints: dataset.paints.clone(),
    })
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut path: PathBuf = arg(args, "path")?;
    if path.extension().is_none() {
        path.set_extension(EXTENSION);
    }
    write(studio, &path, args)
}

fn pin(board: Vec<Tile>, to: impl Fn(usize) -> Option<usize>) -> Vec<Tile> {
    board
        .into_iter()
        .filter_map(|t| to(t.dataset).map(|dataset| Tile { dataset, ..t }))
        .collect()
}

fn remap(
    tabs: Vec<Tab>,
    tab: Option<usize>,
    to: impl Fn(usize) -> Option<usize>,
) -> (Vec<Tab>, Option<usize>) {
    let kept: Vec<(usize, Tab)> = tabs
        .into_iter()
        .enumerate()
        .filter_map(|(i, t)| to(t.dataset).map(|dataset| (i, Tab { dataset, ..t })))
        .collect();
    let tab = tab.and_then(|wanted| kept.iter().position(|(i, _)| *i == wanted));
    (kept.into_iter().map(|(_, t)| t).collect(), tab)
}

pub fn compose(studio: &Studio, base: &Path, args: &Value) -> Result<Project, Fault> {
    let active: Option<usize> = arg(args, "active").ok();
    let session = studio.session();
    let datasets = session.datasets();
    let entries = datasets
        .iter()
        .map(|dataset| entry(studio, base, dataset))
        .collect::<Result<Vec<_>, _>>()?;
    let index = |id: usize| datasets.iter().position(|d| d.id.0 == id);
    let active = active.and_then(index);
    let chart = args.get("chart").cloned().unwrap_or(Value::Null);
    let (tabs, tab) = remap(
        arg(args, "tabs").unwrap_or_default(),
        arg(args, "tab").ok().flatten(),
        index,
    );
    Ok(Project::new(entries, active, chart)
        .with_tabs(tabs, tab)
        .with_themes(arg(args, "themes").unwrap_or_default())
        .with_board(pin(arg(args, "board").unwrap_or_default(), index))
        .with_canvas(canvas::remap(
            arg(args, "canvas").unwrap_or_default(),
            index,
        ))
        .with_filters(arg(args, "filters").unwrap_or_default()))
}

pub fn write(studio: &Studio, path: &Path, args: &Value) -> Result<Value, Fault> {
    let project = compose(studio, folder(path), args)?;
    path.parent().map(std::fs::create_dir_all).transpose()?;
    std::fs::write(path, project.text())?;
    Ok(json!({ "path": path, "datasets": project.datasets.len() }))
}

pub fn locate(base: &Path, origin: &Origin) -> Result<PathBuf, Fault> {
    match origin {
        Origin::File(stored) => Ok(resolve(base, stored)),
        Origin::Sample(id) => samples::find(id)
            .ok_or_else(|| Fault::new(format!("no sample named {id}")))?
            .materialize()
            .map_err(Fault::from),
    }
}

fn load(
    studio: &Studio,
    session: &mut Session,
    base: &Path,
    path: &Path,
    entry: &Entry,
) -> Result<DatasetId, Fault> {
    let id = session.open_section(path, entry.section.as_deref())?;
    let processes =
        decode(serde_json::to_value(&entry.processes).map_err(|e| Fault::new(e.to_string()))?)?;
    if let Some(dataset) = session.dataset_mut(id) {
        install(dataset, studio, &entry.pipeline, |folder| {
            resolve(base, folder)
        });
        dataset.process(processes);
        super::formats::adopt(dataset, entry.formats.clone());
        super::paints::adopt(dataset, entry.paints.clone());
    }
    Ok(id)
}

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    reopen(studio, &arg::<PathBuf>(args, "path")?)
}

pub fn reopen(studio: &Studio, path: &Path) -> Result<Value, Fault> {
    let project = Project::parse(&std::fs::read_to_string(path)?)?;
    let base = folder(path);
    let mut session = studio.session();
    let previous: Vec<DatasetId> = session.datasets().iter().map(|d| d.id).collect();
    previous.into_iter().for_each(|id| {
        session.close(id);
    });
    let mut opened = Vec::new();
    let mut missing = Vec::new();
    let mut relinked = Vec::new();
    for (index, entry) in project.datasets.iter().enumerate() {
        let expected = locate(base, &entry.origin);
        let found = expected.as_ref().ok().and_then(|file| match file.exists() {
            true => Some(file.clone()),
            false => file.file_name().and_then(|name| search(base, name)),
        });
        let loaded =
            found.map(|file| load(studio, &mut session, base, &file, entry).map(|id| (file, id)));
        match loaded {
            Some(Ok((file, id))) => {
                if expected.as_ref().is_ok_and(|e| *e != file) {
                    relinked.push(json!({ "from": expected.as_ref().ok(), "to": file }));
                }
                opened.push((index, id));
            }
            failed => missing.push(json!({
                "index": index,
                "path": expected.as_ref().ok(),
                "reason": match (failed, &expected) {
                    (_, Err(fault)) => fault.to_string(),
                    (Some(Err(fault)), _) => fault.to_string(),
                    _ => "not found".to_owned(),
                },
                "section": entry.section,
                "processes": entry.processes,
                "pipeline": entry.pipeline,
            })),
        }
    }
    let active = project
        .active
        .and_then(|index| opened.iter().find(|(i, _)| *i == index))
        .or(opened.first())
        .map(|(_, id)| id.0);
    let (tabs, tab) = remap(project.tabs, project.tab, |index| {
        opened.iter().find(|(i, _)| *i == index).map(|(_, id)| id.0)
    });
    Ok(json!({
        "path": path,
        "chart": project.chart,
        "active": active,
        "tabs": tabs,
        "tab": tab,
        "themes": project.themes,
        "board": pin(project.board, |index| {
            opened.iter().find(|(i, _)| *i == index).map(|(_, id)| id.0)
        }),
        "canvas": canvas::remap(project.canvas, |index| {
            opened.iter().find(|(i, _)| *i == index).map(|(_, id)| id.0)
        }),
        "filters": project.filters,
        "datasets": session.datasets().iter().map(summary).collect::<Vec<_>>(),
        "missing": missing,
        "relinked": relinked,
    }))
}

inventory::submit! { Endpoint("project.save", save) }
inventory::submit! { Endpoint("project.open", open) }
inventory::submit! { Trace("project.save", "project.save", Source::Result("/path")) }
inventory::submit! { Trace("project.open", "project.open", Source::Result("/path")) }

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
        let tabs = json!([
            { "dataset": sample["id"], "mode": "chart", "chart": chart },
            { "dataset": file["id"], "mode": "table", "chart": null },
            { "dataset": 999, "mode": "table" },
        ]);
        let board = json!([
            { "dataset": sample["id"], "chart": chart, "x": 0, "y": 0, "w": 6, "h": 5 },
            { "dataset": 999, "chart": chart, "x": 6, "y": 0, "w": 6, "h": 5 },
        ]);
        let themes = json!([{ "id": "house", "name": "House", "kind": "theme", "values": { "font": "Inter" } }]);
        let sampled = format!("dataset:{}", sample["id"]);
        let canvas = json!({
            "cards": [
                { "id": sampled, "kind": "dataset", "dataset": sample["id"], "x": 40.0, "y": 80.0 },
                { "id": "dataset:999", "kind": "dataset", "dataset": 999, "x": 0.0, "y": 0.0 },
                { "id": "note:1", "kind": "note", "x": 400.0, "y": 80.0, "text": "Check the north" }
            ],
            "view": { "x": -20.0, "y": 10.0, "k": 0.8 }
        });
        let saved = dispatch(
            &studio,
            "project.save",
            &json!({
                "path": dir.join("q3"),
                "active": sample["id"],
                "chart": chart,
                "tabs": tabs,
                "tab": 1,
                "themes": themes,
                "board": board,
                "canvas": canvas,
                "filters": [{ "column": "region", "values": ["North", "East"] }],
            }),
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
        assert_eq!(
            opened["filters"],
            json!([{ "column": "region", "values": ["North", "East"] }])
        );
        assert_eq!(opened["tab"], json!(1));
        assert_eq!(opened["themes"], themes);
        assert_eq!(
            opened["board"],
            json!([{ "dataset": datasets[1]["id"], "chart": chart, "x": 0, "y": 0, "w": 6, "h": 5 }])
        );
        let reopened = format!("dataset:{}", datasets[1]["id"]);
        assert_eq!(
            opened["canvas"],
            json!({
                "cards": [
                    { "id": reopened, "kind": "dataset", "dataset": datasets[1]["id"], "x": 40.0, "y": 80.0 },
                    { "id": "note:1", "kind": "note", "x": 400.0, "y": 80.0, "text": "Check the north" }
                ],
                "view": { "x": -20.0, "y": 10.0, "k": 0.8 }
            })
        );
        assert_eq!(
            opened["tabs"],
            json!([
                { "dataset": datasets[1]["id"], "mode": "chart", "chart": chart },
                { "dataset": datasets[0]["id"], "mode": "table", "chart": null },
            ])
        );

        let moved = dir.join("archive").join("tiny.csv");
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::rename(&csv, &moved).unwrap();
        let relinked =
            dispatch(&Studio::default(), "project.open", &json!({ "path": path })).unwrap();
        assert_eq!(relinked["relinked"][0]["to"], json!(moved));
        assert_eq!(relinked["datasets"][0]["processes"], json!(1));

        std::fs::remove_file(&moved).unwrap();
        let reopened =
            dispatch(&Studio::default(), "project.open", &json!({ "path": path })).unwrap();
        assert_eq!(reopened["datasets"].as_array().unwrap().len(), 1);
        assert_eq!(reopened["tabs"].as_array().unwrap().len(), 1);
        assert_eq!(reopened["tab"], Value::Null);
        assert_eq!(reopened["missing"][0]["index"], json!(0));
        assert_eq!(reopened["missing"][0]["reason"], json!("not found"));
        assert_eq!(
            reopened["missing"][0]["processes"][0]["action"],
            json!("keep_where")
        );
    }
}
