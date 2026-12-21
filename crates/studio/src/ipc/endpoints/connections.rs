use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::{
    database::{self, vault, Link, EXTENSION},
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::token,
    Studio,
};

const FOLDER: &str = "connections";

fn folder(studio: &Studio) -> PathBuf {
    studio.settings.directory().join(FOLDER)
}

fn fault(error: impl ToString) -> Fault {
    Fault::new(error.to_string())
}

fn file(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(
            |c| match c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                true => c,
                false => '_',
            },
        )
        .collect();
    format!("{}.{EXTENSION}", stem.trim())
}

fn saved(path: &Path) -> Option<(PathBuf, Link)> {
    let link = Link::parse(&std::fs::read(path).ok()?).ok()?;
    Some((path.to_owned(), link))
}

fn all(studio: &Studio) -> Vec<(PathBuf, Link)> {
    let mut found: Vec<_> = std::fs::read_dir(folder(studio))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|path| saved(&path))
        .collect();
    found.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()));
    found
}

fn drivers(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(database::drivers()
        .map(|d| json!({ "id": d.id(), "label": d.label(), "port": d.port() }))
        .collect())
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(all(studio)
        .into_iter()
        .map(|(path, link)| json!({ "path": path, "link": link }))
        .collect())
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut link: Link = arg(args, "link")?;
    let password: Option<String> = arg(args, "password")?;
    link.driver()?;
    link.name = link.name.trim().to_owned();
    if link.name.is_empty() || link.host.trim().is_empty() {
        return Err(Fault::new("a connection needs a name and a host"));
    }
    if link.id.is_empty() {
        link.id = token::secret().map_err(fault)?;
    }
    let dir = folder(studio);
    std::fs::create_dir_all(&dir).map_err(fault)?;
    let path = dir.join(file(&link.name));
    if let Some((_, other)) = saved(&path).filter(|(_, other)| other.id != link.id) {
        return Err(Fault::new(format!(
            "a connection named {} already exists",
            other.name
        )));
    }
    if let Some((old, _)) = all(studio)
        .into_iter()
        .find(|(old, other)| other.id == link.id && *old != path)
    {
        std::fs::remove_file(old).map_err(fault)?;
    }
    if let Some(password) = password.filter(|p| !p.is_empty()) {
        vault::write(&link.id, &password).map_err(fault)?;
    }
    let text = serde_json::to_string_pretty(&link).map_err(fault)?;
    std::fs::write(&path, text).map_err(fault)?;
    Ok(json!({ "path": path, "link": link }))
}

fn forget(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let (path, link) = saved(&path)
        .filter(|(path, _)| path.starts_with(folder(studio)))
        .ok_or_else(|| Fault::new("this connection is not saved"))?;
    vault::forget(&link.id);
    std::fs::remove_file(path).map_err(fault)?;
    Ok(json!({ "name": link.name }))
}

inventory::submit! { Endpoint("connections.drivers", drivers) }
inventory::submit! { Endpoint("connections.list", list) }
inventory::submit! { Endpoint("connections.save", save) }
inventory::submit! { Endpoint("connections.forget", forget) }
inventory::submit! { Kind("connection.save", "Saved a database connection") }
inventory::submit! { Kind("connection.forget", "Removed a database connection") }
inventory::submit! { Trace("connections.save", "connection.save", Source::Result("/link/name")) }
inventory::submit! { Trace("connections.forget", "connection.forget", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn saves_lists_renames_and_forgets_connections_without_passwords_on_disk() {
        let dir = std::env::temp_dir().join(format!("sera-connections-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let drivers = dispatch(&studio, "connections.drivers", &Value::Null).unwrap();
        assert!(drivers
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == "postgres"));
        let link = json!({ "name": "Shop / prod", "driver": "postgres", "host": "db", "database": "shop", "user": "ana" });
        let saved = dispatch(
            &studio,
            "connections.save",
            &json!({ "link": link, "password": null }),
        )
        .unwrap();
        let path = PathBuf::from(saved["path"].as_str().unwrap());
        assert_eq!(path.file_name().unwrap(), "Shop _ prod.seradb");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("password"));
        let id = saved["link"]["id"].clone();
        assert_eq!(id.as_str().map(str::len), Some(32));
        let renamed = dispatch(
            &studio,
            "connections.save",
            &json!({ "link": { "id": id, "name": "Shop", "driver": "postgres", "host": "db" }, "password": null }),
        )
        .unwrap();
        assert!(!path.exists());
        let listed = dispatch(&studio, "connections.list", &Value::Null).unwrap();
        assert_eq!(listed.as_array().map(Vec::len), Some(1));
        assert_eq!(listed[0]["link"]["name"], "Shop");
        assert!(dispatch(
            &studio,
            "connections.save",
            &json!({ "link": { "name": "x", "driver": "oracle", "host": "h" } })
        )
        .is_err());
        assert!(dispatch(
            &studio,
            "connections.save",
            &json!({ "link": { "name": " ", "driver": "mysql", "host": "h" } })
        )
        .is_err());
        assert!(dispatch(
            &studio,
            "connections.save",
            &json!({ "link": { "name": "Shop", "driver": "mysql", "host": "h" } })
        )
        .is_err());
        assert_eq!(
            dispatch(
                &studio,
                "connections.forget",
                &json!({ "path": renamed["path"] })
            )
            .unwrap(),
            json!({ "name": "Shop" })
        );
        assert!(dispatch(
            &studio,
            "connections.forget",
            &json!({ "path": renamed["path"] })
        )
        .is_err());
        assert_eq!(
            dispatch(&studio, "connections.list", &Value::Null).unwrap(),
            json!([])
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
