use std::path::Path;

use serde_json::{json, Map, Value};

use sera_desktop_core::activity::{self, Level, Span};

use crate::Studio;

use super::Fault;

pub enum Pick {
    Arg(&'static str),
    Exact(&'static str),
    Failed(&'static str),
    Result(&'static str),
    Count(&'static str),
    Size(&'static str),
    Rows(&'static str),
    Columns(&'static str),
}

pub struct Fact(pub &'static str, pub Pick);

pub struct Logged(
    pub &'static str,
    pub &'static str,
    pub Level,
    pub &'static [Fact],
);

inventory::collect!(Logged);

const DETAIL: &str = "detail";
const LINK: &str = "link.";
const ERRORS: &str = "errors";

fn text(value: &Value) -> Option<Value> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(json!(Path::new(text)
            .file_name()
            .filter(|_| text.contains(['/', '\\']))
            .map_or_else(|| text.clone(), |name| name.to_string_lossy().into_owned()))),
        other => Some(other.clone()),
    }
}

fn shape(studio: &Studio, args: &Value, pointer: &str) -> Option<(usize, usize)> {
    let id = args.pointer(pointer)?.as_u64()?;
    let session = studio.session();
    crate::studio::dataset(&session, id as usize)
        .ok()
        .map(|dataset| dataset.table.shape())
}

impl Pick {
    fn before(&self, studio: &Studio, args: &Value) -> Option<Value> {
        match self {
            Self::Rows(pointer) => shape(studio, args, pointer).map(|(rows, _)| json!(rows)),
            Self::Columns(pointer) => {
                shape(studio, args, pointer).map(|(_, columns)| json!(columns))
            }
            _ => None,
        }
    }

    fn after(&self, args: &Value, result: Option<&Value>) -> Option<Value> {
        match self {
            Self::Arg(pointer) => args.pointer(pointer).and_then(text),
            Self::Exact(pointer) => args.pointer(pointer).cloned(),
            Self::Failed(pointer) => result?
                .pointer(pointer)?
                .as_bool()
                .filter(|ok| !ok)
                .map(|_| json!(1)),
            Self::Result(pointer) => result?.pointer(pointer).and_then(text),
            Self::Count(pointer) => result?
                .pointer(pointer)?
                .as_array()
                .map(|items| json!(items.len())),
            Self::Size(pointer) => {
                let path = args.pointer(pointer)?.as_str()?;
                std::fs::metadata(path).ok().map(|meta| json!(meta.len()))
            }
            Self::Rows(_) | Self::Columns(_) => None,
        }
    }
}

impl Logged {
    pub fn find(endpoint: &str) -> Option<&'static Logged> {
        inventory::iter::<Logged>
            .into_iter()
            .find(|logged| logged.0 == endpoint)
    }

    pub fn source(&self) -> &'static str {
        self.1
    }

    fn note(span: &mut Span, link: &mut Map<String, Value>, key: &str, value: Value) {
        match (key == DETAIL, key.strip_prefix(LINK)) {
            (true, _) => drop(
                span.detail(
                    value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned),
                ),
            ),
            (false, Some(field)) => drop(link.insert(field.to_owned(), value)),
            (false, None) => {
                if key == ERRORS && value.as_u64() > Some(0) {
                    span.level(Level::Warn);
                }
                span.note(key, value);
            }
        }
    }

    pub fn follow(
        &self,
        studio: &Studio,
        args: &Value,
        run: impl FnOnce() -> Result<Value, Fault>,
    ) -> Result<Value, Fault> {
        let mut span = activity::span(self.1, self.0);
        span.level(self.2);
        let early: Vec<_> = self
            .3
            .iter()
            .filter_map(|Fact(key, pick)| pick.before(studio, args).map(|value| (*key, value)))
            .collect();
        let result = run();
        let mut link = Map::new();
        early
            .into_iter()
            .chain(self.3.iter().filter_map(|Fact(key, pick)| {
                pick.after(args, result.as_ref().ok())
                    .map(|value| (*key, value))
            }))
            .for_each(|(key, value)| Self::note(&mut span, &mut link, key, value));
        if !link.is_empty() {
            span.link(Value::Object(link));
        }
        span.finish(result.as_ref().err().map(ToString::to_string));
        result
    }
}

const OPEN: &[Fact] = &[
    Fact(DETAIL, Pick::Result("/name")),
    Fact("rows_out", Pick::Result("/rows")),
    Fact("columns_out", Pick::Result("/columns")),
    Fact("bytes_read", Pick::Size("/path")),
];
const PASTE: &[Fact] = &[
    Fact(DETAIL, Pick::Result("/name")),
    Fact("rows_out", Pick::Result("/rows")),
    Fact("columns_out", Pick::Result("/columns")),
];
const DOWNLOAD: &[Fact] = &[Fact(DETAIL, Pick::Arg("/url"))];
const EXPLORE: &[Fact] = &[
    Fact("rows_in", Pick::Rows("/id")),
    Fact("columns_in", Pick::Columns("/id")),
];
const SEARCH: &[Fact] = &[
    Fact(DETAIL, Pick::Arg("/query")),
    Fact("rows_in", Pick::Rows("/id")),
    Fact("rows_out", Pick::Count("/rows")),
];
const SHAPE: &[Fact] = &[
    Fact(DETAIL, Pick::Arg("/shaper")),
    Fact("rows_in", Pick::Rows("/id")),
    Fact("columns_in", Pick::Columns("/id")),
];
const SCRIPTS: &[Fact] = &[
    Fact(DETAIL, Pick::Result("/dataset/name")),
    Fact("rows_in", Pick::Rows("/id")),
    Fact("columns_in", Pick::Columns("/id")),
    Fact("rows_out", Pick::Result("/dataset/rows")),
    Fact("columns_out", Pick::Count("/columns")),
    Fact(ERRORS, Pick::Count("/faults")),
    Fact("link.scripts", Pick::Arg("/id")),
];
const PYTHON: &[Fact] = &[
    Fact("rows_in", Pick::Rows("/id")),
    Fact("columns_in", Pick::Columns("/id")),
];
const CELL: &[Fact] = &[
    Fact(DETAIL, Pick::Arg("/path")),
    Fact("memory", Pick::Result("/reply/memory/resident")),
    Fact("memory_delta", Pick::Result("/reply/memory/delta")),
    Fact(ERRORS, Pick::Failed("/reply/ok")),
    Fact("link.notebook", Pick::Exact("/path")),
    Fact("link.cell", Pick::Exact("/cell")),
];
const NOTEBOOK: &[Fact] = &[Fact(DETAIL, Pick::Arg("/path"))];
const WRITE: &[Fact] = &[
    Fact(DETAIL, Pick::Arg("/path")),
    Fact("bytes_written", Pick::Size("/path")),
];
const SAVE: &[Fact] = &[
    Fact(DETAIL, Pick::Arg("/path")),
    Fact("rows_in", Pick::Rows("/id")),
    Fact("bytes_written", Pick::Size("/path")),
];
const PROCESSES: &[Fact] = &[
    Fact("rows_in", Pick::Rows("/id")),
    Fact("rows_out", Pick::Result("/dataset/rows")),
    Fact("link.processes", Pick::Arg("/id")),
];
const LIVE: &[Fact] = &[Fact(DETAIL, Pick::Arg("/name"))];
const PROJECT: &[Fact] = &[Fact(DETAIL, Pick::Arg("/path"))];
const NONE: &[Fact] = &[];

inventory::submit! { Logged("datasets.open", "import", Level::Info, OPEN) }
inventory::submit! { Logged("datasets.reload", "import", Level::Info, OPEN) }
inventory::submit! { Logged("datasets.paste", "import", Level::Info, PASTE) }
inventory::submit! { Logged("samples.open", "import", Level::Info, PASTE) }
inventory::submit! { Logged("downloads.start", "import", Level::Info, DOWNLOAD) }
inventory::submit! { Logged("table.correlations", "explorer", Level::Info, EXPLORE) }
inventory::submit! { Logged("table.duplicates", "explorer", Level::Info, EXPLORE) }
inventory::submit! { Logged("insights.run", "insights", Level::Info, EXPLORE) }
inventory::submit! { Logged("models.train", "models", Level::Info, EXPLORE) }
inventory::submit! { Logged("contracts.check", "contract", Level::Info, EXPLORE) }
inventory::submit! { Logged("table.search", "explorer", Level::Info, SEARCH) }
inventory::submit! { Logged("table.rows", "explorer", Level::Trace, EXPLORE) }
inventory::submit! { Logged("column.spread", "explorer", Level::Debug, EXPLORE) }
inventory::submit! { Logged("charts.shape", "chart", Level::Info, SHAPE) }
inventory::submit! { Logged("scripts.run", "script", Level::Info, SCRIPTS) }
inventory::submit! { Logged("scripts.set", "pipeline", Level::Info, SCRIPTS) }
inventory::submit! { Logged("processes.set", "pipeline", Level::Info, PROCESSES) }
inventory::submit! { Logged("python.run", "script", Level::Info, PYTHON) }
inventory::submit! { Logged("notebooks.run", "cell", Level::Info, CELL) }
inventory::submit! { Logged("notebooks.restart", "kernel", Level::Info, NOTEBOOK) }
inventory::submit! { Logged("notebooks.interrupt", "kernel", Level::Warn, NOTEBOOK) }
inventory::submit! { Logged("notebooks.install", "kernel", Level::Info, NOTEBOOK) }
inventory::submit! { Logged("notebooks.choose", "kernel", Level::Info, NOTEBOOK) }
inventory::submit! { Logged("export.text", "export", Level::Info, WRITE) }
inventory::submit! { Logged("export.bytes", "export", Level::Info, WRITE) }
inventory::submit! { Logged("export.pdf", "export", Level::Info, WRITE) }
inventory::submit! { Logged("table.save", "export", Level::Info, SAVE) }
inventory::submit! { Logged("notebooks.export", "export", Level::Info, WRITE) }
inventory::submit! { Logged("journal.export", "export", Level::Info, WRITE) }
inventory::submit! { Logged("live.host", "live", Level::Info, LIVE) }
inventory::submit! { Logged("live.join", "live", Level::Info, LIVE) }
inventory::submit! { Logged("live.stop", "live", Level::Info, NONE) }
inventory::submit! { Logged("live.kick", "live", Level::Warn, NONE) }
inventory::submit! { Logged("live.role", "live", Level::Info, NONE) }
inventory::submit! { Logged("live.publish", "live", Level::Trace, NONE) }
inventory::submit! { Logged("app.clear", "cache", Level::Info, NONE) }
inventory::submit! { Logged("project.open", "project", Level::Info, PROJECT) }
inventory::submit! { Logged("project.save", "project", Level::Info, PROJECT) }
