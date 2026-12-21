mod manifest;

use std::{
    collections::HashSet,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{RwLock, RwLockReadGuard},
};

use crate::{
    command::{Command, Group},
    script::{self, Frame, Limits},
    sink::Sink,
    source::{Source, SourceError},
    store::Table,
};

pub use manifest::{Entry, Manifest, KINDS};

pub const MANIFEST: &str = "plugin.json";
pub const CODE: &str = "main.rhai";
const ORDER: u8 = 100;

#[derive(Debug)]
pub struct Plugin {
    pub folder: PathBuf,
    pub manifest: Manifest,
    pub code: String,
}

struct Reader {
    plugin: &'static Plugin,
    id: &'static str,
    extensions: &'static [&'static str],
    function: &'static str,
}

struct Installed {
    plugin: &'static Plugin,
    sources: Vec<&'static dyn Source>,
    sinks: Vec<&'static Sink>,
    commands: Vec<&'static Command>,
}

static INSTALLED: RwLock<Vec<Installed>> = RwLock::new(Vec::new());

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn listed() -> RwLockReadGuard<'static, Vec<Installed>> {
    INSTALLED
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn gather<T>(pick: impl Fn(&Installed) -> Vec<T>) -> Vec<T> {
    listed().iter().flat_map(pick).collect()
}

pub fn installed() -> Vec<&'static Plugin> {
    gather(|installed| vec![installed.plugin])
}

pub fn sources() -> Vec<&'static dyn Source> {
    gather(|installed| installed.sources.clone())
}

pub fn sinks() -> Vec<&'static Sink> {
    gather(|installed| installed.sinks.clone())
}

pub fn commands() -> Vec<&'static Command> {
    gather(|installed| installed.commands.clone())
}

impl Plugin {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            std::fs::read_to_string(folder.join(name)).map_err(|error| format!("{name}: {error}"))
        };
        let plugin = Self {
            manifest: Manifest::parse(&read(MANIFEST)?)?,
            code: read(CODE)?,
            folder: folder.to_owned(),
        };
        plugin.check().map(|_| plugin)
    }

    fn check(&self) -> Result<(), String> {
        let ast = script::compile(&self.code).map_err(|fault| format!("{CODE} {fault}"))?;
        let defined: HashSet<_> = ast
            .iter_functions()
            .map(|f| (f.name.to_owned(), f.params.len()))
            .collect();
        let named: HashSet<_> = defined.iter().map(|(name, _)| name.as_str()).collect();
        self.manifest
            .entries()
            .find(|(entry, arity)| match arity {
                Some(arity) => !defined.contains(&(entry.function.clone(), *arity)),
                None => !named.contains(entry.function.as_str()),
            })
            .map_or(Ok(()), |(entry, arity)| {
                Err(format!(
                    "{CODE} has no function {}{}",
                    entry.function,
                    arity.map_or(String::new(), |n| format!(" taking {n} argument(s)"))
                ))
            })
    }

    pub fn slug(&self) -> String {
        self.manifest
            .name
            .chars()
            .map(|c| match c.is_alphanumeric() {
                true => c.to_ascii_lowercase(),
                false => '-',
            })
            .collect()
    }

    pub fn command(&self, entry: &Entry) -> String {
        format!("plugin.{}.{}", self.slug(), entry.function)
    }

    fn failed(&self, fault: script::Fault) -> String {
        format!("{} plugin, {fault}", self.manifest.name)
    }

    fn read(&self, function: &str, bytes: &[u8]) -> Result<Table, SourceError> {
        let text = String::from_utf8_lossy(bytes).into_owned();
        script::call(&self.code, function, (text,), Limits::default())
            .map_err(|fault| SourceError::Malformed(self.failed(fault)))?
            .try_cast::<Frame>()
            .map(|frame| Table::clone(frame.table()))
            .ok_or_else(|| {
                SourceError::Malformed(format!(
                    "{} plugin, {function} must return a table built with table_of",
                    self.manifest.name
                ))
            })
    }

    fn export(&self, function: &str, table: &Table, out: &mut dyn Write) -> io::Result<()> {
        let frame = Frame::new(table.clone());
        let text = script::call(&self.code, function, (frame,), Limits::default())
            .map_err(|fault| io::Error::other(self.failed(fault)))?;
        out.write_all(text.to_string().as_bytes())
    }
}

impl Source for Reader {
    fn id(&self) -> &'static str {
        self.id
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.extensions
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        self.plugin.read(self.function, bytes)
    }
}

