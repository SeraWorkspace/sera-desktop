use serde_json::{json, Value};

use super::notebooks::{name, path};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    notebook::{self, sharing},
    Studio,
};

const GROUPS: [(bool, &str); 2] = [(true, "shared"), (false, "private")];

fn groups(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(sharing::groups(&studio.settings, &studio.actor()))
}

fn share(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    if studio.live.link().is_some() {
        return Err(Fault::new(
            "only the host chooses which notebooks are shared",
        ));
    }
    let path = path(studio, args)?;
    let on: bool = arg(args, "shared")?;
    sharing::share(&studio.settings, &path, on)?;
    sharing::remember(&studio.settings, &path)?;
    studio.live.edited(&studio.actor(), &path);
    let group = GROUPS
        .iter()
        .find(|(shared, _)| *shared == on)
        .map(|(_, group)| *group)
        .unwrap_or_default();
    Ok(json!({
        "detail": format!("{} · {group}", name(&path)),
        "groups": sharing::groups(&studio.settings, &studio.actor()),
    }))
}

fn read(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let notebook = notebook::read(&path).map_err(Fault::new)?;
    Ok(json!({ "name": name(&path), "path": path, "notebook": notebook }))
}

fn presence(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path = path(studio, args)?;
    let cell = args["cell"].as_u64().map(|cell| cell as usize);
    studio.live.point(&studio.actor(), &path, cell);
    Ok(json!(true))
}

inventory::submit! { Endpoint("notebooks.groups", groups) }
inventory::submit! { Endpoint("notebooks.share", share) }
inventory::submit! { Endpoint("notebooks.read", read) }
inventory::submit! { Endpoint("notebooks.presence", presence) }
inventory::submit! { Grant("notebooks.groups", Role::Viewer) }
inventory::submit! { Grant("notebooks.read", Role::Viewer) }
inventory::submit! { Grant("notebooks.presence", Role::Viewer) }
inventory::submit! { Kind("notebook.share", "Changed who sees a notebook in live sessions") }
inventory::submit! { Trace("notebooks.share", "notebook.share", Source::Result("/detail")) }

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{ipc::dispatch, live::Live};

    fn window(dir: &std::path::Path, name: &str) -> &'static Studio {
        let studio: &'static Studio = Box::leak(Box::default());
        studio
            .settings
            .attach(&dir.join(name).join("settings.json"));
        studio.live.bind(Arc::new(move |run| run(studio)));
        studio
    }

    #[test]
    fn guests_see_only_shared_notebooks_and_who_is_on_which_cell() {
        let dir = std::env::temp_dir().join(format!("sera-live-notebooks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (host, guest) = (window(&dir, "host"), window(&dir, "guest"));
        let (review, budget) = (dir.join("review.ipynb"), dir.join("budget.ipynb"));
        dispatch(host, "notebooks.create", &json!({ "path": review })).unwrap();
        dispatch(host, "notebooks.create", &json!({ "path": budget })).unwrap();
        let shared = dispatch(
            host,
            "notebooks.share",
            &json!({ "path": review, "shared": true }),
        )
        .unwrap();
        assert_eq!(shared["detail"], "review.ipynb · shared");
        assert_eq!(shared["groups"]["private"][0]["name"], "budget.ipynb");

        let hosted = dispatch(
            host,
            "live.host",
            &json!({ "name": "Ada", "role": "editor", "scope": "local" }),
        )
        .unwrap();
        let joined = dispatch(
            guest,
            "live.join",
            &json!({ "code": hosted["code"], "name": "Bob" }),
        )
        .unwrap();
        let me = joined["me"].as_u64().unwrap();
        let seen = Live::route(guest, "notebooks.groups", &Value::Null).unwrap();
        assert_eq!(seen["shared"][0]["name"], "review.ipynb");
        assert_eq!(seen["private"], json!([]));
        assert!(
            Live::route(guest, "notebooks.open", &json!({ "path": budget }))
                .unwrap_err()
                .to_string()
                .contains("private")
        );
        assert!(Live::route(
            guest,
            "notebooks.share",
            &json!({ "path": budget, "shared": true })
        )
        .is_err());
        let opened = Live::route(guest, "notebooks.open", &json!({ "path": review })).unwrap();
        let mut book = opened["notebook"].clone();
        book["cells"] = json!([{ "cell_type": "markdown", "metadata": {}, "source": "# Shared" }]);
        let before = dispatch(host, "live.poll", &json!({ "since": 0 })).unwrap()["seq"]
            .as_u64()
            .unwrap();
        Live::route(
            guest,
            "notebooks.save",
            &json!({ "path": review, "notebook": book }),
        )
        .unwrap();
        Live::route(
            guest,
            "notebooks.presence",
            &json!({ "path": review, "cell": 0 }),
        )
        .unwrap();
        let after = dispatch(host, "live.poll", &json!({ "since": before })).unwrap();
        let entry = &after["notebooks"][review.display().to_string()];
        assert_eq!(entry["by"], json!(me));
        assert_eq!(entry["presence"][0]["name"], "Bob");
        let read = Live::route(guest, "notebooks.read", &json!({ "path": review })).unwrap();
        assert_eq!(read["notebook"]["cells"][0]["source"], "# Shared");
        let journal = host.journal.entries();
        assert!(journal.iter().any(|e| e["kind"] == "notebook.share"));
        dispatch(host, "live.stop", &Value::Null).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
