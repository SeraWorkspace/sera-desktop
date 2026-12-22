use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    versions::{Meta, Versions},
    Studio,
};

fn shown(meta: &Meta) -> Value {
    json!({
        "id": meta.id,
        "number": meta.number,
        "name": meta.name,
        "label": meta.label(),
        "saved": meta.saved,
        "rows": meta.rows,
        "columns": meta.columns,
        "bytes": meta.bytes,
    })
}

fn key(studio: &Studio, args: &Value) -> Result<String, Fault> {
    Ok(dataset(&studio.session(), arg(args, "id")?)?.key())
}

fn list(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let key = key(studio, args)?;
    let versions = Versions::new(&studio.settings).list(&key);
    Ok(json!(versions.iter().rev().map(shown).collect::<Vec<_>>()))
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "name").ok().flatten().unwrap_or_default();
    let (key, table, dataset_name) = {
        let session = studio.session();
        let open = dataset(&session, arg(args, "id")?)?;
        (open.key(), open.table.clone(), open.name())
    };
    let meta = Versions::new(&studio.settings).save(&key, &name, &table)?;
    Ok(json!({ "version": shown(&meta), "name": format!("{dataset_name} {}", meta.label()) }))
}

fn restore(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let version: String = arg(args, "version")?;
    let (key, path) = {
        let session = studio.session();
        let open = dataset(&session, arg(args, "id")?)?;
        (open.key(), open.path.clone())
    };
    let target = Versions::new(&studio.settings).restore(&key, &version, &path)?;
    Ok(json!({ "path": target }))
}

fn remove(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let version: String = arg(args, "version")?;
    let key = key(studio, args)?;
    let meta = Versions::new(&studio.settings).remove(&key, &version)?;
    Ok(json!({ "version": shown(&meta), "name": meta.label() }))
}

inventory::submit! { Endpoint("versions.list", list) }
inventory::submit! { Endpoint("versions.save", save) }
inventory::submit! { Endpoint("versions.restore", restore) }
inventory::submit! { Endpoint("versions.remove", remove) }
inventory::submit! { Grant("versions.list", Role::Viewer) }
inventory::submit! { Grant("versions.save", Role::Editor) }
inventory::submit! { Kind("dataset.version", "Saved a dataset version") }
inventory::submit! { Kind("dataset.unversion", "Removed a dataset version") }
inventory::submit! { Trace("versions.save", "dataset.version", Source::Result("/name")) }
inventory::submit! { Trace("versions.remove", "dataset.unversion", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn saves_compares_restores_and_removes_versions() {
        let dir = std::env::temp_dir().join(format!("sera-versions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let path = dir.join("sales.csv");
        std::fs::write(&path, "id,city,n\n1,Paris,3\n2,Lyon,5\n").unwrap();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let id = opened["id"].clone();
        let saved = dispatch(
            &studio,
            "versions.save",
            &json!({ "id": id, "name": "raw" }),
        )
        .unwrap();
        assert_eq!(saved["version"]["label"], json!("v1 · raw"));
        dispatch(&studio, "versions.save", &json!({ "id": id })).unwrap();
        let list = dispatch(&studio, "versions.list", &json!({ "id": id })).unwrap();
        assert_eq!(list[0]["label"], json!("version 2"));
        assert_eq!(list[1]["rows"], json!(2));
        let other = dir.join("later.csv");
        std::fs::write(&other, "id,city,n\n1,Paris,4\n3,Nice,7\n").unwrap();
        let later = dispatch(&studio, "datasets.open", &json!({ "path": other })).unwrap();
        let version = saved["version"]["id"].clone();
        let found = dispatch(
            &studio,
            "diff.compare",
            &json!({ "before": { "dataset": id, "version": version }, "after": { "dataset": later["id"] } }),
        )
        .unwrap();
        assert_eq!(found["key"], json!(["id"]));
        assert_eq!(found["added"]["count"], json!(1));
        assert_eq!(found["removed"]["count"], json!(1));
        assert_eq!(found["changed"], json!(1));
        assert_eq!(found["names"], json!(["v1 · raw", "later.csv"]));
        let forced = dispatch(
            &studio,
            "diff.compare",
            &json!({ "before": { "dataset": id, "version": version }, "after": { "dataset": later["id"] }, "key": ["id", "city"] }),
        )
        .unwrap();
        assert_eq!(forced["key"], json!(["id", "city"]));
        let restored = dispatch(
            &studio,
            "versions.restore",
            &json!({ "id": id, "version": version }),
        )
        .unwrap();
        let file = std::path::PathBuf::from(restored["path"].as_str().unwrap());
        assert!(file.exists());
        let reopened = dispatch(&studio, "datasets.open", &json!({ "path": file })).unwrap();
        assert_eq!(reopened["rows"], json!(2));
        dispatch(
            &studio,
            "versions.remove",
            &json!({ "id": id, "version": version }),
        )
        .unwrap();
        let list = dispatch(&studio, "versions.list", &json!({ "id": id })).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
