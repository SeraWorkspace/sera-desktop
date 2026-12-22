use serde_json::{json, Value};

use super::notebooks::{name, path};
use crate::{
    ipc::{Endpoint, Fault},
    live::{Grant, Role},
    notebook::{self, memory},
    Studio,
};

fn profile(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let Some(kernel) = studio.kernels.existing(&path) else {
        return Ok(json!({
            "name": name(&path),
            "running": false,
            "resident": null,
            "steps": [],
            "objects": [],
            "types": [],
            "leaks": [],
        }));
    };
    let mut profile = notebook::memory(&kernel)?;
    let leaks = memory::leaks(profile["steps"].as_array().map_or(&[], Vec::as_slice));
    profile["name"] = json!(name(&path));
    profile["running"] = json!(true);
    profile["leaks"] = json!(leaks);
    if let Some(reply) = profile.as_object_mut() {
        reply.remove("id");
    }
    Ok(profile)
}

inventory::submit! { Endpoint("notebooks.memory", profile) }
inventory::submit! { Grant("notebooks.memory", Role::Viewer) }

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

    #[test]
    fn profiles_memory_by_step_and_object_and_finds_a_growing_cell() {
        let Some(_) = python() else { return };
        let dir = std::env::temp_dir().join(format!("sera-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let path = json!(dir.join("memory.ipynb"));
        let idle = dispatch(&studio, "notebooks.memory", &json!({ "path": path })).unwrap();
        assert_eq!(
            (
                idle["running"].as_bool(),
                idle["steps"].as_array().map(Vec::len)
            ),
            (Some(false), Some(0))
        );
        dispatch(
            &studio,
            "notebooks.run",
            &json!({ "path": path, "code": "class Row:\n    pass\nkept = []" }),
        )
        .unwrap();
        let grow = "kept.extend(Row() for _ in range(20000))\nkept.append(bytearray(4 << 20))";
        for _ in 0..3 {
            dispatch(
                &studio,
                "notebooks.run",
                &json!({ "path": path, "code": grow }),
            )
            .unwrap();
        }
        let profile = dispatch(&studio, "notebooks.memory", &json!({ "path": path })).unwrap();
        assert_eq!(profile["running"], true);
        assert_eq!(profile["steps"].as_array().map(Vec::len), Some(4));
        assert_eq!(
            profile["steps"][1]["label"],
            "kept.extend(Row() for _ in range(20000))"
        );
        assert_eq!(profile["objects"][0]["name"], "kept");
        assert!(profile["resident"].as_u64().is_some_and(|bytes| bytes > 0));
        let leaks = profile["leaks"].as_array().unwrap();
        assert!(leaks
            .iter()
            .any(|leak| leak["detector"] == "type" && leak["subject"] == "__main__.Row"));
        dispatch(&studio, "notebooks.restart", &json!({ "path": path })).unwrap();
    }
}
