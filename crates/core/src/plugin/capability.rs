use std::sync::OnceLock;

use rhai::{Array, Dynamic, Engine, EvalAltResult};

use crate::script::{Shared, Verb};

pub type Fetch = fn(&str) -> Result<String, String>;

pub struct Capability(pub &'static str, pub &'static str, pub &'static str);

impl Capability {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn description(&self) -> &'static str {
        self.2
    }
}

inventory::collect!(Capability);

pub fn all() -> Vec<&'static Capability> {
    let mut all: Vec<_> = inventory::iter::<Capability>.into_iter().collect();
    all.sort_by_key(|c| c.id());
    all
}

pub fn find(id: &str) -> Option<&'static Capability> {
    inventory::iter::<Capability>
        .into_iter()
        .find(|c| c.id() == id)
}

static FETCH: OnceLock<Fetch> = OnceLock::new();

pub fn fetch_with(fetch: Fetch) {
    let _ = FETCH.set(fetch);
}

type Granted<T> = Result<T, Box<EvalAltResult>>;

fn refused<T>(message: String) -> Granted<T> {
    Err(message.into())
}

fn granted(id: &'static str, function: &str) -> Granted<()> {
    let title = find(id).map_or(id, Capability::title);
    match super::current() {
        Some(plugin) if plugin.allows(id) => Ok(()),
        Some(plugin) => refused(format!(
            "{function} needs the {title} permission, which {} was not granted",
            plugin.manifest.name
        )),
        None => refused(format!(
            "{function} can only be called by a plugin granted {title}"
        )),
    }
}

fn read_text(path: &str) -> Granted<String> {
    granted("files", "read_text")?;
    std::fs::read_to_string(path).or_else(|error| refused(format!("{path}: {error}")))
}

fn list_files(folder: &str) -> Granted<Array> {
    granted("files", "list_files")?;
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .or_else(|error| refused(format!("{folder}: {error}")))?
        .flatten()
        .map(|entry| entry.path().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names.into_iter().map(Dynamic::from).collect())
}

fn fetch(url: &str) -> Granted<String> {
    granted("network", "fetch")?;
    let fetch = FETCH
        .get()
        .ok_or_else(|| Box::<EvalAltResult>::from("this build has no network access"))?;
    fetch(url).or_else(|error| refused(format!("{url}: {error}")))
}

fn register_files(engine: &mut Engine, _: &Shared) {
    engine
        .register_fn("read_text", read_text)
        .register_fn("list_files", list_files);
}

fn register_fetch(engine: &mut Engine, _: &Shared) {
    engine.register_fn("fetch", fetch);
}

inventory::submit! { Capability("files", "Read files", "Read text files and list folders on this computer") }
inventory::submit! { Capability("network", "Network", "Download text from web addresses") }
inventory::submit! { Capability("python", "Run Python", "Run Python code with the notebook kernel's interpreter") }
inventory::submit! { Capability("panels", "Panels", "Add its own panels to the workspace") }

inventory::submit! { Verb("read_text", "read_text(path)", "Reads a text file, in plugins granted Read files", register_files) }
inventory::submit! { Verb("list_files", "list_files(folder)", "Lists the paths in a folder, in plugins granted Read files", |_, _| {}) }
inventory::submit! { Verb("fetch", "fetch(url)", "Downloads the text at a web address, in plugins granted Network", register_fetch) }
