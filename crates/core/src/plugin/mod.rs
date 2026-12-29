pub mod archive;
pub mod calls;
pub mod capability;
pub mod catalog;
pub mod check;
pub mod language;
mod lines;
mod manifest;
pub mod point;
mod problem;
pub mod setting;
pub mod template;

use std::{
    any::TypeId,
    cell::RefCell,
    io::{self, Write},
    iter,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{RwLock, RwLockReadGuard, RwLockWriteGuard},
    time::Instant,
};

use rhai::{CallFnOptions, Dynamic, Engine, EvalAltResult, Position, Scope, AST};
use serde_json::{Map, Value};

use crate::{
    command::{Command, Group},
    script::{self, Frame, Limits},
    sink::Sink,
    source::{Source, SourceError},
    store::Table,
};

pub use capability::{fetch_with, Capability, Fetch};
pub use language::{Answer, Call, Language, Runtime};
pub use lines::{shown, Lines};
pub use manifest::{loose, Doc, Entry, Environment, Manifest, Requirement, API, FRAMES, KINDS};
pub use problem::Problem;
pub use setting::Setting;

pub const MANIFEST: &str = "plugin.json";
pub const CODE: &str = "main.rhai";
const ORDER: u8 = 100;
const HOSTED_ARITY: usize = 3;

#[derive(Debug)]
pub struct Plugin {
    pub folder: PathBuf,
    pub manifest: Manifest,
    pub language: &'static Language,
    pub code: String,
    pub granted: Vec<String>,
    pub values: Map<String, Value>,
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

thread_local! {
    static CURRENT: RefCell<Vec<&'static Plugin>> = const { RefCell::new(Vec::new()) };
}

struct Within;

impl Drop for Within {
    fn drop(&mut self) {
        CURRENT.with(|current| current.borrow_mut().pop());
    }
}

fn within<T>(plugin: &'static Plugin, run: impl FnOnce() -> T) -> T {
    CURRENT.with(|current| current.borrow_mut().push(plugin));
    let _within = Within;
    run()
}

pub fn current() -> Option<&'static Plugin> {
    CURRENT.with(|current| current.borrow().last().copied())
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn listed() -> RwLockReadGuard<'static, Vec<Installed>> {
    INSTALLED
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn listing() -> RwLockWriteGuard<'static, Vec<Installed>> {
    INSTALLED
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn gather<T>(pick: impl Fn(&Installed) -> Vec<T>) -> Vec<T> {
    listed().iter().flat_map(pick).collect()
}

pub fn installed() -> Vec<&'static Plugin> {
    gather(|installed| vec![installed.plugin])
}

