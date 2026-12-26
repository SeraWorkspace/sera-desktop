use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use sera_desktop_core::{canvas::Canvas, look::Look, paint::Rule};

use crate::{
    ipc::endpoints::{processes::Step, scripts::Pipeline},
    Fault,
};

pub const EXTENSION: &str = "sera";
const FORMAT: &str = "sera-project";
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    File(String),
    Sample(String),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    #[serde(flatten)]
    pub origin: Origin,
    #[serde(default, alias = "sheet", skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processes: Vec<Step>,
    #[serde(default, skip_serializing_if = "Pipeline::is_empty")]
    pub pipeline: Pipeline,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formats: BTreeMap<String, Look>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub paints: BTreeMap<String, Vec<Rule>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tab {
    pub dataset: usize,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub chart: Value,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tile {
    pub dataset: usize,
    #[serde(default)]
    pub chart: Value,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Project {
    pub format: String,
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<usize>,
    #[serde(default)]
    pub chart: Value,
    #[serde(default)]
    pub datasets: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<Tab>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub themes: Vec<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub board: Vec<Tile>,
    #[serde(default, skip_serializing_if = "Canvas::is_empty")]
    pub canvas: Canvas,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<Filter>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Filter {
    pub column: String,
    pub values: Vec<String>,
}

impl Project {
    pub fn new(datasets: Vec<Entry>, active: Option<usize>, chart: Value) -> Self {
        Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            active,
            chart,
            datasets,
            tabs: Vec::new(),
            tab: None,
            themes: Vec::new(),
            board: Vec::new(),
            canvas: Canvas::default(),
            filters: Vec::new(),
        }
    }

    pub fn with_tabs(self, tabs: Vec<Tab>, tab: Option<usize>) -> Self {
        Self { tabs, tab, ..self }
    }

    pub fn with_themes(self, themes: Vec<Value>) -> Self {
        Self { themes, ..self }
    }

    pub fn with_board(self, board: Vec<Tile>) -> Self {
        Self { board, ..self }
    }

    pub fn with_canvas(self, canvas: Canvas) -> Self {
        Self { canvas, ..self }
    }

    pub fn with_filters(self, filters: Vec<Filter>) -> Self {
        Self { filters, ..self }
    }

    pub fn parse(text: &str) -> Result<Self, Fault> {
        let project: Self =
            serde_json::from_str(text).map_err(|e| Fault::new(format!("project: {e}")))?;
        if project.format != FORMAT {
            return Err(Fault::new("this file is not a Sera project"));
        }
        if project.version > VERSION {
            return Err(Fault::new(format!(
                "this project was saved by a newer Sera Desktop (format {}), please update",
                project.version
            )));
        }
        Ok(project)
    }

    pub fn text(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_default();
        text.push('\n');
        text
    }
}

pub fn relative(base: &Path, path: &Path) -> String {
    let from: Vec<Component> = base.components().collect();
    let to: Vec<Component> = path.components().collect();
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let rooted = |parts: &[Component]| {
        parts
            .iter()
            .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
    };
    if shared == 0 || rooted(&from[shared..]) || rooted(&to[shared..]) {
        return path.to_string_lossy().replace('\\', "/");
    }
    std::iter::repeat("..".to_owned())
        .take(from.len() - shared)
        .chain(
            to[shared..]
                .iter()
                .map(|c| c.as_os_str().to_string_lossy().into_owned()),
        )
        .collect::<Vec<_>>()
        .join("/")
}

const DEPTH: usize = 4;

pub fn search(folder: &Path, name: &std::ffi::OsStr) -> Option<PathBuf> {
    fn walk(folder: &Path, name: &std::ffi::OsStr, depth: usize) -> Option<PathBuf> {
        let mut entries: Vec<_> = std::fs::read_dir(folder).ok()?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        let (dirs, files): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .partition(|e| e.file_type().is_ok_and(|t| t.is_dir()));
        files
            .iter()
            .find(|e| e.file_name() == name)
            .map(|e| e.path())
            .or_else(|| match depth {
                0 => None,
                _ => dirs.iter().find_map(|d| walk(&d.path(), name, depth - 1)),
            })
    }
    walk(folder, name, DEPTH)
}

pub fn resolve(base: &Path, stored: &str) -> PathBuf {
    let path = Path::new(stored);
    match path.is_absolute() {
        true => path.to_owned(),
        false => base.join(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stores_paths_relative_to_the_project_folder() {
        let base = std::env::temp_dir().join("projects").join("q3");
        assert_eq!(
            relative(&base, &base.join("data").join("sales.csv")),
            "data/sales.csv"
        );
        assert_eq!(
            relative(&base, &base.parent().unwrap().join("shared").join("fx.csv")),
            "../shared/fx.csv"
        );
        let stored = relative(&base, &base.join("..").join("x.csv"));
        assert_eq!(resolve(&base, &stored), base.join("..").join("x.csv"));
        assert_eq!(
            resolve(&base, "data/sales.csv"),
            base.join("data/sales.csv")
        );
    }

    #[cfg(windows)]
    #[test]
    fn keeps_other_drives_absolute() {
        assert_eq!(
            relative(Path::new(r"C:\work"), Path::new(r"D:\data\a.csv")),
            "D:/data/a.csv"
        );
        assert_eq!(
            resolve(Path::new(r"C:\work"), "D:/data/a.csv"),
            PathBuf::from("D:/data/a.csv")
        );
    }

    #[test]
    fn finds_a_moved_file_by_name_below_the_project_folder() {
        let base = std::env::temp_dir().join(format!("sera-search-{}", std::process::id()));
        let deep = base.join("archive").join("2026");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(base.join(".git")).unwrap();
        std::fs::write(base.join(".git").join("sales.csv"), "x").unwrap();
        std::fs::write(deep.join("sales.csv"), "x").unwrap();
        assert_eq!(
            search(&base, "sales.csv".as_ref()),
            Some(deep.join("sales.csv"))
        );
        assert_eq!(search(&base, "absent.csv".as_ref()), None);
    }

    #[test]
    fn round_trips_and_rejects_foreign_or_newer_files() {
        let project = Project::new(
            vec![
                Entry {
                    origin: Origin::File("data/sales.csv".into()),
                    section: None,
                    processes: Vec::new(),
                    pipeline: Pipeline::default(),
                    paints: BTreeMap::new(),
                    formats: BTreeMap::from([(
                        "sales".to_string(),
                        Look {
                            style: "percent".into(),
                            ..Look::default()
                        },
                    )]),
                },
                Entry {
                    origin: Origin::Sample("retail".into()),
                    section: None,
                    processes: Vec::new(),
                    pipeline: Pipeline::default(),
                    formats: BTreeMap::new(),
                    paints: BTreeMap::new(),
                },
            ],
            Some(1),
            json!({ "family": "bar", "title": "Q3" }),
        );
        let text = project.text();
        assert!(!text.contains("tabs"));
        assert!(text.contains("\"file\": \"data/sales.csv\""));
        assert!(text.contains("\"style\": \"percent\""));
        assert!(text.contains("\"sample\": \"retail\""));
        assert!(!text.contains("processes") && !text.contains("pipeline"));
        assert_eq!(Project::parse(&text).unwrap(), project);
        let tabbed = project.with_tabs(
            vec![Tab {
                dataset: 1,
                mode: "chart".into(),
                chart: json!({ "family": "pie" }),
            }],
            Some(0),
        );
        assert_eq!(Project::parse(&tabbed.text()).unwrap(), tabbed);
        assert!(Project::parse(r#"{"format":"other","version":1}"#).is_err());
        assert!(Project::parse(r#"{"format":"sera-project","version":99}"#)
            .unwrap_err()
            .to_string()
            .contains("newer"));
    }
}
