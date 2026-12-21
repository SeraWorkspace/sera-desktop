use std::path::Path;

use serde_json::{json, Value};

use sera_desktop_core::DatasetId;

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    python::{self, Bridge},
    Studio,
};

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
    let bridge = Bridge {
        interpreter: python::chosen(&studio.settings, args["interpreter"].as_str()),
        ..Bridge::default()
    };
    let run = bridge.run(&table, &code, folder.as_deref())?;
    studio
        .settings
        .set(python::SETTING, json!(bridge.interpreter))?;
    Ok(json!({ "dataset": { "name": name }, "interpreter": bridge.interpreter, "run": run }))
}

fn setup(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({ "interpreter": python::chosen(&studio.settings, None) }))
}

inventory::submit! { Endpoint("python.run", run) }
inventory::submit! { Endpoint("python.setup", setup) }
inventory::submit! { Trace("python.run", "python.run", Source::Result("/dataset/name")) }
