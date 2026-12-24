use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use serde_json::{json, Value};

use sera_desktop_core::{flow::Trail, DatasetId, Fingerprint, Table, TableBuilder};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    python::{
        self,
        flow::{self, Lines},
        Bridge, Job, FLOW,
    },
    Studio,
};

const FRESH: i64 = -1;
const EXTENSION: &str = "py";
const RUN: Duration = Duration::from_secs(15 * 60);
const PAUSED: Duration = Duration::from_secs(2 * 3600);

fn findings(trail: &Trail) -> Value {
    json!(trail
        .findings()
        .into_iter()
        .map(|(probe, found)| json!({
            "probe": probe.id(),
            "title": probe.title(),
            "items": found.iter().map(|f| json!({ "node": f.node, "text": f.text, "weight": f.weight })).collect::<Vec<_>>(),
        }))
        .collect::<Vec<_>>())
}

struct Input(Arc<Table>, Option<PathBuf>, String, Fingerprint);

fn input(studio: &Studio, args: &Value) -> Result<Input, Fault> {
    let Some(id) = args["id"].as_u64() else {
        let folder: PathBuf = arg(args, "folder")?;
        let name = folder
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let seed = Fingerprint::of(&folder);
        return Ok(Input(
            Arc::new(TableBuilder::new(Vec::<String>::new()).finish()),
            Some(folder),
            name,
            seed,
        ));
    };
    let session = studio.session();
    let dataset = session
        .dataset(DatasetId(id as usize))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))?;
    Ok(Input(
        dataset.table.clone(),
        dataset.path.parent().map(Path::to_owned),
        dataset.name(),
        dataset.state,
    ))
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id = args["id"].as_u64().map(|id| id as usize);
    let code: String = arg(args, "code")?;
    let ticket = args["ticket"].as_str().map(str::to_owned);
    let from = args["from"].as_i64().unwrap_or(FRESH);
    let breaks = args["breaks"].as_array().cloned().unwrap_or_default();
    let memory = args["memory"].as_bool().unwrap_or(true);
    let Input(table, folder, name, seed) = input(studio, args)?;
    let bridge = Bridge {
        interpreter: python::chosen(&studio.settings, args["interpreter"].as_str()),
        timeout: match breaks.is_empty() {
            true => RUN,
            false => PAUSED,
        },
        cancel: ticket.as_deref().map(|ticket| studio.flows.begin(ticket)),
        keep: None,
    };
    flow::prune();
    let cache = flow::cache(seed);
    let extra = [
        cache.to_string_lossy().into_owned(),
        seed.to_string(),
        from.to_string(),
        json!({ "breaks": breaks, "memory": memory }).to_string(),
    ];
    let mut lines = Vec::new();
    let job = Job {
        runner: &FLOW,
        table: &table,
        code: &code,
        working: folder.as_deref(),
        extra: &extra,
    };
    let launched = bridge.launch(&job, |output| {
        lines = flow::read(output);
        if let Some(ticket) = &ticket {
            studio.flows.track(ticket, lines.clone(), output);
        }
    });
    if let Some(ticket) = &ticket {
        studio.flows.finish(ticket);
    }
    let run = launched?;
    let lines = Lines(&lines);
    let nodes = lines.nodes();
    let previous = studio.flows.swap(id.unwrap_or(usize::MAX), nodes.clone());
    let trail = Trail::parse(&nodes, &previous);
    studio
        .settings
        .set(python::SETTING, json!(bridge.interpreter))?;
    let mut found = lines.summary();
    found["dataset"] = json!({ "name": name });
    found["interpreter"] = json!(bridge.interpreter);
    found["run"] = json!(run);
    found["findings"] = findings(&trail);
    found["kinds"] = flow::kinds();
    Ok(found)
}

fn progress(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;
    Ok(studio
        .flows
        .progress(&ticket)
        .map_or(Value::Null, |lines| Lines(&lines).summary()))
}

fn control(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;
    let action: String = arg(args, "action")?;
    Ok(json!({ "sent": studio.flows.control(&ticket, &action)? }))
}

fn plan(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let code: String = arg(args, "code")?;
    let interpreter = python::chosen(&studio.settings, args["interpreter"].as_str());
    let mut found = flow::plan(&interpreter, &code)?;
    found["kinds"] = flow::kinds();
    Ok(found)
}

fn kinds(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(flow::kinds())
}

fn open(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
        return Err(Fault::new("pick a Python file ending in .py"));
    }
    Ok(
        json!({ "code": std::fs::read_to_string(&path)?, "name": path.file_name().map(|n| n.to_string_lossy()), "path": path }),
    )
}

fn forget(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let Input(_, _, _, seed) = input(studio, args)?;
    Ok(json!({ "removed": flow::forget(seed) }))
}

