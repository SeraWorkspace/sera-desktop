use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use sera_desktop_core::{flow::Trail, DatasetId};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    python::{self, flow, Bridge, Job, FLOW},
    Studio,
};

const FRESH: i64 = -1;
const EXTENSION: &str = "py";

fn findings(trail: &Trail) -> Value {
    json!(trail
        .findings()
        .into_iter()
        .map(|(probe, found)| json!({
            "probe": probe.id(),
            "title": probe.title(),
            "items": found.iter().map(|f| json!({ "step": f.step, "frame": f.frame, "text": f.text, "weight": f.weight })).collect::<Vec<_>>(),
        }))
        .collect::<Vec<_>>())
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let code: String = arg(args, "code")?;
    let ticket = args["ticket"].as_str().map(str::to_owned);
    let from = args["from"].as_i64().unwrap_or(FRESH);
    let (table, folder, name, seed) = {
        let session = studio.session();
        let dataset = session
            .dataset(DatasetId(id))
            .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))?;
        (
            dataset.table.clone(),
            dataset.path.parent().map(Path::to_owned),
            dataset.name(),
            dataset.state,
        )
    };
    let bridge = Bridge {
        interpreter: python::chosen(&studio.settings, args["interpreter"].as_str()),
        ..Bridge::default()
    };
    flow::prune();
    let cache = flow::cache(seed);
    let extra = [
        cache.to_string_lossy().into_owned(),
        seed.to_string(),
        from.to_string(),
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
            studio.flows.track(ticket, lines.clone());
        }
    });
    if let Some(ticket) = &ticket {
        studio.flows.finish(ticket);
    }
    let run = launched?;
    let previous = studio.flows.swap(id, lines.clone());
    let trail = Trail::parse(&lines, &previous);
    studio
        .settings
        .set(python::SETTING, json!(bridge.interpreter))?;
    Ok(json!({
        "dataset": { "name": name },
        "interpreter": bridge.interpreter,
        "run": run,
        "plan": flow::plan(&lines),
        "given": flow::given(&lines),
        "steps": flow::steps(&lines),
        "findings": findings(&trail),
    }))
}

fn progress(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;
    Ok(studio
        .flows
        .progress(&ticket)
        .map_or(Value::Null, |lines| {
            json!({ "plan": flow::plan(&lines), "given": flow::given(&lines), "steps": flow::steps(&lines) })
        }))
}

fn open(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
        return Err(Fault::new("pick a Python file ending in .py"));
    }
    Ok(
        json!({ "code": std::fs::read_to_string(&path)?, "name": path.file_name().map(|n| n.to_string_lossy()) }),
    )
}

fn forget(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let seed = studio
        .session()
        .dataset(DatasetId(id))
        .map(|dataset| dataset.state)
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))?;
    Ok(json!({ "removed": flow::forget(seed) }))
}

inventory::submit! { Endpoint("flow.run", run) }
inventory::submit! { Endpoint("flow.progress", progress) }
inventory::submit! { Endpoint("flow.open", open) }
inventory::submit! { Endpoint("flow.forget", forget) }
inventory::submit! { Trace("flow.run", "python.run", Source::Result("/dataset/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    const SCRIPT: &str = "kept = [row for row in rows if row[\"sales\"]]\n\n# Totals\ntotal = sum(row[\"sales\"] for row in kept)\nprint(total)\n";

    fn available() -> bool {
        std::process::Command::new(python::interpreter())
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
    }

    #[test]
    fn traces_each_block_and_reuses_them_on_the_next_run() {
        if !available() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("sera-flow-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        std::fs::write(&path, "region,sales\nNorth,3\nSouth,\nEast,5\n").unwrap();
        let studio = Studio::default();
        let id =
            dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();
        dispatch(&studio, "flow.forget", &json!({ "id": id })).unwrap();
        let run = |from: i64| {
            dispatch(
                &studio,
                "flow.run",
                &json!({ "id": id, "code": SCRIPT, "from": from, "ticket": "t" }),
            )
            .unwrap()
        };
        let first = run(-1);
        assert!(
            first["run"]["ok"].as_bool().unwrap(),
            "{}",
            first["run"]["stderr"]
        );
        assert_eq!(first["run"]["stdout"].as_str().unwrap().trim(), "8.0");
        let titles: Vec<_> = first["plan"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["title"].clone())
            .collect();
        assert_eq!(titles[1], json!("Totals"));
        assert_eq!(first["steps"][1]["reads"][0]["name"], json!("kept"));
        assert_eq!(
            first["steps"][1]["writes"][0],
            json!({ "name": "total", "type": "float" })
        );
        assert!(first["steps"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["cached"] == json!(false)));
        let again = run(-1);
        assert!(again["steps"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["cached"] == json!(true)));
        let partly = run(1);
        assert_eq!(partly["steps"][0]["cached"], json!(true));
        assert_eq!(partly["steps"][1]["cached"], json!(false));
        assert!(studio.flows.progress("t").is_none());
        let failing = dispatch(
            &studio,
            "flow.run",
            &json!({ "id": id, "code": "x = 1\nraise ValueError('bad')\n" }),
        )
        .unwrap();
        assert_eq!(failing["steps"][1]["error"]["line"], json!(2));
        assert_eq!(failing["steps"][1]["ok"], json!(false));
        assert!(
            dispatch(&studio, "flow.forget", &json!({ "id": id })).unwrap()["removed"]
                .as_u64()
                .unwrap()
                > 0
        );
    }
}