pub fn find(id: &str) -> Option<&'static Plugin> {
    installed().into_iter().find(|p| p.manifest.id == id)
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
    pub fn load(folder: &Path) -> Result<Self, Problem> {
        let read = |name: &str| {
            std::fs::read_to_string(folder.join(name))
                .map_err(|error| Problem::in_file(name, error.to_string()))
        };
        let manifest = Manifest::parse(&read(MANIFEST)?)?;
        let language = language::of(folder)?;
        let plugin = Self {
            values: setting::values(&manifest.settings, &Map::new()),
            manifest,
            code: read(language.file())?,
            language,
            folder: folder.to_owned(),
            granted: Vec::new(),
        };
        plugin.check().map(|_| plugin)
    }

    pub fn grant(self, granted: &[String]) -> Self {
        Self {
            granted: granted
                .iter()
                .filter(|id| self.manifest.wants(id))
                .cloned()
                .collect(),
            ..self
        }
    }

    pub fn configure(self, given: &Map<String, Value>) -> Self {
        Self {
            values: setting::values(&self.manifest.settings, given),
            ..self
        }
    }

    pub fn allows(&self, capability: &str) -> bool {
        self.granted.iter().any(|id| id == capability)
    }

    fn check(&self) -> Result<(), Problem> {
        let file = self.language.file();
        if let Some(capability) = self
            .language
            .capability()
            .filter(|c| !self.manifest.wants(c))
        {
            return Err(Problem::new(
                MANIFEST,
                None,
                "capabilities",
                format!("a plugin written in {file} must ask for the {capability} capability"),
            ));
        }
        let defined = self
            .language
            .scan(&self.code)
            .map_err(|fault| Problem::new(file, fault.line, "", fault.message))?;
        let has = |name: &str, wanted: Option<usize>| {
            defined.iter().any(|(found, arity)| {
                found == name && (arity.is_none() || wanted.is_none() || *arity == wanted)
            })
        };
        self.manifest
            .entries()
            .find(|(entry, arity)| !has(&entry.function, *arity))
            .map_or(Ok(()), |(entry, arity)| {
                Err(Problem::in_file(
                    file,
                    format!(
                        "has no function {}{}",
                        entry.function,
                        arity.map_or(String::new(), |n| format!(" taking {n} argument(s)"))
                    ),
                ))
            })
    }

    pub fn slug(&self) -> String {
        self.manifest.id.clone()
    }

    pub fn contribution(&self, point: &str, at: usize) -> String {
        format!("plugin.{}.{point}-{at}", self.slug())
    }

    pub fn command(&self, entry: &Entry) -> String {
        format!("plugin.{}.{}", self.slug(), entry.function)
    }

    fn traced<T>(
        &'static self,
        function: &str,
        run: impl FnOnce() -> Result<T, script::Fault>,
    ) -> Result<T, String> {
        let started = Instant::now();
        let result = within(self, run);
        calls::record(
            &self.manifest.id,
            function,
            started.elapsed(),
            result.as_ref().err(),
        );
        result.map_err(|fault| format!("{} plugin, {fault}", self.manifest.name))
    }

    pub fn inspect(&'static self, function: &str, table: &Table) -> Result<Dynamic, String> {
        if self.language.runtime() == Runtime::Hosted {
            return Err(format!(
                "{} plugin, {function} must be written in Rhai to add findings",
                self.manifest.name
            ));
        }
        let frame = Frame::new(table.clone());
        self.traced(function, || {
            script::call(&self.code, function, (frame,), Limits::default())
        })
    }

    pub fn analyse(
        &'static self,
        function: &str,
        table: &Table,
        roles: rhai::Map,
    ) -> Result<Dynamic, String> {
        if self.language.runtime() == Runtime::Hosted {
            return Err(format!(
                "{} plugin, {function} must be written in Rhai to add an analysis",
                self.manifest.name
            ));
        }

        let frame = Frame::new(table.clone());

        self.traced(function, || {
            script::call(&self.code, function, (frame, roles), Limits::default())
        })
    }

    fn hosted(&'static self, function: &str, call: Call<'_>) -> Result<Answer, String> {
        self.traced(function, || language::run(self, function, call))
    }

    fn read(&'static self, function: &str, bytes: &[u8]) -> Result<Table, SourceError> {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let refused = || {
            SourceError::Malformed(format!(
                "{} plugin, {function} must return a table",
                self.manifest.name
            ))
        };
        if self.language.runtime() == Runtime::Hosted {
            return match self.hosted(function, Call::Read(&text)) {
                Ok(Answer::Table(table)) => Ok(table),
                Ok(Answer::Text(_)) => Err(refused()),
                Err(message) => Err(SourceError::Malformed(message)),
            };
        }
        self.traced(function, || {
            script::call(&self.code, function, (text,), Limits::default())
        })
        .map_err(SourceError::Malformed)?
        .try_cast::<Frame>()
        .map(|frame| Table::clone(frame.table()))
        .ok_or_else(refused)
    }

    fn export(&'static self, function: &str, table: &Table, out: &mut dyn Write) -> io::Result<()> {
        let text = match self.language.runtime() {
            Runtime::Hosted => match self.hosted(function, Call::Export(table)) {
                Ok(Answer::Text(text)) => text,
                Ok(Answer::Table(_)) => {
                    return Err(io::Error::other(format!(
                        "{} plugin, {function} must return the file's text",
                        self.manifest.name
                    )))
                }
                Err(message) => return Err(io::Error::other(message)),
            },
            Runtime::Embedded => {
                let frame = Frame::new(table.clone());
                self.traced(function, || {
                    script::call(&self.code, function, (frame,), Limits::default())
                })
                .map_err(io::Error::other)?
                .to_string()
            }
        };
        out.write_all(text.as_bytes())
    }

    fn bind_hosted(&'static self, engine: &mut Engine, function: &str, arity: usize) {
        let types: Vec<TypeId> = iter::once(TypeId::of::<Frame>())
            .chain(iter::repeat(TypeId::of::<Dynamic>()).take(arity))
            .collect();
        let name = function.to_owned();
        engine.register_raw_fn(function, types, move |_, args| {
            let (this, rest) = args.split_first_mut().expect("a bound table");
            let given: Vec<Value> = rest.iter().map(|arg| plain(arg)).collect();
            let table = this
                .clone()
                .try_cast::<Frame>()
                .map(|frame| Table::clone(frame.table()))
                .unwrap_or_default();
            let fail = |message: String| {
                Box::new(EvalAltResult::ErrorRuntime(message.into(), Position::NONE))
            };
            match self.hosted(&name, Call::Apply(&table, &given)) {
                Ok(Answer::Table(changed)) => {
                    **this = Dynamic::from(Frame::new(changed));
                    Ok(Dynamic::UNIT)
                }
                Ok(Answer::Text(_)) => Err(fail(format!(
                    "{} plugin, {name} must return a data frame",
                    self.manifest.name
                ))),
                Err(message) => Err(fail(message)),
            }
        });
    }

    fn bind(&'static self, engine: &mut Engine, ast: &Rc<AST>, function: &str, arity: usize) {
        let types: Vec<TypeId> = iter::once(TypeId::of::<Frame>())
            .chain(iter::repeat(TypeId::of::<Dynamic>()).take(arity))
            .collect();
        let (ast, name) = (ast.clone(), function.to_owned());
        engine.register_raw_fn(function, types, move |context, args| {
            let (this, rest) = args.split_first_mut().expect("a bound table");
            let given: Vec<Dynamic> = rest.iter_mut().map(|arg| std::mem::take(*arg)).collect();
            self.traced(&name, || {
                let options = CallFnOptions::new().eval_ast(false).bind_this_ptr(this);
                context
                    .engine()
                    .call_fn_with_options::<Dynamic>(options, &mut Scope::new(), &ast, &name, given)
                    .map_err(|error| script::explain(*error))
            })
            .map_err(|message| {
                Box::new(EvalAltResult::ErrorRuntime(message.into(), Position::NONE))
            })
        });
    }

    fn register(&'static self, engine: &mut Engine) {
        let verbs = || {
            self.manifest
                .transforms
                .iter()
                .chain(&self.manifest.commands)
        };
        if self.language.runtime() == Runtime::Hosted {
            verbs().for_each(|entry| {
                (0..=HOSTED_ARITY)
                    .for_each(|arity| self.bind_hosted(engine, &entry.function, arity))
            });
            return;
        }
        let Ok(ast) = engine.compile(&self.code) else {
            return;
        };
        let ast = Rc::new(ast);
        let arities: Vec<(String, usize)> = ast
            .iter_functions()
            .map(|f| (f.name.to_owned(), f.params.len()))
            .collect();
        verbs()
            .flat_map(|entry| arities.iter().filter(|(name, _)| *name == entry.function))
            .for_each(|(name, arity)| self.bind(engine, &ast, name, *arity));
    }
}

