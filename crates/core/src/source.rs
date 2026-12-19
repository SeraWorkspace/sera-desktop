use std::{fmt, path::Path};

use crate::table::{Cell, Table};

#[derive(Debug, PartialEq, Eq)]
pub enum SourceError {
    Empty,
    Unsupported(String),
    Io(String),
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::Empty => f.write_str("the file has no header row"),
            SourceError::Unsupported(ext) => write!(f, "no data source reads .{ext} files yet"),
            SourceError::Io(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for SourceError {}

pub trait Source: Sync {
    fn id(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn read(&self, text: &str) -> Result<Table, SourceError>;
}

pub struct SourceEntry(pub &'static dyn Source);

inventory::collect!(SourceEntry);

pub struct Delimited(pub &'static str, pub char, pub &'static [&'static str]);

impl Delimited {
    fn split(&self, line: &str) -> Vec<String> {
        let (mut fields, mut current, mut quoted) = (Vec::new(), String::new(), false);
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, quoted) {
                ('"', true) if chars.peek() == Some(&'"') => {
                    current.push('"');
                    chars.next();
                }
                ('"', _) => quoted = !quoted,
                (c, false) if c == self.1 => fields.push(std::mem::take(&mut current)),
                (c, _) => current.push(c),
            }
        }
        fields.push(current);
        fields
    }
}

impl Source for Delimited {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.2
    }

    fn read(&self, text: &str) -> Result<Table, SourceError> {
        let mut lines = text.lines().filter(|line| !line.trim().is_empty());
        let header = lines.next().ok_or(SourceError::Empty)?;
        let columns = self
            .split(header.trim_start_matches('\u{feff}'))
            .into_iter()
            .map(|name| name.trim().to_owned())
            .collect();
        let rows = lines
            .map(|line| {
                self.split(line)
                    .iter()
                    .map(|f| Cell::from(f.as_str()))
                    .collect()
            })
            .collect();
        Ok(Table::new(columns, rows))
    }
}

inventory::submit! { SourceEntry(&Delimited("csv", ',', &["csv"])) }
inventory::submit! { SourceEntry(&Delimited("tsv", '\t', &["tsv", "tab"])) }
inventory::submit! { SourceEntry(&Delimited("semicolon", ';', &["ssv"])) }

pub fn all() -> impl Iterator<Item = &'static dyn Source> {
    inventory::iter::<SourceEntry>
        .into_iter()
        .map(|entry| entry.0)
}

pub fn for_extension(ext: &str) -> Option<&'static dyn Source> {
    let ext = ext.to_ascii_lowercase();
    all().find(|source| source.extensions().contains(&ext.as_str()))
}

pub fn open(path: &Path) -> Result<Table, SourceError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let source = for_extension(ext).ok_or_else(|| SourceError::Unsupported(ext.to_owned()))?;
    let text = std::fs::read_to_string(path).map_err(|e| SourceError::Io(e.to_string()))?;
    source.read(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_source_has_a_unique_id_and_extension() {
        let ids: Vec<_> = all().map(|s| s.id()).collect();
        let exts: Vec<_> = all().flat_map(|s| s.extensions().iter().copied()).collect();
        assert!(ids.len() >= 3);
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|x| *x == id).count() == 1));
        assert!(exts
            .iter()
            .all(|e| exts.iter().filter(|x| *x == e).count() == 1));
    }

    #[test]
    fn resolves_sources_by_extension_case_insensitively() {
        assert_eq!(for_extension("CSV").map(|s| s.id()), Some("csv"));
        assert_eq!(for_extension("tab").map(|s| s.id()), Some("tsv"));
        assert!(for_extension("xlsx").is_none());
    }

    #[test]
    fn reads_quoted_fields_and_a_byte_order_mark() {
        let table = for_extension("csv")
            .unwrap()
            .read("\u{feff}city,note\n\"Paris, FR\",\"say \"\"hi\"\"\"\n\nLyon,ok\n")
            .unwrap();
        assert_eq!(table.columns, vec!["city", "note"]);
        assert_eq!(table.rows[0][0], Cell::Text("Paris, FR".into()));
        assert_eq!(table.rows[0][1], Cell::Text("say \"hi\"".into()));
        assert_eq!(table.shape(), (2, 2));
    }

    #[test]
    fn rejects_an_empty_file_and_unknown_extensions() {
        assert_eq!(
            for_extension("tsv").unwrap().read("\n\n"),
            Err(SourceError::Empty)
        );
        assert_eq!(
            open(Path::new("data.xlsx")),
            Err(SourceError::Unsupported("xlsx".into()))
        );
    }
}