inventory::submit! { Endpoint("flow.run", run) }
inventory::submit! { Endpoint("flow.progress", progress) }
inventory::submit! { Endpoint("flow.control", control) }
inventory::submit! { Endpoint("flow.plan", plan) }
inventory::submit! { Endpoint("flow.kinds", kinds) }
inventory::submit! { Endpoint("flow.open", open) }
inventory::submit! { Endpoint("flow.forget", forget) }
inventory::submit! { Trace("flow.run", "python.run", Source::Result("/dataset/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    const SCRIPT: &str = "kept = [row for row in rows if row[\"sales\"]]\n\n# Totals\ntotal = sum(row[\"sales\"] for row in kept)\nprint(total)\n";
    const FRAMES: &str = "import pandas as pd\n\n# %% Clean\nclean = df.dropna()\nclean[\"double\"] = clean[\"sales\"] * 2\n\ndef top(frame):\n    return frame.sort_values(\"sales\").head(1)\n\nbest = top(clean)\n";

    fn available() -> bool {
        std::process::Command::new(python::interpreter())
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
    }

    fn pandas() -> bool {
        std::process::Command::new(python::interpreter())
            .args(["-c", "import pandas"])
            .output()
            .is_ok_and(|out| out.status.success())
    }

    fn statements(found: &Value) -> Vec<Value> {
        found["statements"].as_array().unwrap().clone()
    }

    fn opened(studio: &Studio, tag: &str) -> Value {
        let dir = std::env::temp_dir().join(format!("sera-flow-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        std::fs::write(&path, "region,sales\nNorth,3\nSouth,\nEast,5\nEast,5\n").unwrap();
        let id = dispatch(studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();
        dispatch(studio, "flow.forget", &json!({ "id": id })).unwrap();
        id
    }

    #[test]
    fn traces_statements_and_reuses_only_the_unchanged_ones() {
        if !available() {
            return;
        }
        let studio = Studio::default();
        let id = opened(&studio, "rows");
        let run = |code: &str, from: i64| {
            dispatch(
                &studio,
                "flow.run",
                &json!({ "id": id, "code": code, "from": from, "ticket": "t", "memory": false }),
            )
            .unwrap()
        };
        let first = run(SCRIPT, -1);
        assert!(
            first["run"]["ok"].as_bool().unwrap(),
            "{}",
            first["run"]["stderr"]
        );
        assert_eq!(first["run"]["stdout"].as_str().unwrap().trim(), "13.0");
        assert_eq!(first["plan"]["sections"][1]["title"], json!("Totals"));
        let nodes = first["nodes"].as_array().unwrap();
        let kept = nodes
            .iter()
            .find(|n| n["label"] == json!("kept = [row for row in rows if row[\"sales\"]]"))
            .unwrap();
        assert_eq!(kept["inputs"], json!(["in:rows"]));
        assert_eq!(kept["kind"], json!("statement"));
        assert!(statements(&first)
            .iter()
            .all(|s| s["cached"] == json!(false)));
        let again = run(SCRIPT, -1);
        let cached: Vec<_> = statements(&again)
            .iter()
            .map(|s| s["cached"].clone())
            .collect();
        assert_eq!(cached, vec![json!(true), json!(true), json!(false)]);
        let edited = run(&SCRIPT.replace("kept = [", "kept = list(["), -1);
        assert!(!edited["run"]["ok"].as_bool().unwrap());
        let partly = run(SCRIPT, 1);
        assert_eq!(statements(&partly)[0]["cached"], json!(true));
        assert_eq!(statements(&partly)[1]["cached"], json!(false));
        assert!(studio.flows.progress("t").is_none());
        let failing = run("x = 1\nraise ValueError('bad')\n", -1);
        assert_eq!(statements(&failing)[1]["error"]["line"], json!(2));
        assert_eq!(statements(&failing)[1]["ok"], json!(false));
        assert!(
            dispatch(&studio, "flow.forget", &json!({ "id": id })).unwrap()["removed"]
                .as_u64()
                .unwrap()
                > 0
        );
        let planned = dispatch(&studio, "flow.plan", &json!({ "code": FRAMES })).unwrap();
        assert_eq!(planned["sections"][1]["title"], json!("Clean"));
        assert!(planned["sites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["kind"] == json!("filter")));
        assert!(planned["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k["id"] == json!("call")));
    }

    #[test]
    fn turns_every_dataframe_operation_into_a_node() {
        if !available() || !pandas() {
            return;
        }
        let studio = Studio::default();
        let id = opened(&studio, "frames");
        let found = dispatch(&studio, "flow.run", &json!({ "id": id, "code": FRAMES })).unwrap();
        assert!(
            found["run"]["ok"].as_bool().unwrap(),
            "{}",
            found["run"]["stderr"]
        );
        let nodes = found["nodes"].as_array().unwrap();
        let by = |label: &str| {
            nodes
                .iter()
                .find(|n| n["label"] == json!(label))
                .unwrap_or_else(|| panic!("{label} in {nodes:?}"))
        };
        let dropna = by("df.dropna()");
        assert_eq!(dropna["kind"], json!("filter"));
        assert_eq!(dropna["inputs"], json!(["in:df"]));
        assert_eq!(dropna["output"]["rows"], json!(3));
        let store = by("clean[\"double\"] = …");
        assert_eq!(store["kind"], json!("derive"));
        assert_eq!(store["inputs"][0], dropna["node"]);
        let top = by("top(clean)");
        assert_eq!(top["kind"], json!("function"));
        let head = by(".head(1)");
        assert_eq!(head["function"], json!("top"));
        assert_eq!(top["via"], head["node"]);
        let findings = found["findings"].as_array().unwrap();
        let rows = findings
            .iter()
            .find(|f| f["probe"] == json!("rows"))
            .unwrap();
        assert_eq!(rows["items"][0]["node"], dropna["node"]);
        assert!(findings.iter().any(|f| f["probe"] == json!("duplicates")));
    }
}
