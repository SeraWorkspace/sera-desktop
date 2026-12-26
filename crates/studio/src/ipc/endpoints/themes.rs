use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use sera_desktop_core::plugin::{self, Plugin};

use crate::{
    images::pictures::Gallery,
    ipc::{arg, Endpoint, Fault},
    Studio,
};

const FOLDER: &str = "themes";
const EXTENSION: &str = "json";
const APART: [&str; 1] = ["app"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Theme {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default = "Theme::style")]
    pub kind: String,
    #[serde(default)]
    pub values: Map<String, Value>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plugin: String,
}

impl Theme {
    fn style() -> String {
        "theme".into()
    }

    fn slug(name: &str) -> String {
        let slug: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        slug.split('-')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    }

    fn named(mut self) -> Result<Self, Fault> {
        self.name = self.name.trim().to_owned();
        let named = Self::slug(&self.name);
        self.id = match APART.contains(&self.kind.as_str()) && !named.is_empty() {
            true => Self::slug(&format!("{} {named}", self.kind)),
            false => named,
        };
        match self.id.is_empty() {
            true => Err(Fault::new("a theme needs a name")),
            false => Ok(self),
        }
    }

    fn read(path: &Path) -> Result<Self, Fault> {
        let text = std::fs::read_to_string(path)?;
        let theme: Self =
            serde_json::from_str(&text).map_err(|e| Fault::new(format!("theme: {e}")))?;
        theme.named()
    }

    fn contributed(plugin: &Plugin, item: &Value) -> Option<Self> {
        let theme: Self = serde_json::from_value(item.clone()).ok()?;
        Self {
            plugin: plugin.manifest.name.clone(),
            ..theme
        }
        .named()
        .ok()
    }

    fn write(&self, path: &Path) -> Result<(), Fault> {
        let text = serde_json::to_string_pretty(self).map_err(|e| Fault::new(e.to_string()))?;
        std::fs::write(path, text)?;
        Ok(())
    }
}

fn folder(studio: &Studio) -> PathBuf {
    studio.settings.directory().join(FOLDER)
}

fn file(studio: &Studio, id: &str) -> PathBuf {
    folder(studio).join(format!("{id}.{EXTENSION}"))
}

fn shelf(studio: &Studio) -> Vec<Theme> {
    let mut themes: Vec<Theme> = std::fs::read_dir(folder(studio))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|path| Theme::read(&path).ok())
        .collect();
    let saved: Vec<String> = themes.iter().map(|t| t.id.clone()).collect();
    themes.extend(
        plugin::contributions("themes")
            .into_iter()
            .filter_map(|(owner, _, item)| Theme::contributed(owner, item))
            .filter(|theme| !saved.contains(&theme.id)),
    );
    themes.sort_by_key(|t| t.name.to_lowercase());
    themes
}

fn keep(studio: &Studio, theme: Theme) -> Result<Value, Fault> {
    let mut theme = theme.named()?;
    Gallery::of(&studio.settings).absorb(&mut theme.values)?;
    std::fs::create_dir_all(folder(studio))?;
    theme.write(&file(studio, &theme.id))?;
    Ok(json!({ "theme": theme, "themes": shelf(studio) }))
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!(shelf(studio)))
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    keep(studio, arg(args, "theme")?)
}

fn remove(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id = Theme::slug(&arg::<String>(args, "id")?);
    let path = file(studio, &id);
    if !path.is_file() {
        return Err(Fault::new("this theme is not saved"));
    }
    std::fs::remove_file(path)?;
    Ok(json!(shelf(studio)))
}

fn import(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    keep(studio, Theme::read(&arg::<PathBuf>(args, "path")?)?)
}

fn export(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let mut theme = arg::<Theme>(args, "theme")?.named()?;
    Gallery::of(&studio.settings).inline(&mut theme.values);
    theme.write(&path)?;
    Ok(json!({ "path": path }))
}

inventory::submit! { Endpoint("themes.list", list) }
inventory::submit! { Endpoint("themes.save", save) }
inventory::submit! { Endpoint("themes.remove", remove) }
inventory::submit! { Endpoint("themes.import", import) }
inventory::submit! { Endpoint("themes.export", export) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn studio(dir: &Path) -> Studio {
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        studio
    }

    #[test]
    fn saves_lists_exports_imports_and_removes_themes() {
        let dir = std::env::temp_dir().join(format!("sera-themes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = studio(&dir);
        let theme =
            json!({ "name": "  Ocean Blue ", "kind": "brand", "values": { "palette": ["#0af"] } });
        let saved = dispatch(&studio, "themes.save", &json!({ "theme": theme })).unwrap();
        assert_eq!(saved["theme"]["id"], "ocean-blue");
        assert_eq!(saved["themes"].as_array().unwrap().len(), 1);
        let shared = dir.join("shared.json");
        dispatch(
            &studio,
            "themes.export",
            &json!({ "theme": saved["theme"], "path": shared }),
        )
        .unwrap();
        dispatch(&studio, "themes.remove", &json!({ "id": "ocean-blue" })).unwrap();
        assert_eq!(
            dispatch(&studio, "themes.list", &Value::Null).unwrap(),
            json!([])
        );
        let imported = dispatch(&studio, "themes.import", &json!({ "path": shared })).unwrap();
        assert_eq!(imported["theme"]["kind"], "brand");
        assert_eq!(imported["theme"]["values"]["palette"][0], "#0af");
        assert!(dispatch(&studio, "themes.save", &json!({ "theme": { "name": " " } })).is_err());
        let app = json!({ "name": "Ocean Blue", "kind": "app", "values": { "backdropBlur": 4 } });
        let apart = dispatch(&studio, "themes.save", &json!({ "theme": app })).unwrap();
        assert_eq!(apart["theme"]["id"], "app-ocean-blue");
        assert_eq!(apart["themes"].as_array().unwrap().len(), 2);
        assert!(dispatch(
            &studio,
            "themes.save",
            &json!({ "theme": { "name": " ", "kind": "app" } })
        )
        .is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn shares_app_themes_with_their_background_picture() {
        let dir = std::env::temp_dir().join(format!("sera-themes-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let home = studio(&dir);
        let gif = "data:image/gif;base64,R0lGODlhAQABAAAAACw=";
        let theme = json!({ "name": "Dusk", "kind": "app", "values": { "backdrop": gif } });
        let saved = dispatch(&home, "themes.save", &json!({ "theme": theme })).unwrap();
        let reference = saved["theme"]["values"]["backdrop"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(reference.starts_with("picture:"));
        let shared = dir.join("dusk.json");
        dispatch(
            &home,
            "themes.export",
            &json!({ "theme": saved["theme"], "path": shared }),
        )
        .unwrap();
        assert!(std::fs::read_to_string(&shared).unwrap().contains(gif));
        let other = studio(&dir.join("elsewhere"));
        let imported = dispatch(&other, "themes.import", &json!({ "path": shared })).unwrap();
        assert_eq!(imported["theme"]["values"]["backdrop"], json!(reference));
        let read = dispatch(&other, "pictures.read", &json!({ "reference": reference })).unwrap();
        assert_eq!(read["url"], gif);
        std::fs::remove_dir_all(dir).ok();
    }
}
