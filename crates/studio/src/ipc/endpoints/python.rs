use std::path::Path;

use serde_json::{json, Value};

use sera_desktop_core::DatasetId;

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    python::Bridge,
    Studio,
};

const SETTING: &str = "python";

fn interpreter(studio: &Studio, args: &Value) -> Option<String> {
    args.get("interpreter")
        .and_then(Value::as_str)
        .or(studio
            .settings
            .get(SETTING)
            .as_ref()
            .and_then(Value::as_str))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    let code: String = arg(args, "code")?;
    let (table, folder, name) = {
        let session = studio.session();
        let dataset = session
            .dataset(DatasetId(id))
            .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))?;
        (
            dataset.table.clone(),
            dataset.path.parent().map(Path::to_owned),
            dataset.name(),
        )
    };
    let bridge = interpreter(studio, args).map_or_else(Bridge::default, |interpreter| Bridge {
        interpreter,
        ..Bridge::default()
    });
    let run = bridge.run(&table, &code, folder.as_deref())?;
    studio.settings.set(SETTING, json!(bridge.interpreter))?;
    Ok(json!({ "dataset": { "name": name }, "interpreter": bridge.interpreter, "run": run }))
}

fn setup(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(
        json!({ "interpreter": interpreter(studio, &Value::Null).unwrap_or_else(|| crate::python::interpreter().to_owned()) }),
    )
}

inventory::submit! { Endpoint("python.run", run) }
inventory::submit! { Endpoint("python.setup", setup) }
inventory::submit! { Trace("python.run", "python.run", Source::Result("/dataset/name")) }
