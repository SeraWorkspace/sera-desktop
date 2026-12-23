mod bytes;
mod chunk;
mod columnar;
mod delimited;
mod encoding;
mod excel;
mod geojson;
pub mod header;
mod json;
mod scan;
mod sniff;
mod sqlite;
mod watch;

use std::{fmt, path::Path};

use crate::store::Table;

pub use bytes::{Bytes, MAP_THRESHOLD};
pub use chunk::{chunks, PARALLEL_THRESHOLD};
pub use columnar::Columnar;
pub use delimited::Delimited;
pub use encoding::{decode, Encoding, ENCODINGS};
pub use excel::Excel;
pub use geojson::SHAPE;
pub use json::Json;
pub use scan::{Fields, Lines, Records};
pub use sniff::{delimiter, Sniffed};
pub use sqlite::Sqlite;
pub use watch::{Watch, STEP};

#[derive(Debug, PartialEq, Eq)]
pub enum SourceError {
    Empty,
    Unsupported(String),
    Malformed(String),
    Query(String),
    Io(String),
    Cancelled,
}

impl SourceError {
    pub fn io(error: std::io::Error) -> Self {
        SourceError::Io(error.to_string())
    }
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::Empty => f.write_str("the file has no header row"),
            SourceError::Unsupported(ext) => write!(f, "no data source reads .{ext} files yet"),
            SourceError::Malformed(reason) => write!(f, "the file is not valid: {reason}"),
            SourceError::Query(reason) => write!(f, "the query cannot run: {reason}"),
            SourceError::Io(reason) => f.write_str(reason),
            SourceError::Cancelled => f.write_str("opening was cancelled"),
        }
    }
}

impl std::error::Error for SourceError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section(pub &'static str, pub bool);

impl Section {
    pub fn noun(self) -> &'static str {
        self.0
    }

    pub fn queries(self) -> bool {
        self.1
    }
}

pub trait Source: Sync {
    fn id(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError>;

    fn section(&self) -> Section {
        Section("sheet", false)
    }

    fn sections(&self, _: &[u8]) -> Result<Vec<String>, SourceError> {
        Ok(Vec::new())
    }

    fn read_section(&self, bytes: &[u8], _: &str) -> Result<Table, SourceError> {
        self.read(bytes)
    }

    fn stream(&self, bytes: &[u8], watch: &Watch) -> Result<Table, SourceError> {
        watch.begin(bytes.len());
        watch.check()?;
        let table = self.read(bytes)?;
        watch.finish();
        Ok(watch.head(table))
    }

    fn stream_section(
        &self,
        bytes: &[u8],
        section: &str,
        watch: &Watch,
    ) -> Result<Table, SourceError> {
        watch.begin(bytes.len());
        watch.check()?;
        let table = self.read_section(bytes, section)?;
        watch.finish();
        Ok(watch.head(table))
    }
}

pub struct SourceEntry(pub &'static dyn Source);

inventory::collect!(SourceEntry);

pub fn all() -> impl Iterator<Item = &'static dyn Source> {
    inventory::iter::<SourceEntry>
        .into_iter()
        .map(|entry| entry.0)
        .chain(crate::plugin::sources())
}

pub fn extensions() -> Vec<&'static str> {
    let mut extensions: Vec<_> = all().flat_map(|s| s.extensions().iter().copied()).collect();
    extensions.sort_unstable();
    extensions
}

pub fn for_extension(ext: &str) -> Option<&'static dyn Source> {
    let ext = ext.to_ascii_lowercase();
    all().find(|source| source.extensions().contains(&ext.as_str()))
}

pub fn for_path(path: &Path) -> Result<&'static dyn Source, SourceError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    for_extension(ext).ok_or_else(|| SourceError::Unsupported(ext.to_owned()))
}

pub fn open(path: &Path) -> Result<Table, SourceError> {
    open_section(path, None)
}

pub fn open_section(path: &Path, section: Option<&str>) -> Result<Table, SourceError> {
    open_watched(path, section, &Watch::default())
}

pub fn open_watched(
    path: &Path,
    section: Option<&str>,
    watch: &Watch,
) -> Result<Table, SourceError> {
    let source = for_path(path)?;
    let bytes = Bytes::load(path)?;
    match section {
        Some(section) => source.stream_section(&bytes, section, watch),
        None => source.stream(&bytes, watch),
    }
}

pub fn sections(path: &Path) -> Result<Vec<String>, SourceError> {
    for_path(path)?.sections(&Bytes::load(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_source_has_a_unique_id_and_extension() {
        let ids: Vec<_> = all().map(|s| s.id()).collect();
        let exts = extensions();
        assert!(ids.len() >= 5);
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|x| *x == id).count() == 1));
        assert!(exts.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn resolves_sources_by_extension_case_insensitively() {
        assert_eq!(for_extension("CSV").map(|s| s.id()), Some("csv"));
        assert_eq!(for_extension("tab").map(|s| s.id()), Some("tsv"));
        assert_eq!(for_extension("txt").map(|s| s.id()), Some("text"));
        assert_eq!(for_extension("jsonl").map(|s| s.id()), Some("ndjson"));
        assert_eq!(for_extension("XLSX").map(|s| s.id()), Some("excel"));
        assert_eq!(for_extension("db").map(|s| s.id()), Some("sqlite"));
        assert_eq!(for_extension("PARQUET").map(|s| s.id()), Some("parquet"));
        assert_eq!(for_extension("feather").map(|s| s.id()), Some("arrow"));
        assert!(for_extension("orc").is_none());
    }

    #[test]
    fn refuses_unknown_extensions_before_touching_the_disk() {
        assert_eq!(
            open(Path::new("missing.orc")).err(),
            Some(SourceError::Unsupported("orc".into()))
        );
        assert!(matches!(
            open(Path::new("missing.csv")),
            Err(SourceError::Io(_))
        ));
    }
}