fn reader(plugin: &'static Plugin, entry: &'static Entry) -> &'static dyn Source {
    let extensions: Vec<_> = entry.extensions.iter().map(|e| leak(e)).collect();
    Box::leak(Box::new(Reader {
        plugin,
        id: leak(&format!("{}.{}", plugin.slug(), entry.function)),
        extensions: Box::leak(extensions.into_boxed_slice()),
        function: &entry.function,
    }))
}

fn writers(plugin: &'static Plugin, entry: &'static Entry) -> Vec<&'static Sink> {
    let function: &'static str = &entry.function;
    let writer: &'static (dyn Fn(&Table, &mut dyn Write) -> io::Result<()> + Sync) =
        Box::leak(Box::new(move |table: &Table, out: &mut dyn Write| {
            plugin.export(function, table, out)
        }));
    entry
        .extensions
        .iter()
        .map(|extension| &*Box::leak(Box::new(Sink(leak(extension), &entry.title, writer))))
        .collect()
}

fn command(plugin: &'static Plugin, (at, entry): (usize, &'static Entry)) -> &'static Command {
    Box::leak(Box::new(Command(
        leak(&plugin.command(entry)),
        Group::Data,
        ORDER.saturating_add(at as u8),
        &entry.title,
        None,
    )))
}

pub fn install(plugin: Plugin) -> &'static Plugin {
    let plugin: &'static Plugin = Box::leak(Box::new(plugin));
    let manifest = &plugin.manifest;
    let installed = Installed {
        plugin,
        sources: manifest.sources.iter().map(|e| reader(plugin, e)).collect(),
        sinks: manifest
            .exporters
            .iter()
            .flat_map(|e| writers(plugin, e))
            .collect(),
        commands: manifest
            .commands
            .iter()
            .enumerate()
            .map(|entry| command(plugin, entry))
            .collect(),
    };
    INSTALLED
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(installed);
    plugin
}

pub fn folders(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<_> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(MANIFEST).is_file())
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        script::{run, Script},
        sink, source,
    };

    const PLUGIN: &str = r#"{
        "name": "Pipes",
        "version": "1.0.0",
        "sources": [{ "extensions": ["pipes"], "function": "read" }],
        "transforms": [{ "function": "double", "title": "table.double(\"column\")" }],
        "exporters": [{ "extension": "pipes", "title": "Pipe separated", "function": "write" }],
        "commands": [{ "function": "tidy", "title": "Tidy names" }]
    }"#;

    const CODE: &str = r#"
        fn read(text) {
            let lines = text.split("\n");
            let rows = [];
            for line in lines { if line != "" { rows.push(line.split("|")); } }
            let names = rows.remove(0);
            table_of(names, rows)
        }
        fn double(name) { this.map(name, |v| v * 2.0); }
        fn tidy() { this.lower("name"); }
        fn write(table) {
            let out = "";
            for name in table.columns { out += name + "|"; }
            out + "\n"
        }
    "#;

    fn folder(name: &str, manifest: &str, code: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-plugin-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MANIFEST), manifest).unwrap();
        std::fs::write(folder.join(super::CODE), code).unwrap();
        folder
    }

    #[test]
    fn a_plugin_adds_a_source_a_transform_an_exporter_and_a_command() {
        let plugin = install(Plugin::load(&folder("pipes", PLUGIN, CODE)).unwrap());
        let file = plugin.folder.join("sales.pipes");
        std::fs::write(&file, "name|sales\nNORTH|2\nSouth|5\n").unwrap();
        let table = source::open(&file).unwrap();
        assert_eq!(table.shape(), (2, 2));
        let script = Script {
            name: "x".into(),
            code: "table.double(\"sales\"); table.tidy();".into(),
            enabled: true,
        };
        let changed = run(&table, &[script], Limits::default()).table.unwrap();
        assert_eq!(
            changed.row(0).map(|c| c.to_string()).collect::<Vec<_>>(),
            ["north", "4"]
        );
        let written = sink::find("pipes").unwrap().bytes(&changed).unwrap();
        assert_eq!(String::from_utf8(written).unwrap(), "name|sales|\n");
        assert!(crate::command::find("plugin.pipes.tidy").is_some());
        assert!(installed().iter().any(|p| p.manifest.name == "Pipes"));
    }

    #[test]
    fn broken_plugins_explain_what_is_wrong() {
        let missing = folder("missing", PLUGIN, "fn read(text) { text }");
        assert!(Plugin::load(&missing).unwrap_err().contains("double"));
        let syntax = folder("syntax", PLUGIN, "fn read(text) {");
        assert!(Plugin::load(&syntax).unwrap_err().contains("line"));
        let nameless = folder("nameless", "{}", CODE);
        assert!(Plugin::load(&nameless).unwrap_err().contains("name"));
    }
}
