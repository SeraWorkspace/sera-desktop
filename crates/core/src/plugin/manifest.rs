use std::path::{Component, Path};

use semver::{Version, VersionReq};
use serde_json::Value;

use super::{
    capability,
    lines::{shown, Lines},
    point,
    setting::Setting,
    Problem, MANIFEST,
};

pub const API: Version = Version::new(2, 0, 0);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub function: String,
    pub title: String,
    pub description: String,
    pub extensions: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Requirement {
    pub id: String,
    pub range: VersionReq,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: Option<VersionReq>,
    pub description: String,
    pub author: String,
    pub homepage: String,
    pub license: String,
    pub icon: String,
    pub category: String,
    pub keywords: Vec<String>,
    pub capabilities: Vec<String>,
    pub requires: Vec<Requirement>,
    pub settings: Vec<Setting>,
    pub sources: Vec<Entry>,
    pub transforms: Vec<Entry>,
    pub exporters: Vec<Entry>,
    pub commands: Vec<Entry>,
    pub contributes: Vec<(String, Vec<Value>)>,
    pub environment: Environment,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Environment {
    pub frame: String,
    pub packages: Vec<String>,
}

pub const FRAMES: [&str; 2] = ["pandas", "polars"];

impl Environment {
    fn parse(doc: &Doc) -> Result<Self, Problem> {
        let frame = match doc.text("/environment/frame") {
            text if text.is_empty() => FRAMES[0].to_owned(),
            text if FRAMES.contains(&text.as_str()) => text,
            text => {
                return Err(doc.problem(
                    "/environment/frame",
                    format!("`{text}` is not one of {}", FRAMES.join(", ")),
                ))
            }
        };
        let packages = doc.texts("/environment/packages");
        if let Some(at) = packages.iter().position(|package| {
            package.starts_with('-') || package.chars().any(char::is_whitespace)
        }) {
            return Err(doc.problem(
                &format!("/environment/packages/{at}"),
                format!(
                    "`{}` is not a package requirement like pandas>=2",
                    packages[at]
                ),
            ));
        }
        Ok(Self { frame, packages })
    }
}

pub const KINDS: [(&str, Option<usize>); 4] = [
    ("sources", Some(1)),
    ("transforms", None),
    ("exporters", Some(1)),
    ("commands", Some(0)),
];

pub struct Doc {
    file: &'static str,
    root: Value,
    lines: Lines,
}

impl Doc {
    pub fn read(file: &'static str, json: &str) -> Result<Self, Problem> {
        let root: Value = serde_json::from_str(json)
            .map_err(|error| Problem::new(file, Some(error.line()), "", error.to_string()))?;
        Ok(Self {
            file,
            lines: Lines::scan(json),
            root,
        })
    }

    pub fn problem(&self, pointer: &str, message: impl Into<String>) -> Problem {
        Problem::new(
            self.file,
            self.lines.line(pointer),
            &shown(pointer),
            message,
        )
    }

    pub fn value(&self, pointer: &str) -> &Value {
        self.root.pointer(pointer).unwrap_or(&Value::Null)
    }

    pub fn text(&self, pointer: &str) -> String {
        self.value(pointer)
            .as_str()
            .map(str::trim)
            .unwrap_or_default()
            .to_owned()
    }

    pub fn number(&self, pointer: &str) -> Option<f64> {
        self.value(pointer).as_f64()
    }

    pub fn texts(&self, pointer: &str) -> Vec<String> {
        let items = match self.value(pointer) {
            Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
            Value::String(item) => vec![item.as_str()],
            _ => Vec::new(),
        };
        items
            .into_iter()
            .map(|item| item.trim().to_owned())
            .filter(|item| !item.is_empty())
            .collect()
    }

    pub fn pointers(&self, pointer: &str) -> Vec<String> {
        let count = self.value(pointer).as_array().map_or(0, Vec::len);
        (0..count).map(|at| format!("{pointer}/{at}")).collect()
    }

    pub fn each<T>(
        &self,
        pointer: &str,
        parse: impl Fn(&Self, &str) -> Result<T, Problem>,
    ) -> Result<Vec<T>, Problem> {
        self.pointers(pointer)
            .iter()
            .map(|at| parse(self, at))
            .collect()
    }
}

pub(super) fn identifier(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn slug(name: &str) -> String {
    name.chars()
        .map(|c| match c.is_alphanumeric() {
            true => c.to_ascii_lowercase(),
            false => '-',
        })
        .collect()
}

pub(super) fn range(doc: &Doc, pointer: &str) -> Result<Option<VersionReq>, Problem> {
    match doc.text(pointer) {
        text if text.is_empty() => Ok(None),
        text => VersionReq::parse(&text).map(Some).map_err(|error| {
            doc.problem(
                pointer,
                format!("`{text}` is not a version range like ^2 or >=1.2, {error}"),
            )
        }),
    }
}

pub fn loose(version: &str) -> Version {
    Version::parse(version.trim().trim_start_matches('v')).unwrap_or(Version::new(0, 0, 0))
}

impl Entry {
    fn parse(doc: &Doc, pointer: &str) -> Result<Self, Problem> {
        let function = doc.text(&format!("{pointer}/function"));
        if function.is_empty() || !function.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(doc.problem(
                &format!("{pointer}/function"),
                format!("`{function}` is not a function name"),
            ));
        }
        let extensions = ["extensions", "extension"]
            .iter()
            .flat_map(|key| doc.texts(&format!("{pointer}/{key}")))
            .map(|item| item.trim_start_matches('.').to_ascii_lowercase())
            .filter(|item| !item.is_empty())
            .collect();
        Ok(Self {
            title: Some(doc.text(&format!("{pointer}/title")))
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| function.clone()),
            description: doc.text(&format!("{pointer}/description")),
            function,
            extensions,
        })
    }
}

