use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use sera_desktop_core::{
    plugin,
    script::{self, Limits, Output, Script, Seed},
    sink, Dataset, DatasetId, Fingerprint, Session, Table,
};

use super::summary;
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    pipelines::Options,
    Studio,
};

const KEY: &str = "pipelines";
const LIBRARY: &str = "scriptLibrary";
const GUEST: &str = "guest";
const EXAMPLE: &str =
    "table.rename(\"old name\", \"new name\");\ntable.drop_empty();\ntable.save(\"clean.csv\");\n";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Step {
    name: String,
    code: String,
    enabled: bool,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            name: String::new(),
            code: String::new(),
            enabled: true,
        }
    }
}

impl From<&Script> for Step {
    fn from(s: &Script) -> Self {
        Self {
            name: s.name.clone(),
            code: s.code.clone(),
            enabled: s.enabled,
        }
    }
}

impl From<Step> for Script {
    fn from(s: Step) -> Self {
        Self {
            name: s.name,
            code: s.code,
            enabled: s.enabled,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Pipeline {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
}

impl Pipeline {
    pub fn is_empty(&self) -> bool {
        *self == Pipeline::default()
    }

    pub fn of(dataset: &Dataset, options: &Options, folder: impl Fn(&Path) -> String) -> Self {
        Self {
            steps: dataset.scripts.iter().map(Step::from).collect(),
            folder: options.folder.as_deref().map(folder),
            manual: options.manual,
        }
    }

    pub fn scripts(&self) -> Vec<Script> {
        self.steps.iter().cloned().map(Script::from).collect()
    }

    pub fn options(&self, folder: impl Fn(&str) -> PathBuf) -> Options {
        Options {
            folder: self.folder.as_deref().map(folder),
            manual: self.manual,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
struct Kept {
    id: String,
    name: String,
    code: String,
    saved: u128,
}

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn opened(session: &mut Session, id: usize) -> Result<&mut Dataset, Fault> {
    session
        .dataset_mut(DatasetId(id))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))
}

fn plain(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn pipeline(studio: &Studio, dataset: &Dataset) -> Pipeline {
    Pipeline::of(dataset, &studio.pipelines.get(dataset.id.0), plain)
}

fn state(studio: &Studio, dataset: &Dataset, written: Vec<Value>) -> Value {
    let options = studio.pipelines.get(dataset.id.0);
    json!({
        "dataset": summary(dataset),
        "pipeline": pipeline(studio, dataset),
        "folder": options.folder_for(&dataset.path),
        "columns": dataset.scripted.names(),
        "faults": dataset.failures.iter().map(|f| json!({
            "index": f.index,
            "line": f.line,
            "column": f.column,
            "message": f.message,
        })).collect::<Vec<_>>(),
        "logs": dataset.logs.iter().map(|l| json!({ "index": l.index, "text": l.text })).collect::<Vec<_>>(),
        "hits": dataset.hits,
        "outputs": written,
    })
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn store(path: &Path, output: &Output) -> Result<(), Fault> {
    let bytes = output.sink.bytes(&output.table)?;
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    let staging = path.with_extension(format!("{}.tmp", output.sink.extension()));
    std::fs::write(&staging, bytes)?;
    std::fs::rename(&staging, path)?;
    Ok(())
}

fn emit(studio: &Studio, dataset: &Dataset, outputs: Vec<Output>) -> Vec<Value> {
    let folder = studio.pipelines.get(dataset.id.0).folder_for(&dataset.path);
    let actor = studio.actor();
    outputs
        .into_iter()
        .map(|output| {
            let path = folder.join(&output.name);
            let refused = match (actor.role.as_str(), same_file(&path, &dataset.path)) {
                (GUEST, _) => {
                    Some("outputs are written when the host runs the pipeline".to_owned())
                }
                (_, true) => Some("an output cannot replace the file it was read from".to_owned()),
                _ => None,
            };
            let error = refused.or_else(|| store(&path, &output).err().map(|e| e.to_string()));
            if error.is_none() {
                let _ = studio
                    .journal
                    .record(&actor, "scripts.output", &plain(&path));
            }
            json!({
                "name": output.name,
                "path": path,
                "rows": output.table.shape().0,
                "error": error,
            })
        })
        .collect()
}

fn remember(studio: &Studio, dataset: &Dataset) -> Result<(), Fault> {
    let mut all = studio.settings.get(KEY).unwrap_or_else(|| json!({}));
    let saved = pipeline(studio, dataset);
    let key = dataset.key();
    match saved.is_empty() {
        true => all.as_object_mut().map(|map| map.remove(&key)),
        false => all.as_object_mut().map(|map| map.insert(key, json!(saved))),
    };
    studio.settings.set(KEY, all)?;
    Ok(())
}

fn decode(value: Value) -> Result<Pipeline, Fault> {
    serde_json::from_value(value).map_err(|e| Fault::new(format!("pipeline: {e}")))
}

pub fn install(
    dataset: &mut Dataset,
    studio: &Studio,
    pipeline: &Pipeline,
    folder: impl Fn(&str) -> PathBuf,
) {
    studio.pipelines.set(dataset.id.0, pipeline.options(folder));
    dataset.run(pipeline.scripts(), Limits::default());
}

pub fn restore(studio: &Studio, session: &mut Session, id: DatasetId) -> Result<(), Fault> {
    let dataset = opened(session, id.0)?;
    let saved = studio
        .settings
        .get(KEY)
        .and_then(|all| all.get(dataset.key().as_str()).cloned());
    if let (true, Some(saved)) = (dataset.scripts.is_empty(), saved) {
        install(dataset, studio, &decode(saved)?, |folder| {
            PathBuf::from(folder)
        });
    }
    Ok(())
}

struct Inputs {
    source: Arc<Table>,
    seed: Seed,
    tables: Vec<(String, Arc<Table>)>,
    others: Vec<(String, Fingerprint)>,
}

impl Inputs {
    fn of(studio: &Studio, id: usize) -> Result<Self, Fault> {
        let mut session = studio.session();
        let (tables, others) = session
            .datasets()
            .iter()
            .filter(|d| d.id.0 != id)
            .map(|d| ((d.name(), d.table.clone()), (d.name(), d.state)))
            .unzip();
        let dataset = opened(&mut session, id)?;
        Ok(Self {
            source: Arc::clone(&dataset.source),
            seed: Seed::of(dataset.fingerprint),
            tables,
            others,
        })
    }
}

pub fn rerun(
    studio: &Studio,
    id: usize,
    scripts: Vec<Script>,
    write: bool,
) -> Result<Value, Fault> {
    let Inputs {
        source,
        seed,
        tables,
        others,
    } = Inputs::of(studio, id)?;
    let outcome = script::run_memo(
        &source,
        &scripts,
        Limits::default(),
        tables,
        &studio.memo,
        seed,
        &others,
    );
    let mut session = studio.session();
    let dataset = opened(&mut session, id)?;
    let outputs = match Arc::ptr_eq(&dataset.source, &source) {
        true => dataset.script(scripts, outcome),
        false => dataset.run(scripts, Limits::default()),
    };
    let written = match write {
        true => emit(studio, dataset, outputs),
        false => Vec::new(),
    };
    remember(studio, dataset)?;
    Ok(state(studio, dataset, written))
}

fn catalog(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut verbs: Vec<_> = script::verbs()
        .map(|v| json!({ "name": v.name(), "signature": v.signature(), "description": v.description() }))
        .chain(plugin::installed().into_iter().flat_map(|p| {
            p.manifest.transforms.iter().map(|t| {
                json!({ "name": t.function, "signature": t.title, "description": t.description, "plugin": p.manifest.name })
            })
        }))
        .collect();
    verbs.sort_by(|a, b| {
        (a["name"].as_str(), a["signature"].as_str())
            .cmp(&(b["name"].as_str(), b["signature"].as_str()))
    });
    Ok(json!({
        "verbs": verbs,
        "formats": sink::all()
            .map(|s| json!({ "extension": s.extension(), "title": s.title() }))
            .collect::<Vec<_>>(),
        "example": EXAMPLE,
    }))
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut session = studio.session();
    let dataset = opened(&mut session, arg(args, "id")?)?;
    Ok(state(studio, dataset, Vec::new()))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let pipeline = decode(arg(args, "pipeline")?)?;
    let guest = studio.actor().role == GUEST;
    let options = match guest {
        true => Options {
            manual: pipeline.manual,
            ..studio.pipelines.get(id)
        },
        false => pipeline.options(|folder| PathBuf::from(folder)),
    };
    studio.pipelines.set(id, options);
    rerun(studio, id, pipeline.scripts(), true)
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let scripts = {
        let mut session = studio.session();
        session.reload(DatasetId(id))?;
        opened(&mut session, id)?.scripts.clone()
    };
    rerun(studio, id, scripts, true)
}

fn fresh(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let scripts = opened(&mut studio.session(), id)?.scripts.clone();
    let inputs = Inputs::of(studio, id)?;
    studio.memo.forget(inputs.seed, &scripts, &inputs.others);
    run(studio, args)
}

pub fn reload(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    if studio.pipelines.get(id).manual || !studio.session().reload(DatasetId(id))? {
        return Ok(json!({ "changed": false }));
    }
    let (scripts, name) = {
        let mut session = studio.session();
        let dataset = opened(&mut session, id)?;
        (dataset.scripts.clone(), dataset.name())
    };
    let actor = studio.actor();
    studio.journal.record(&actor, "dataset.reload", &name)?;
    let mut state = rerun(studio, id, scripts, true)?;
    studio.live.changed(&actor, "dataset.reload");
    state["changed"] = json!(true);
    Ok(state)
}

fn library(studio: &Studio) -> Vec<Kept> {
    studio
        .settings
        .get(LIBRARY)
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn shelve(studio: &Studio, mut kept: Vec<Kept>) -> Result<Value, Fault> {
    kept.sort_by_key(|k| k.name.to_lowercase());
    studio.settings.set(LIBRARY, json!(kept))?;
    Ok(json!(kept))
}

fn listed(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!(library(studio)))
}

fn keep(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut wanted: Kept = arg(args, "script")?;
    wanted.name = wanted.name.trim().to_owned();
    if wanted.name.is_empty() {
        return Err(Fault::new("a library script needs a name"));
    }
    let mut kept = library(studio);
    kept.retain(|k| k.id != wanted.id);
    if wanted.id.is_empty() {
        wanted.id = Fingerprint::of(&(&wanted.name, &wanted.code, now())).to_string();
    }
    wanted.saved = now();
    let name = wanted.name.clone();
    kept.push(wanted);
    let list = shelve(studio, kept)?;
    Ok(json!({ "name": name, "library": list }))
}

fn forget(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let (gone, kept): (Vec<Kept>, Vec<Kept>) =
        library(studio).into_iter().partition(|k| k.id == id);
    let name = gone
        .first()
        .map(|k| k.name.clone())
        .ok_or_else(|| Fault::new("this script is not in the library"))?;
    let list = shelve(studio, kept)?;
    Ok(json!({ "name": name, "library": list }))
}

inventory::submit! { Endpoint("scripts.catalog", catalog) }
inventory::submit! { Endpoint("scripts.get", get) }
inventory::submit! { Endpoint("scripts.set", set) }
inventory::submit! { Endpoint("scripts.run", run) }
inventory::submit! { Endpoint("scripts.fresh", fresh) }
inventory::submit! { Endpoint("scripts.library", listed) }
inventory::submit! { Endpoint("scripts.keep", keep) }
inventory::submit! { Endpoint("scripts.forget", forget) }
inventory::submit! { Grant("scripts.get", Role::Viewer) }
inventory::submit! { Grant("scripts.set", Role::Editor) }
inventory::submit! { Grant("scripts.run", Role::Editor) }
inventory::submit! { Grant("scripts.fresh", Role::Editor) }
inventory::submit! { Trace("scripts.set", "scripts.change", Source::Result("/dataset/name")) }
inventory::submit! { Trace("scripts.run", "scripts.run", Source::Result("/dataset/name")) }
inventory::submit! { Trace("scripts.fresh", "scripts.run", Source::Result("/dataset/name")) }
inventory::submit! { Trace("scripts.keep", "scripts.library", Source::Result("/name")) }
inventory::submit! { Trace("scripts.forget", "scripts.library", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ipc::{dispatch, dispatch_as},
        journal::Actor,
    };

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sera-scripts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn open(studio: &Studio, path: &Path) -> Value {
        dispatch(studio, "datasets.open", &json!({ "path": path })).unwrap()
    }

    const CLEAN: &str =
        "table.rename(\"Sales\", \"sales\");\ntable.drop_empty();\ntable.save(\"clean.csv\");";

    fn steps(extra: &str) -> Value {
        json!([
            { "name": "Clean", "code": CLEAN },
            { "name": "Broken", "code": format!("let a = 1;\n{extra}") },
            { "name": "Big", "code": "table.keep_where(\"sales\", \">\", 4);" },
        ])
    }

    #[test]
    fn runs_a_pipeline_saves_outputs_and_restores_it_after_a_restart() {
        let dir = folder("run");
        let (data, settings) = (dir.join("shop.csv"), dir.join("settings.json"));
        std::fs::write(&data, "city,Sales\nparis,3\n,\nlyon,5\nnice,9\n").unwrap();
        let studio = Studio::default();
        studio.settings.attach(&settings);
        let id = open(&studio, &data)["id"].clone();
        let state = dispatch(
            &studio,
            "scripts.set",
            &json!({ "id": id, "pipeline": { "steps": steps("table.drop(\"nope\");") } }),
        )
        .unwrap();
        assert_eq!(state["dataset"]["rows"], json!(2));
        assert_eq!(state["dataset"]["sourceRows"], json!(2));
        assert_eq!(state["dataset"]["fileRows"], json!(4));
        assert_eq!(state["columns"], json!(["city", "sales"]));
        assert_eq!(state["faults"][0]["index"], json!(1));
        assert_eq!(state["faults"][0]["line"], json!(2));
        assert_eq!(state["outputs"][0]["rows"], json!(3));
        assert_eq!(
            std::fs::read_to_string(dir.join("clean.csv")).unwrap(),
            "city,sales\nparis,3\nlyon,5\nnice,9\n"
        );
        let processes = dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [{ "action": "keep_where", "column": "city", "operator": "eq", "value": "nice" }] }),
        )
        .unwrap();
        assert_eq!(processes["dataset"]["rows"], json!(1));
        let kinds: Vec<_> = studio
            .journal
            .entries()
            .iter()
            .map(|e| e["kind"].as_str().unwrap_or_default().to_owned())
            .collect();
        assert!(kinds.ends_with(&[
            "scripts.output".to_owned(),
            "scripts.change".to_owned(),
            "processes.change".to_owned()
        ]));

        let restarted = Studio::default();
        restarted.settings.attach(&settings);
        let again = open(&restarted, &data);
        assert_eq!(again["rows"], json!(1));
        let state = dispatch(&restarted, "scripts.get", &json!({ "id": again["id"] })).unwrap();
        assert_eq!(state["pipeline"]["steps"][0]["name"], json!("Clean"));
        assert_eq!(state["outputs"], json!([]));
        dispatch(
            &restarted,
            "scripts.set",
            &json!({ "id": again["id"], "pipeline": {} }),
        )
        .unwrap();
        assert_eq!(restarted.settings.get(KEY), Some(json!({})));
    }

    #[test]
    fn outputs_never_replace_the_source_and_guests_do_not_write() {
        let dir = folder("guard");
        let data = dir.join("raw.csv");
        std::fs::write(&data, "n\n1\n2\n").unwrap();
        let studio = Studio::default();
        let id = open(&studio, &data)["id"].clone();
        let pipeline = json!({ "steps": [{ "name": "x", "code": "table.save(\"raw.csv\"); table.save(\"copy.json\");" }] });
        let state = dispatch(
            &studio,
            "scripts.set",
            &json!({ "id": id, "pipeline": pipeline }),
        )
        .unwrap();
        assert!(state["outputs"][0]["error"]
            .as_str()
            .unwrap()
            .contains("cannot replace"));
        assert!(state["outputs"][1]["error"].is_null());
        assert_eq!(std::fs::read_to_string(&data).unwrap(), "n\n1\n2\n");
        std::fs::remove_file(dir.join("copy.json")).unwrap();
        let bob = Actor::guest(7, "Bob");
        let moved = json!({ "steps": pipeline["steps"], "folder": std::env::temp_dir() });
        let state = dispatch_as(
            &studio,
            &bob,
            "scripts.set",
            &json!({ "id": id, "pipeline": moved }),
        )
        .unwrap();
        assert!(state["outputs"][1]["error"]
            .as_str()
            .unwrap()
            .contains("host"));
        assert!(!dir.join("copy.json").exists());
        assert_eq!(state["folder"], json!(dir));
        let ran = dispatch(&studio, "scripts.run", &json!({ "id": id })).unwrap();
        assert!(ran["outputs"][1]["error"].is_null());
        assert!(dir.join("copy.json").exists());
    }

    #[test]
    fn a_changed_source_reruns_the_pipeline() {
        let dir = folder("reload");
        let data = dir.join("feed.csv");
        std::fs::write(&data, "n\n1\n").unwrap();
        let studio = Studio::default();
        let id = open(&studio, &data)["id"].clone();
        let pipeline = json!({ "steps": [{ "name": "x", "code": "table.add(\"m\", |row| row.n * 10); table.save(\"out.csv\");" }] });
        dispatch(
            &studio,
            "scripts.set",
            &json!({ "id": id, "pipeline": pipeline }),
        )
        .unwrap();
        let idle = dispatch(&studio, "datasets.reload", &json!({ "id": id })).unwrap();
        assert_eq!(idle, json!({ "changed": false }));
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&data, "n\n1\n2\n").unwrap();
        let state = dispatch(&studio, "datasets.reload", &json!({ "id": id })).unwrap();
        assert_eq!(
            (state["changed"].clone(), state["dataset"]["rows"].clone()),
            (json!(true), json!(2))
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("out.csv")).unwrap(),
            "n,m\n1,10\n2,20\n"
        );
        assert!(studio
            .journal
            .entries()
            .iter()
            .any(|e| e["kind"] == "dataset.reload"));
    }

    #[test]
    fn projects_carry_pipelines_and_their_output_folder() {
        let dir = folder("project");
        let data = dir.join("data").join("raw.csv");
        std::fs::create_dir_all(data.parent().unwrap()).unwrap();
        std::fs::write(&data, "n\n1\n2\n3\n").unwrap();
        let studio = Studio::default();
        let id = open(&studio, &data)["id"].clone();
        let pipeline = json!({
            "steps": [{ "name": "Top", "code": "table.head(1);" }, { "name": "Off", "code": "x", "enabled": false }],
            "folder": dir.join("out"),
            "manual": true,
        });
        dispatch(
            &studio,
            "scripts.set",
            &json!({ "id": id, "pipeline": pipeline }),
        )
        .unwrap();
        let project = dir.join("q.sera");
        dispatch(
            &studio,
            "project.save",
            &json!({ "path": project, "active": id }),
        )
        .unwrap();
        let text = std::fs::read_to_string(&project).unwrap();
        assert!(text.contains("\"folder\": \"out\""), "{text}");
        let other = Studio::default();
        let opened = dispatch(&other, "project.open", &json!({ "path": project })).unwrap();
        let again = opened["datasets"][0].clone();
        assert_eq!(again["rows"], json!(1));
        let state = dispatch(&other, "scripts.get", &json!({ "id": again["id"] })).unwrap();
        assert_eq!(state["pipeline"]["steps"][1]["enabled"], json!(false));
        assert_eq!(state["pipeline"]["manual"], json!(true));
        assert_eq!(state["folder"], json!(dir.join("out")));
    }

    #[test]
    fn keeps_a_sorted_library_of_scripts() {
        let dir = folder("library");
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let kept = |name: &str| {
            dispatch(
                &studio,
                "scripts.keep",
                &json!({ "script": { "name": name, "code": "table.trim();" } }),
            )
            .unwrap()
        };
        kept("zeta");
        let list = kept(" Alpha ")["library"].clone();
        assert_eq!(
            (list[0]["name"].clone(), list[1]["name"].clone()),
            (json!("Alpha"), json!("zeta"))
        );
        let alpha = list[0]["id"].as_str().unwrap().to_owned();
        let renamed = dispatch(
            &studio,
            "scripts.keep",
            &json!({ "script": { "id": alpha, "name": "omega", "code": "" } }),
        )
        .unwrap();
        assert_eq!(renamed["library"].as_array().map(Vec::len), Some(2));
        let left = dispatch(&studio, "scripts.forget", &json!({ "id": alpha })).unwrap();
        assert_eq!(left["name"], json!("omega"));
        assert_eq!(
            dispatch(&studio, "scripts.library", &Value::Null).unwrap()[0]["name"],
            json!("zeta")
        );
        assert!(dispatch(
            &studio,
            "scripts.keep",
            &json!({ "script": { "name": " " } })
        )
        .is_err());
        assert!(dispatch(&studio, "scripts.forget", &json!({ "id": "nope" })).is_err());
        let catalog = dispatch(&studio, "scripts.catalog", &Value::Null).unwrap();
        assert!(catalog["verbs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["name"] == "rename"));
        assert!(catalog["formats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["extension"] == "json"));
    }

    #[test]
    fn unchanged_steps_are_reused_until_asked_to_run_fresh() {
        let dir = folder("memo");
        let data = dir.join("shop.csv");
        std::fs::write(&data, "city,Sales\nparis,3\n,\nlyon,5\nnice,9\n").unwrap();
        let studio = Studio::default();
        let id = open(&studio, &data)["id"].clone();
        let set = |steps: Value| {
            dispatch(
                &studio,
                "scripts.set",
                &json!({ "id": id, "pipeline": { "steps": steps } }),
            )
            .unwrap()
        };
        let pipeline = json!([
            { "name": "Clean", "code": CLEAN },
            { "name": "Big", "code": "table.keep_where(\"sales\", \">\", 4);" },
        ]);
        assert_eq!(set(pipeline.clone())["hits"], json!([]));
        let again = set(pipeline.clone());
        assert_eq!(again["hits"], json!([0, 1]));
        assert_eq!(again["dataset"]["rows"], json!(2));
        assert_eq!(again["outputs"][0]["rows"], json!(3));
        let mut edited = pipeline.clone();
        edited[1]["code"] = json!("table.keep_where(\"sales\", \">\", 6);");
        assert_eq!(set(edited)["hits"], json!([0]));
        set(pipeline);
        let fresh = dispatch(&studio, "scripts.fresh", &json!({ "id": id })).unwrap();
        assert_eq!(fresh["hits"], json!([]));
        assert_eq!(fresh["dataset"]["rows"], json!(2));
        let usage = dispatch(&studio, "app.usage", &json!({})).unwrap();
        assert!(usage["steps"]["hits"].as_u64().unwrap() >= 3);
    }
}
