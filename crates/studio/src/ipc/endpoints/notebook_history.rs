use serde_json::{json, Value};

use super::notebooks::{name, path};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    notebook::{
        self,
        history::{self, History},
        interpreters,
    },
    Studio,
};

fn history(studio: &Studio, notebook: &std::path::Path) -> History {
    History::of(&studio.settings.directory().join(history::FOLDER), notebook)
}

fn snapshot(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let cells = args["cells"].clone();
    let cell: usize = arg(args, "cell")?;
    let kernel = studio
        .kernels
        .existing(&path)
        .ok_or_else(|| Fault::new("the kernel is not running, run a cell first"))?;
    let history = history(studio, &path);
    let id = history.begin()?;
    let variables = notebook::variables(&kernel)?;
    let state = notebook::snapshot(&kernel, &history.state(id)).unwrap_or_else(
        |error| json!({ "saved": [], "skipped": [], "bytes": 0, "error": error.to_string() }),
    );
    let ran = &cells[cell];
    let entry = json!({
        "id": id,
        "cell": cell,
        "count": ran["execution_count"],
        "label": history::label(ran),
        "variables": variables,
        "saved": state["saved"],
        "skipped": state["skipped"],
        "bytes": state["bytes"],
    });
    Ok(history.record(entry, &cells)?)
}

fn listed(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let mut snapshots = history(studio, &path).list();
    snapshots.reverse();
    Ok(json!({ "snapshots": snapshots }))
}

fn restore(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let id: u64 = arg(args, "id")?;
    let history = history(studio, &path);
    let (entry, cells) = history.get(id)?;
    let state = history.state(id);
    let restored = match state.exists() {
        true => {
            let interpreter = interpreters::chosen(&studio.settings, &path, None);
            let kernel = studio.kernels.get(&path, &interpreter)?;
            notebook::restore(&kernel, &state)?
        }
        false => json!({ "restored": [], "failed": [] }),
    };
    Ok(json!({
        "name": name(&path),
        "entry": entry,
        "cells": cells,
        "restored": restored["restored"],
        "failed": restored["failed"],
        "kernel": { "running": studio.kernels.running(&path), "interpreter": interpreters::chosen(&studio.settings, &path, None) },
    }))
}

fn compare(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let (before, after): (u64, u64) = (arg(args, "before")?, arg(args, "after")?);
    let history = history(studio, &path);
    Ok(history::compare(
        &history.get(before)?,
        &history.get(after)?,
    ))
}

fn clear(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    history(studio, &path).clear()?;
    Ok(json!({ "name": name(&path) }))
}

inventory::submit! { Endpoint("notebooks.snapshot", snapshot) }
inventory::submit! { Endpoint("notebooks.history", listed) }
inventory::submit! { Endpoint("notebooks.restore", restore) }
inventory::submit! { Endpoint("notebooks.compare", compare) }
inventory::submit! { Endpoint("notebooks.forget", clear) }
inventory::submit! { Grant("notebooks.snapshot", Role::Editor) }
inventory::submit! { Grant("notebooks.history", Role::Viewer) }
inventory::submit! { Grant("notebooks.compare", Role::Viewer) }
inventory::submit! { Grant("notebooks.restore", Role::Editor) }
inventory::submit! { Kind("notebook.restore", "Went back to an earlier notebook state") }
inventory::submit! { Kind("notebook.forget", "Cleared the run history of a notebook") }
inventory::submit! { Trace("notebooks.restore", "notebook.restore", Source::Result("/name")) }
inventory::submit! { Trace("notebooks.forget", "notebook.forget", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn python() -> Option<&'static str> {
        let name = crate::python::interpreter();
        std::process::Command::new(name)
            .arg("--version")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|_| name)
    }

    fn cells(code: &str) -> Value {
        json!([{ "cell_type": "code", "execution_count": 1, "metadata": {}, "outputs": [], "source": code }])
    }

    #[test]
    fn snapshots_runs_and_goes_back_to_an_earlier_state() {
        let Some(_) = python() else { return };
        let dir = std::env::temp_dir().join(format!("sera-travel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let book = dir.join("travel.ipynb");
        let path = json!(book);
        dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": path, "code": "total = 10\nnames = ['a']" }),
        )
        .unwrap();
        let first = dispatch(
            &studio,
            "notebooks.snapshot",
            &json!({ "path": path, "cells": cells("total = 10"), "cell": 0 }),
        )
        .unwrap();
        assert_eq!(first["saved"], json!(["names", "total"]));
        assert_eq!(first["label"], "total = 10");
        dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": path, "code": "total = 99\nextra = 1" }),
        )
        .unwrap();
        let second = dispatch(
            &studio,
            "notebooks.snapshot",
            &json!({ "path": path, "cells": cells("total = 99"), "cell": 0 }),
        )
        .unwrap();
        let listed = dispatch(&studio, "notebooks.history", &json!({ "path": path })).unwrap();
        assert_eq!(listed["snapshots"][0]["id"], second["id"]);
        let diff = dispatch(
            &studio,
            "notebooks.compare",
            &json!({ "path": path, "before": first["id"], "after": second["id"] }),
        )
        .unwrap();
        assert_eq!(diff["cells"][0]["change"], "changed");
        assert_eq!(diff["variables"].as_array().map(Vec::len), Some(2));
        let back = dispatch(
            &studio,
            "notebooks.restore",
            &json!({ "path": path, "id": first["id"] }),
        )
        .unwrap();
        assert_eq!(back["restored"], json!(["names", "total"]));
        assert_eq!(back["cells"][0]["source"], "total = 10");
        let reply = dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": path, "code": "(total, 'extra' in globals())" }),
        )
        .unwrap();
        assert_eq!(
            reply["reply"]["outputs"][0]["data"]["text/plain"],
            "(10, False)"
        );
        dispatch(&studio, "notebooks.forget", &json!({ "path": path })).unwrap();
        let empty = dispatch(&studio, "notebooks.history", &json!({ "path": path })).unwrap();
        assert_eq!(empty["snapshots"], json!([]));
        dispatch(&studio, "notebooks.restart", &json!({ "path": path })).unwrap();
    }
}
