use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

use sera_desktop_core::plugin::{
    self, archive,
    catalog::{self, Catalog, Listing},
    Plugin,
};

use super::{guard, other, Plugins};
use crate::{download, Settings};

pub const ADDRESS: &str =
    "https://raw.githubusercontent.com/SeraWorkspace/sera-desktop/main/docs/plugins/catalog/index.json";
pub const KIND: &str = "catalog";
const KEY: &str = "pluginsCatalog";
const FRESH: Duration = Duration::from_secs(600);
const PICTURE: u64 = 4 * 1024 * 1024;
const PICTURES: [(&str, &str); 5] = [
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
];

pub struct Shelf {
    pub address: String,
    pub catalog: Catalog,
    read: Instant,
}

fn web(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

fn fetch(address: &str, limit: u64) -> Result<Vec<u8>, String> {
    match web(address) {
        true => download::bytes(address, limit),
        false => fs::read(address).map_err(|error| format!("{address}: {error}")),
    }
}

fn picture(index: &str, address: &str) -> Option<String> {
    let found = catalog::resolve(index, address);
    if web(&found) {
        return Some(found);
    }
    let extension = Path::new(&found)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    let (_, mime) = PICTURES.iter().find(|(known, _)| *known == extension)?;
    let bytes = fetch(&found, PICTURE).ok()?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

impl Plugins {
    pub fn catalog_address(settings: &Settings) -> String {
        settings
            .get(KEY)
            .and_then(|value| value.as_str().map(str::trim).map(str::to_owned))
            .filter(|address| !address.is_empty())
            .unwrap_or_else(|| ADDRESS.to_owned())
    }

    pub fn point(&self, settings: &Settings, address: &str) -> io::Result<()> {
        let address = address.trim();
        settings.set(
            KEY,
            match address == ADDRESS {
                true => Value::Null,
                false => json!(address),
            },
        )?;
        *guard(&self.2) = None;
        Ok(())
    }

    pub fn browse<T>(
        &self,
        settings: &Settings,
        fresh: bool,
        read: impl FnOnce(&Shelf) -> T,
    ) -> io::Result<T> {
        let address = Self::catalog_address(settings);
        let mut shelf = guard(&self.2);
        let stale = shelf.as_ref().map_or(true, |kept| {
            fresh || kept.address != address || kept.read.elapsed() > FRESH
        });
        if stale {
            let bytes = fetch(&address, archive::LIMIT).map_err(other)?;
            let catalog = Catalog::parse(&String::from_utf8_lossy(&bytes)).map_err(other)?;
            *shelf = Some(Shelf {
                address,
                catalog,
                read: Instant::now(),
            });
        }
        Ok(read(shelf.as_ref().expect("a catalog was just read")))
    }

    pub fn get(&self, settings: &Settings, id: &str) -> io::Result<String> {
        let (address, listing) = self.browse(settings, false, |shelf| {
            (shelf.address.clone(), shelf.catalog.find(id).cloned())
        })?;
        let listing = listing
            .ok_or_else(|| other(format!("the catalog does not list a plugin named {id}")))?;
        if !listing.compatible() {
            return Err(other(format!(
                "{} {} needs a newer Sera Desktop",
                listing.name, listing.version
            )));
        }
        let download = catalog::resolve(&address, &listing.download);
        self.stage(
            settings,
            |into| unpacked(&listing, &download, into),
            json!({ "kind": KIND, "from": download, "id": listing.id, "sha256": listing.sha256, "catalog": address }),
        )
    }

    pub fn described(shelf: &Shelf, listing: &Listing, installed: Option<&str>) -> Value {
        json!({
            "id": listing.id,
            "name": listing.name,
            "version": listing.version.to_string(),
            "api": listing.api.as_ref().map(ToString::to_string),
            "description": listing.description,
            "author": listing.author,
            "license": listing.license,
            "homepage": listing.homepage,
            "category": listing.category,
            "keywords": listing.keywords,
            "capabilities": listing.capabilities.iter().map(|id| json!({
                "id": id,
                "title": plugin::capability::find(id).map_or(id.as_str(), |c| c.title()),
                "description": plugin::capability::find(id).map_or("", |c| c.description()),
            })).collect::<Vec<_>>(),
            "icon": Some(&listing.icon).filter(|icon| !icon.is_empty()).and_then(|icon| picture(&shelf.address, icon)),
            "screenshots": listing.screenshots.iter().filter_map(|shot| picture(&shelf.address, shot)).collect::<Vec<_>>(),
            "sha256": listing.sha256,
            "installed": installed,
            "standing": listing.standing(installed).name(),
        })
    }
}

fn unpacked(listing: &Listing, download: &str, into: &Path) -> Result<std::path::PathBuf, String> {
    let bytes = fetch(download, archive::LIMIT)?;
    listing
        .verify(&bytes)
        .map_err(|problem| problem.to_string())?;
    let root = archive::unpack(&bytes, into).map_err(|problem| problem.to_string())?;
    let plugin = Plugin::load(&root).map_err(|problem| problem.to_string())?;
    listing
        .agrees(&plugin.manifest)
        .map_err(|problem| problem.to_string())?;
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ipc::dispatch, Studio};

    fn packed(root: &Path, version: &str, capabilities: &str) -> Vec<u8> {
        let source = root.join(format!("source-{version}"));
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join(plugin::MANIFEST),
            format!(
                r#"{{ "id": "shelf-tidy", "name": "Tidy", "version": "{version}", "api": "^2", "capabilities": [{capabilities}], "commands": [{{ "function": "tidy" }}] }}"#
            ),
        )
        .unwrap();
        fs::write(
            source.join(plugin::CODE),
            "fn tidy() { this.lower(\"name\"); }",
        )
        .unwrap();
        archive::pack(&source).unwrap()
    }

    fn listed(root: &Path, version: &str, bytes: &[u8], capabilities: &str) {
        let name = format!("tidy-{version}.seraplugin");
        fs::create_dir_all(root.join("archives")).unwrap();
        fs::write(root.join("archives").join(&name), bytes).unwrap();
        fs::write(
            root.join("shot.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        )
        .unwrap();
        fs::write(
            root.join(catalog::INDEX),
            format!(
                r#"{{ "format": 1, "plugins": [{{ "id": "shelf-tidy", "name": "Tidy", "version": "{version}", "api": "^2", "category": "Cleaning", "capabilities": [{capabilities}], "screenshots": ["shot.svg"], "download": "archives/{name}", "sha256": "{}" }}] }}"#,
                archive::sha256(bytes)
            ),
        )
        .unwrap();
    }

    #[test]
    fn installs_and_updates_from_a_catalog_and_refuses_tampered_archives() {
        let _serial = super::super::tests::serial();
        let root = std::env::temp_dir().join(format!("sera-shelf-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let shelf = root.join("catalog");
        listed(&shelf, "1.0.0", &packed(&root, "1.0.0", ""), "");
        let studio = Studio::default();
        studio
            .settings
            .attach(&root.join("config").join("settings.json"));
        let call = |endpoint: &str, args: Value| dispatch(&studio, endpoint, &args);
        let index = shelf.join(catalog::INDEX).to_string_lossy().into_owned();
        call("plugins.point", json!({ "address": index })).unwrap();
        let browsed = call("plugins.catalog", json!({})).unwrap();
        let first = &browsed["plugins"][0];
        assert_eq!(
            (first["standing"].as_str(), first["installed"].as_str()),
            (Some("new"), None)
        );
        assert!(first["screenshots"][0]
            .as_str()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,"));
        assert_eq!(browsed["categories"], json!(["Cleaning"]));
        let got = call("plugins.get", json!({ "id": "shelf-tidy" })).unwrap();
        assert_eq!(got["plugin"]["version"], "1.0.0");
        assert_eq!(got["plugin"]["origin"]["kind"], KIND);
        assert!(plugin::find("shelf-tidy").is_some());
        listed(&shelf, "1.1.0", &packed(&root, "1.1.0", ""), "");
        let browsed = call("plugins.catalog", json!({ "fresh": true })).unwrap();
        assert_eq!(browsed["plugins"][0]["standing"], "update");
        let updated = call("plugins.update", json!({ "id": "shelf-tidy" })).unwrap();
        assert_eq!(updated["plugin"]["version"], "1.1.0");
        let mut tampered = packed(&root, "1.2.0", "");
        listed(&shelf, "1.2.0", &tampered, "");
        tampered.push(0);
        fs::write(
            shelf.join("archives").join("tidy-1.2.0.seraplugin"),
            &tampered,
        )
        .unwrap();
        call("plugins.catalog", json!({ "fresh": true })).unwrap();
        let refused = call("plugins.get", json!({ "id": "shelf-tidy" })).unwrap_err();
        assert!(refused.to_string().contains("checksum"));
        listed(&shelf, "1.3.0", &packed(&root, "1.3.0", "\"network\""), "");
        call("plugins.catalog", json!({ "fresh": true })).unwrap();
        let hidden = call("plugins.get", json!({ "id": "shelf-tidy" })).unwrap_err();
        assert!(hidden.to_string().contains("capabilities"));
        assert_eq!(
            plugin::find("shelf-tidy").unwrap().manifest.version,
            "1.1.0"
        );
        call("plugins.uninstall", json!({ "id": "shelf-tidy" })).unwrap();
    }
}
