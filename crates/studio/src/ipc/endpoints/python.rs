use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use sera_desktop_core::{DatasetId, Producer};

use super::{scripts, summary};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    python::{self, Bridge, Returned},
    Studio,
};

const RESULT: &str = "result";
const FOLDER: &str = "python";

fn adopt(studio: &Studio, file: &Path, owner: PathBuf) -> Result<Value, Fault> {
    let (id, previous) = {
        let mut session = studio.session();
        let previous = session
            .datasets()
            .iter()
            .find(|d| {
                d.producer
                    .as_ref()
                    .is_some_and(|p| p.owner() == owner && p.name() == RESULT)
            })
            .map(|d| d.path.clone());
        let (id, _) = session.produce(file, Producer(RESULT.into(), owner))?;
        (id, previous)
    };
    previous.filter(|old| old != file).map(std::fs::remove_file);
    let scripts = studio
        .session()
        .dataset(id)
        .map(|d| d.scripts.clone())
        .unwrap_or_default();
    let state = scripts::rerun(studio, id.0, scripts, false)?;
    let session = studio.session();
    Ok(session
        .dataset(id)
        .map(summary)
        .unwrap_or_else(|| state["dataset"].clone()))
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let code: String = arg(args, "code")?;
    let (table, folder, name, owner) = {
        let session = studio.session();
        let dataset = session
            .dataset(DatasetId(id))
            .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))?;
        (
            dataset.table.clone(),
            dataset.path.parent().map(Path::to_owned),
            dataset.name(),
            dataset.path.clone(),
        )
    };
    let bridge = Bridge {
        interpreter: python::chosen(&studio.settings, args["interpreter"].as_str()),
        keep: Some(studio.settings.directory().join(FOLDER)),
        ..Bridge::default()
    };
    let run = bridge.run(&table, &code, folder.as_deref())?;
    studio
        .settings
        .set(python::SETTING, json!(bridge.interpreter))?;
    let result = match &run.result {
        Some(Returned::File(file)) => Some(adopt(studio, file, owner)?),
        _ => None,
    };
    Ok(json!({
        "dataset": { "name": name },
        "interpreter": bridge.interpreter,
        "run": run,
        "result": result,
    }))
}

fn setup(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({ "interpreter": python::chosen(&studio.settings, None) }))
}

inventory::submit! { Endpoint("python.run", run) }
inventory::submit! { Endpoint("python.setup", setup) }
inventory::submit! { Trace("python.run", "python.run", Source::Result("/dataset/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn pandas() -> bool {
        std::process::Command::new(python::interpreter())
            .args(["-c", "import pandas"])
            .output()
            .is_ok_and(|out| out.status.success())
    }

    #[test]
    fn a_result_frame_comes_back_as_a_dataset_and_a_second_run_replaces_it() {
        if !pandas() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("sera-python-result-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        let path = dir.join("sales.csv");
        let rows: Vec<String> = (0..730)
            .map(|i| {
                format!(
                    "2024-{:02}-{:02},{},{}",
                    i % 12 + 1,
                    i % 28 + 1,
                    ["North", "South"][i % 2],
                    i
                )
            })
            .collect();
        std::fs::write(&path, format!("day,region,sales\n{}\n", rows.join("\n"))).unwrap();
        let studio = Studio::default();
        studio
            .settings
            .attach(&dir.join("config").join("settings.json"));
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let code = "result = df.groupby('region', as_index=False)['sales'].sum()";
        let first = dispatch(
            &studio,
            "python.run",
            &json!({ "id": opened["id"], "code": code }),
        )
        .unwrap();
        assert!(
            first["run"]["ok"].as_bool().unwrap(),
            "{}",
            first["run"]["stderr"]
        );
        assert_eq!(first["result"]["name"], "result");
        assert_eq!(first["result"]["rows"], 2);
        assert_eq!(first["result"]["producer"]["notebook"], "sales.csv");
        let north: i64 = (0..730).filter(|i| i % 2 == 0).sum();
        let page = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": first["result"]["id"], "start": 0, "count": 2 }),
        )
        .unwrap();
        assert_eq!(page["rows"][0], json!(["North", north as f64]));
        let second = dispatch(
            &studio,
            "python.run",
            &json!({ "id": opened["id"], "code": "result = df[df.sales > 700]" }),
        )
        .unwrap();
        assert_eq!(second["result"]["id"], first["result"]["id"]);
        assert_eq!(second["result"]["rows"], 29);
        std::fs::remove_dir_all(dir).ok();
    }
}