fn plain(value: &Dynamic) -> Value {
    if let Some(number) = value.clone().try_cast::<f64>() {
        return serde_json::json!(number);
    }
    if let Some(number) = value.clone().try_cast::<i64>() {
        return serde_json::json!(number);
    }
    if let Some(flag) = value.clone().try_cast::<bool>() {
        return Value::Bool(flag);
    }
    if value.is_unit() {
        return Value::Null;
    }
    Value::String(value.to_string())
}

pub fn register(engine: &mut Engine) {
    installed()
        .into_iter()
        .for_each(|plugin| plugin.register(engine));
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

fn contributed(plugin: &'static Plugin) -> Vec<&'static Command> {
    plugin
        .manifest
        .contributes
        .iter()
        .filter_map(|(id, items)| Some((id, items, point::find(id)?.group()?)))
        .flat_map(|(id, items, group)| {
            items.iter().enumerate().map(move |(at, item)| {
                &*Box::leak(Box::new(Command(
                    leak(&plugin.contribution(id, at)),
                    group,
                    ORDER.saturating_add(at as u8),
                    leak(item["title"].as_str().unwrap_or(id)),
                    None,
                )))
            })
        })
        .collect()
}

pub fn contributions(id: &str) -> Vec<(&'static Plugin, usize, &'static Value)> {
    installed()
        .into_iter()
        .flat_map(|plugin| {
            plugin
                .manifest
                .contributed(id)
                .iter()
                .enumerate()
                .map(move |(at, item)| (plugin, at, item))
        })
        .collect()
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
            .chain(contributed(plugin))
            .collect(),
    };
    let mut listing = listing();
    listing.retain(|other| other.plugin.manifest.id != manifest.id);
    listing.push(installed);
    plugin
}

pub fn uninstall(id: &str) -> bool {
    let mut listing = listing();
    let before = listing.len();
    listing.retain(|installed| installed.plugin.manifest.id != id);
    listing.len() != before
}

pub fn clear() {
    listing().clear();
}

pub fn settle(pending: Vec<Plugin>) -> (Vec<Plugin>, Vec<(Plugin, Problem)>) {
    let mut ready: Vec<Plugin> = Vec::new();
    let mut waiting = pending;
    loop {
        let (now, later): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|plugin| {
            !ready.iter().any(|r| r.manifest.id == plugin.manifest.id)
                && plugin.manifest.requires.iter().all(|need| {
                    ready
                        .iter()
                        .any(|r| r.manifest.id == need.id && need.met(&r.manifest.version))
                })
        });
        waiting = later;
        if now.is_empty() {
            break;
        }
        now.into_iter().for_each(|plugin| {
            match ready.iter().any(|r| r.manifest.id == plugin.manifest.id) {
                true => waiting.push(plugin),
                false => ready.push(plugin),
            }
        });
    }
    let failed = waiting
        .into_iter()
        .map(|plugin| {
            let problem = plugin.unmet(&ready);
            (plugin, problem)
        })
        .collect();
    (ready, failed)
}