impl Requirement {
    pub fn met(&self, version: &str) -> bool {
        self.range.matches(&loose(version))
    }
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, Problem> {
        let doc = Doc::read(MANIFEST, json)?;
        if !doc.root.is_object() {
            return Err(doc.problem("", "plugin.json must hold an object"));
        }
        let name = doc.text("/name");
        if name.is_empty() {
            return Err(doc.problem("/name", "a plugin needs a name"));
        }
        let manifest = Self {
            id: Some(doc.text("/id"))
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| slug(&name)),
            version: doc.text("/version"),
            api: range(&doc, "/api")?,
            description: doc.text("/description"),
            author: doc.text("/author"),
            homepage: doc.text("/homepage"),
            license: doc.text("/license"),
            icon: doc.text("/icon"),
            category: doc.text("/category"),
            keywords: doc.texts("/keywords"),
            capabilities: doc.texts("/capabilities"),
            requires: Self::requirements(&doc)?,
            settings: doc.each("/settings", Setting::parse)?,
            sources: doc.each("/sources", Entry::parse)?,
            transforms: doc.each("/transforms", Entry::parse)?,
            exporters: doc.each("/exporters", Entry::parse)?,
            commands: doc.each("/commands", Entry::parse)?,
            contributes: Self::contributions(&doc)?,
            environment: Environment::parse(&doc)?,
            name,
        };
        manifest.validate(&doc).map(|_| manifest)
    }

    fn requirements(doc: &Doc) -> Result<Vec<Requirement>, Problem> {
        let Some(map) = doc.value("/requires").as_object() else {
            return Ok(Vec::new());
        };
        map.keys()
            .map(|id| {
                Ok(Requirement {
                    id: id.to_owned(),
                    range: range(doc, &format!("/requires/{id}"))?.unwrap_or_default(),
                })
            })
            .collect()
    }

    fn contributions(doc: &Doc) -> Result<Vec<(String, Vec<Value>)>, Problem> {
        let Some(points) = doc.value("/contributes").as_object() else {
            return Ok(Vec::new());
        };
        points
            .keys()
            .map(|id| {
                let at = format!("/contributes/{id}");
                let found = point::find(id).ok_or_else(|| {
                    let known: Vec<_> = point::all().iter().map(|p| p.id()).collect();
                    doc.problem(
                        &at,
                        format!("no extension point named {id}, use {}", known.join(", ")),
                    )
                })?;
                Ok((
                    id.clone(),
                    doc.each(&at, |doc, item| found.read(doc, item))?,
                ))
            })
            .collect()
    }

    pub fn contributed(&self, id: &str) -> &[Value] {
        self.contributes
            .iter()
            .find(|(point, _)| point == id)
            .map_or(&[], |(_, items)| items.as_slice())
    }

    fn misplaced_contribution(&self) -> Option<(String, String)> {
        self.contributes.iter().find_map(|(id, items)| {
            let point = point::find(id)?;
            items.iter().enumerate().find_map(|(at, item)| {
                point
                    .check(self, item)
                    .map(|message| (format!("/contributes/{id}/{at}"), message))
            })
        })
    }

    fn validate(&self, doc: &Doc) -> Result<(), Problem> {
        [
            self.malformed_id(),
            self.incompatible(),
            self.unversioned(),
            self.outside_icon(),
            self.unknown_capability(),
            self.repeated_setting(),
            self.missing_extension(),
            self.misplaced_contribution(),
        ]
        .into_iter()
        .flatten()
        .next()
        .map_or(Ok(()), |(pointer, message)| {
            Err(doc.problem(&pointer, message))
        })
    }

    fn malformed_id(&self) -> Option<(String, String)> {
        (!identifier(&self.id)).then(|| {
            (
                "/id".into(),
                format!(
                    "`{}` is not an id, use lowercase letters, digits and -",
                    self.id
                ),
            )
        })
    }

    fn incompatible(&self) -> Option<(String, String)> {
        self.api.as_ref().filter(|api| !api.matches(&API)).map(|api| {
            (
                "/api".into(),
                format!("the plugin needs plugin API {api}, this Sera Desktop has {API}: update the plugin or the app"),
            )
        })
    }

    fn unversioned(&self) -> Option<(String, String)> {
        (self.api.is_some() && Version::parse(&self.version).is_err()).then(|| {
            (
                "/version".into(),
                format!("`{}` is not a version like 1.0.0", self.version),
            )
        })
    }

    fn outside_icon(&self) -> Option<(String, String)> {
        (!Path::new(&self.icon)
            .components()
            .all(|part| matches!(part, Component::Normal(_))))
        .then(|| {
            (
                "/icon".into(),
                "the icon must be a file inside the plugin folder".into(),
            )
        })
    }

    fn unknown_capability(&self) -> Option<(String, String)> {
        let known: Vec<_> = capability::all().iter().map(|c| c.id()).collect();
        self.capabilities
            .iter()
            .position(|id| capability::find(id).is_none())
            .map(|at| {
                (
                    format!("/capabilities/{at}"),
                    format!(
                        "no capability named `{}`, use {}",
                        self.capabilities[at],
                        known.join(", ")
                    ),
                )
            })
    }

    fn repeated_setting(&self) -> Option<(String, String)> {
        self.settings
            .iter()
            .enumerate()
            .find(|(at, setting)| self.settings[..*at].iter().any(|s| s.key == setting.key))
            .map(|(at, setting)| {
                (
                    format!("/settings/{at}/key"),
                    format!("two settings are named {}", setting.key),
                )
            })
    }

    fn missing_extension(&self) -> Option<(String, String)> {
        ["sources", "exporters"]
            .iter()
            .flat_map(|kind| {
                self.kind(kind)
                    .iter()
                    .enumerate()
                    .map(move |(at, entry)| (format!("/{kind}/{at}"), entry))
            })
            .find(|(_, entry)| entry.extensions.is_empty())
            .map(|(pointer, entry)| {
                (
                    pointer,
                    format!("{} needs a file extension", entry.function),
                )
            })
    }

    pub fn kind(&self, kind: &str) -> &[Entry] {
        match kind {
            "sources" => &self.sources,
            "transforms" => &self.transforms,
            "exporters" => &self.exporters,
            _ => &self.commands,
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&Entry, Option<usize>)> {
        KINDS
            .iter()
            .flat_map(move |(kind, arity)| self.kind(kind).iter().map(move |entry| (entry, *arity)))
    }

    pub fn wants(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const V2: &str = r##"{
  "id": "pipes",
  "name": "Pipes",
  "version": "1.2.0",
  "api": "^2",
  "author": "Ada",
  "license": "MIT",
  "icon": "icon.svg",
  "capabilities": ["files"],
  "requires": { "units": ">=1.0" },
  "settings": [
    { "key": "delimiter", "type": "text", "default": "|" },
    { "key": "accent", "type": "color", "default": "#3366FF" },
    { "key": "mode", "type": "enum", "options": ["fast", "exact"] }
  ]
}"##;

    #[test]
    fn reads_every_v2_field() {
        let manifest = Manifest::parse(V2).unwrap();
        assert_eq!(manifest.id, "pipes");
        assert_eq!(manifest.api, Some(VersionReq::parse("^2").unwrap()));
        assert_eq!(manifest.author, "Ada");
        assert!(manifest.wants("files"));
        assert!(manifest.requires[0].met("1.4.0"));
        assert!(!manifest.requires[0].met("0.9.0"));
        assert_eq!(manifest.settings[1].default, json!("#3366ff"));
        assert_eq!(manifest.settings[2].default, json!("fast"));
    }

    #[test]
    fn a_v1_manifest_still_loads_with_a_slug_id() {
        let manifest = Manifest::parse(r#"{ "name": "Pipe Tables", "version": "1.0" }"#).unwrap();
        assert_eq!(manifest.id, "pipe-tables");
        assert_eq!(manifest.api, None);
    }

    #[test]
    fn problems_name_the_field_and_its_line() {
        let wrong = |from: &str, to: &str| Manifest::parse(&V2.replace(from, to)).unwrap_err();
        let problem = wrong("\"type\": \"color\"", "\"type\": \"slider\"");
        assert_eq!(
            (problem.line, problem.field.as_str()),
            (Some(13), "settings[1].type")
        );
        let problem = wrong("\"^2\"", "\"^3\"");
        assert_eq!(problem.field, "api");
        assert!(problem.message.contains("2.0.0"));
        let problem = wrong("[\"files\"]", "[\"files\", \"camera\"]");
        assert_eq!(
            (problem.line, problem.field.as_str()),
            (Some(9), "capabilities[1]")
        );
        assert_eq!(wrong("icon.svg", "../x.svg").field, "icon");
        assert_eq!(wrong("1.2.0", "soon").field, "version");
        assert_eq!(
            wrong("\"#3366FF\"", "\"blue\"").field,
            "settings[1].default"
        );
        assert_eq!(
            wrong("\"key\": \"mode\"", "\"key\": \"delimiter\"").field,
            "settings[2].key"
        );
        assert_eq!(
            Manifest::parse("{\n  \"name\": 1,\n").unwrap_err().line,
            Some(3)
        );
    }
}
