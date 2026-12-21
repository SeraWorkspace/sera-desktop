use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub function: String,
    pub title: String,
    pub description: String,
    pub extensions: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub sources: Vec<Entry>,
    pub transforms: Vec<Entry>,
    pub exporters: Vec<Entry>,
    pub commands: Vec<Entry>,
}

pub const KINDS: [(&str, Option<usize>); 4] = [
    ("sources", Some(1)),
    ("transforms", None),
    ("exporters", Some(1)),
    ("commands", Some(0)),
];

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_owned()
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    let items = match value.get(key) {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).collect(),
        Some(Value::String(item)) => vec![item.as_str()],
        _ => Vec::new(),
    };
    items
        .into_iter()
        .map(|item| item.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|item| !item.is_empty())
        .collect()
}

impl Entry {
    fn parse(value: &Value) -> Result<Self, String> {
        let function = text(value, "function");
        if function.is_empty() || !function.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(format!("`{function}` is not a function name"));
        }
        let extensions = [texts(value, "extensions"), texts(value, "extension")].concat();
        Ok(Self {
            title: Some(text(value, "title"))
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| function.clone()),
            description: text(value, "description"),
            function,
            extensions,
        })
    }
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, String> {
        let value: Value =
            serde_json::from_str(json).map_err(|error| format!("plugin.json: {error}"))?;
        let name = text(&value, "name");
        if name.is_empty() {
            return Err("plugin.json needs a name".into());
        }
        let entries = |kind: &str| -> Result<Vec<Entry>, String> {
            value
                .get(kind)
                .and_then(Value::as_array)
                .map(|items| items.iter().map(Entry::parse).collect())
                .unwrap_or_else(|| Ok(Vec::new()))
                .map_err(|error| format!("plugin.json {kind}: {error}"))
        };
        let manifest = Self {
            version: text(&value, "version"),
            description: text(&value, "description"),
            sources: entries("sources")?,
            transforms: entries("transforms")?,
            exporters: entries("exporters")?,
            commands: entries("commands")?,
            name,
        };
        manifest
            .sources
            .iter()
            .chain(&manifest.exporters)
            .find(|entry| entry.extensions.is_empty())
            .map_or(Ok(manifest.clone()), |entry| {
                Err(format!(
                    "plugin.json: {} needs a file extension",
                    entry.function
                ))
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
}