impl Plugin {
    fn unmet(&self, ready: &[Plugin]) -> Problem {
        if ready.iter().any(|r| r.manifest.id == self.manifest.id) {
            return Problem::new(
                MANIFEST,
                None,
                "id",
                format!("another plugin already uses the id {}", self.manifest.id),
            );
        }
        self.manifest
            .requires
            .iter()
            .find_map(|need| {
                let found = ready.iter().find(|r| r.manifest.id == need.id);
                let message = match found {
                    Some(other) if need.met(&other.manifest.version) => return None,
                    Some(other) => format!(
                        "needs {} {}, the installed one is {}",
                        need.id, need.range, other.manifest.version
                    ),
                    None => format!(
                        "needs the plugin {} {}, which is not loaded",
                        need.id, need.range
                    ),
                };
                Some(Problem::new(
                    MANIFEST,
                    None,
                    &format!("requires.{}", need.id),
                    message,
                ))
            })
            .unwrap_or_default()
    }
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
        let load = |name, manifest, code| Plugin::load(&folder(name, manifest, code)).unwrap_err();
        let missing = load("missing", PLUGIN, "fn read(text) { text }");
        assert!(missing.to_string().contains("double"));
        let syntax = load("syntax", PLUGIN, "fn read(text) {");
        assert_eq!((syntax.file.as_str(), syntax.line), (super::CODE, Some(1)));
        assert!(syntax.to_string().contains("line"));
        assert!(load("nameless", "{}", CODE).to_string().contains("name"));
    }

    const TUNED: &str = r#"{
        "id": "tuned",
        "name": "Tuned",
        "version": "2.1.0",
        "api": "^2",
        "capabilities": ["files"],
        "settings": [
            { "key": "factor", "type": "number", "default": 3 },
            { "key": "path", "type": "text" }
        ],
        "transforms": [{ "function": "scale" }],
        "exporters": [{ "extension": "tuned", "function": "write" }]
    }"#;

    const SCALE: &str = r#"
        fn helper(v) { v * setting("factor") }
        fn scale(name) { this.map(name, |v| v * setting("factor")); }
        fn write(table) { read_text(setting("path")) }
    "#;

    #[test]
    fn settings_reach_the_functions_and_capabilities_are_granted_one_by_one() {
        let folder = folder("tuned", TUNED, SCALE);
        let file = folder.join("note.txt");
        std::fs::write(&file, "granted").unwrap();
        let given: Map<String, Value> = [
            ("factor".to_owned(), serde_json::json!(10)),
            ("path".to_owned(), serde_json::json!(file.to_string_lossy())),
        ]
        .into_iter()
        .collect();
        install(Plugin::load(&folder).unwrap().configure(&given));
        let mut builder = crate::store::TableBuilder::new(["v"]);
        builder.push_row(["2"]);
        let table = builder.finish();
        let step = |code: &str| Script {
            name: "x".into(),
            code: code.into(),
            enabled: true,
        };
        let scaled = run(&table, &[step("table.scale(\"v\");")], Limits::default());
        assert_eq!(
            scaled.table.unwrap().row(0).next().unwrap().to_string(),
            "20"
        );
        let hidden = run(&table, &[step("helper(1)")], Limits::default());
        assert!(hidden.faults[0].message.contains("helper"));
        let refused = sink::find("tuned").unwrap().bytes(&table).unwrap_err();
        assert!(refused.to_string().contains("Read files"));
        let logged = calls::of("tuned");
        let failed = logged.iter().find(|call| call.function == "write").unwrap();
        assert!(failed.error.as_deref().unwrap().contains("Read files"));
        assert_eq!(failed.line, Some(4));
        assert!(logged
            .iter()
            .any(|call| call.function == "scale" && call.error.is_none()));
        let plugin = install(
            Plugin::load(&folder)
                .unwrap()
                .grant(&["files".into(), "network".into()])
                .configure(&given),
        );
        assert_eq!(plugin.granted, ["files"]);
        let read = sink::find("tuned").unwrap().bytes(&table).unwrap();
        assert_eq!(String::from_utf8(read).unwrap(), "granted");
        assert_eq!(
            installed()
                .iter()
                .filter(|p| p.manifest.id == "tuned")
                .count(),
            1
        );
        assert!(uninstall("tuned"));
        assert!(sink::find("tuned").is_none());
    }

    fn manifest(id: &str, version: &str, requires: &str) -> Plugin {
        Plugin {
            folder: PathBuf::new(),
            manifest: Manifest::parse(&format!(
                r#"{{ "id": "{id}", "name": "{id}", "version": "{version}", "api": "^2", "requires": {{ {requires} }} }}"#
            ))
            .unwrap(),
            language: language::find("rhai").unwrap(),
            code: String::new(),
            granted: Vec::new(),
            values: Map::new(),
        }
    }

    #[test]
    fn dependencies_load_first_and_unmet_ones_are_explained() {
        let (ready, failed) = settle(vec![
            manifest("charts", "1.0.0", r#""base": "^1""#),
            manifest("base", "1.2.0", ""),
            manifest("old", "1.0.0", r#""base": "^2""#),
            manifest("lonely", "1.0.0", r#""ghost": "*""#),
            manifest("base", "1.3.0", ""),
        ]);
        let ids: Vec<_> = ready.iter().map(|p| p.manifest.id.as_str()).collect();
        assert_eq!(ids, ["base", "charts"]);
        let problems: Vec<_> = failed
            .iter()
            .map(|(p, problem)| (p.manifest.id.as_str(), problem.to_string()))
            .collect();
        assert!(problems[0].0 == "old" && problems[0].1.contains("the installed one is 1.2.0"));
        assert!(problems[1].0 == "lonely" && problems[1].1.contains("not loaded"));
        assert!(problems[2].0 == "base" && problems[2].1.contains("already uses"));
    }

    const POINTS: &str = r##"{
        "id": "points",
        "name": "Points",
        "version": "1.0.0",
        "api": "^2",
        "transforms": [{ "function": "clip" }],
        "contributes": {
            "columnActions": [{ "title": "Clip outliers", "transform": "clip", "kinds": ["numeric"] }],
            "snippets": [{ "title": "Describe the frame", "code": "df.describe()" }],
            "presets": [{ "title": "Revenue bars", "family": "bar", "variant": "horizontal", "params": { "sort": true }, "methods": [{ "name": "title", "args": { "text": "Revenue" } }] }],
            "themes": [{ "name": "Harbor", "kind": "app", "values": { "accent": "#0f766e" } }]
        }
    }"##;

    #[test]
    fn contributions_reach_their_extension_points() {
        let plugin = install(
            Plugin::load(&folder(
                "points",
                POINTS,
                "fn clip(name) { this.map(name, |v| v.min(1.0)); }",
            ))
            .unwrap(),
        );
        let actions = contributions("columnActions");
        let (owner, at, action) = actions
            .iter()
            .find(|(p, ..)| p.manifest.id == "points")
            .unwrap();
        assert_eq!(
            (
                owner.manifest.id.as_str(),
                *at,
                action["transform"].as_str()
            ),
            ("points", 0, Some("clip"))
        );
        let snippet = crate::command::find("plugin.points.snippets-0").unwrap();
        assert_eq!(
            (snippet.group(), snippet.title()),
            (Group::Notebook, "Describe the frame")
        );
        assert_eq!(
            crate::command::find("plugin.points.presets-0")
                .unwrap()
                .group(),
            Group::Chart
        );
        assert!(crate::command::find("plugin.points.themes-0").is_none());
        assert_eq!(
            plugin.manifest.contributed("presets")[0]["methods"][0]["args"]["text"],
            "Revenue"
        );
        assert_eq!(plugin.manifest.contributed("snippets")[0]["kind"], "code");
        uninstall("points");
        let wrong = |from: &str, to: &str| Manifest::parse(&POINTS.replace(from, to)).unwrap_err();
        assert_eq!(
            wrong("\"snippets\"", "\"panels\"").field,
            "contributes.panels"
        );
        assert!(wrong("\"transform\": \"clip\"", "\"transform\": \"hide\"")
            .message
            .contains("transforms"));
        assert_eq!(
            wrong("[\"numeric\"]", "[\"money\"]").field,
            "contributes.columnActions[0].kinds[0]"
        );
        assert_eq!(
            wrong("\"family\": \"bar\", ", "").field,
            "contributes.presets[0].family"
        );
        assert_eq!(
            wrong("{ \"accent\": \"#0f766e\" }", "{}").field,
            "contributes.themes[0].values"
        );
    }

    const HOSTED: &str = r#"{
        "id": "hosted",
        "name": "Hosted",
        "version": "1.0.0",
        "api": "^2",
        "capabilities": ["python"],
        "sources": [{ "extensions": ["hosted"], "function": "read" }],
        "transforms": [{ "function": "stretch" }],
        "exporters": [{ "extension": "hosted", "function": "write" }]
    }"#;

    fn hosted_folder(manifest: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-plugin-hosted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MANIFEST), manifest).unwrap();
        std::fs::write(
            folder.join("main.py"),
            "def read(text):\n    pass\n\ndef stretch(frame, name, by):\n    pass\n\ndef write(frame):\n    pass\n",
        )
        .unwrap();
        folder
    }

    #[test]
    fn a_hosted_plugin_runs_through_its_language_host_once_granted() {
        language::host(
            "python",
            Box::new(|plugin, function, call| match call {
                Call::Read(text) => {
                    let mut builder = crate::store::TableBuilder::new(["value"]);
                    text.lines().for_each(|line| builder.push_row([line]));
                    Ok(Answer::Table(builder.finish()))
                }
                Call::Apply(table, args) => {
                    let by = args[1].as_f64().unwrap_or(1.0);
                    let mut builder = crate::store::TableBuilder::new(["value"]);
                    (0..table.shape().0).for_each(|row| {
                        let value: f64 =
                            table.row(row).next().unwrap().to_string().parse().unwrap();
                        builder.push_row([(value * by).to_string()]);
                    });
                    Ok(Answer::Table(builder.finish()))
                }
                Call::Export(table) => Ok(Answer::Text(format!(
                    "{} {function} {} rows",
                    plugin.manifest.id,
                    table.shape().0
                ))),
            }),
        );
        let unasked =
            Plugin::load(&hosted_folder(&HOSTED.replace("\"python\"", "\"files\""))).unwrap_err();
        assert!(unasked.message.contains("python capability"));
        let folder = hosted_folder(HOSTED);
        let plugin = Plugin::load(&folder).unwrap();
        assert_eq!(plugin.language.file(), "main.py");
        install(plugin);
        let file = folder.join("numbers.hosted");
        std::fs::write(&file, "2\n5\n").unwrap();
        let refused = source::open(&file).unwrap_err().to_string();
        assert!(refused.contains("Run Python"), "{refused}");
        install(Plugin::load(&folder).unwrap().grant(&["python".into()]));
        let table = source::open(&file).unwrap();
        assert_eq!(table.shape(), (2, 1));
        let script = Script {
            name: "x".into(),
            code: "table.stretch(\"value\", 3);".into(),
            enabled: true,
        };
        let scaled = run(&table, &[script], Limits::default()).table.unwrap();
        assert_eq!(scaled.row(1).next().unwrap().to_string(), "15");
        let written = sink::find("hosted").unwrap().bytes(&scaled).unwrap();
        assert_eq!(String::from_utf8(written).unwrap(), "hosted write 2 rows");
        std::fs::write(folder.join(super::CODE), "fn read(text) { text }").unwrap();
        assert!(Plugin::load(&folder)
            .unwrap_err()
            .message
            .contains("keep only one"));
        uninstall("hosted");
    }

    #[test]
    fn every_documented_example_loads() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/plugins");
        let found = folders(&root);
        assert!(!found.is_empty());
        found.iter().for_each(|folder| {
            Plugin::load(folder)
                .unwrap_or_else(|problem| panic!("{}: {problem}", folder.display()));
        });
    }
}
