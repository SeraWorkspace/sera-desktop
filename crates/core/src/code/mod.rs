mod pandas;
mod pipeline;
mod polars;
mod script;

use std::path::Path;

use crate::{formula::Language, profile::Spread, source, store::Kind};

pub use pipeline::{Cast, Test};
pub use script::{rename, statements, Phrase};

pub struct Reader(pub &'static str, pub &'static str, pub &'static str);

pub struct Need(pub &'static str, pub &'static str);

pub struct Grammar {
    pub import: &'static str,
    pub readers: &'static [Reader],
    pub fallback: &'static str,
    pub first: &'static str,
    pub describe: &'static str,
    pub outliers: &'static str,
    pub histogram: &'static str,
    pub counts: &'static str,
    pub numeric: &'static str,
    pub text: &'static str,
    pub tests: &'static [Test],
    pub start: &'static str,
    pub keep: &'static str,
    pub drop: &'static str,
    pub hide_rows: &'static str,
    pub show_rows: &'static str,
    pub filter: &'static str,
    pub sort: &'static str,
    pub key: &'static str,
    pub text_key: &'static str,
    pub fold: &'static str,
    pub ascending: bool,
    pub casts: &'static [Cast],
    pub select: &'static str,
    pub field: &'static str,
    pub phrases: &'static [Phrase],
    pub calculations: &'static [Test],
    pub ordered: &'static str,
    pub unordered: &'static str,
    pub everyone: &'static str,
    pub language: Language,
    pub requires: &'static [Need],
}

pub struct Dialect(pub &'static str, pub &'static str, pub &'static Grammar);

inventory::collect!(Dialect);

impl Dialect {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn grammar(&self) -> &'static Grammar {
        self.2
    }
}

pub fn all() -> impl Iterator<Item = &'static Dialect> {
    inventory::iter::<Dialect>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Dialect> {
    all().find(|dialect| dialect.id() == id)
}

pub fn literal(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

pub fn number(value: f64) -> String {
    match value.fract() == 0.0 && value.abs() < 1e15 {
        true => format!("{value:.1}"),
        false => format!("{value}"),
    }
}

pub fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .fold(template.to_owned(), |text, (key, value)| {
            text.replace(&format!("{{{key}}}"), value)
        })
}

fn query(section: Option<&str>) -> String {
    let section = section.unwrap_or_default();
    match section.contains(char::is_whitespace) {
        true => literal(section),
        false => literal(&format!(
            "SELECT * FROM \"{}\"",
            section.replace('"', "\"\"")
        )),
    }
}

impl Grammar {
    pub fn read(&self, path: &Path, section: Option<&str>) -> (Option<&'static str>, String) {
        let id = source::for_path(path).map(|s| s.id()).unwrap_or_default();
        let found = self.readers.iter().find(|reader| reader.0 == id);
        let template = found.map_or(self.fallback, |reader| reader.2);
        let extra = found
            .map(|reader| reader.1)
            .filter(|import| !import.is_empty());
        let sheet = section.map_or(self.first.to_owned(), literal);
        let line = fill(
            template,
            &[
                ("path", &literal(&path.to_string_lossy())),
                ("sheet", &sheet),
                ("query", &query(section)),
            ],
        );
        (extra, format!("df = {line}"))
    }

    pub fn column(&self, name: &str, kind: Kind, spread: Option<&Spread>) -> Vec<String> {
        let name = literal(name);
        let mut lines = vec![fill(self.describe, &[("name", &name)])];
        if let Some(spread) = spread.filter(|_| kind == Kind::Numeric) {
            let (low, high) = (number(spread.fences.0), number(spread.fences.1));
            lines.push(fill(
                self.outliers,
                &[("name", &name), ("low", &low), ("high", &high)],
            ));
        }
        lines.push(fill(
            match kind {
                Kind::Numeric => self.histogram,
                _ => self.counts,
            },
            &[("name", &name)],
        ));
        lines
    }
}

pub fn script(dialect: &Dialect, path: &Path, section: Option<&str>, body: Vec<String>) -> String {
    let grammar = dialect.grammar();
    let (extra, read) = grammar.read(path, section);
    let imports = [Some(grammar.import), extra, Some("import seraplot as sp")];
    let head: Vec<&str> = imports.into_iter().flatten().collect();
    [head.join("\n"), read, body.join("\n")].join("\n\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_pandas_and_polars() {
        let ids: Vec<_> = all().map(Dialect::id).collect();
        assert!(ids.contains(&"pandas") && ids.contains(&"polars"));
        assert!(find("cobol").is_none());
    }

    #[test]
    fn quotes_literals_and_fills_templates() {
        assert_eq!(literal(r#"C:\data\"x".csv"#), r#""C:\\data\\\"x\".csv""#);
        assert_eq!(number(13.0), "13.0");
        assert_eq!(number(-2.5), "-2.5");
        assert_eq!(fill("{a} < {b}", &[("a", "x"), ("b", "1")]), "x < 1");
        assert_eq!(query(Some("orders")), r#""SELECT * FROM \"orders\"""#);
        assert_eq!(query(Some("SELECT 1")), r#""SELECT 1""#);
    }

    #[test]
    fn reads_each_source_with_its_own_reader() {
        let pandas = find("pandas").unwrap().grammar();
        let line = |path: &str, section| pandas.read(Path::new(path), section).1;
        assert_eq!(
            line("/d/sales.csv", None),
            r#"df = pd.read_csv("/d/sales.csv")"#
        );
        assert_eq!(
            line("/d/s.parquet", None),
            r#"df = pd.read_parquet("/d/s.parquet")"#
        );
        assert_eq!(
            line("/d/book.xlsx", Some("Q1")),
            r#"df = pd.read_excel("/d/book.xlsx", sheet_name="Q1")"#
        );
        assert_eq!(
            line("/d/book.xlsx", None),
            r#"df = pd.read_excel("/d/book.xlsx", sheet_name=0)"#
        );
        assert_eq!(
            pandas.read(Path::new("/d/shop.db"), Some("orders")).0,
            Some("import sqlite3")
        );
        assert_eq!(
            line("/d/x.unknown", None),
            r#"df = pd.read_csv("/d/x.unknown")"#
        );
    }

    #[test]
    fn writes_a_runnable_column_script() {
        let spread = Spread {
            fences: (-3.0, 13.0),
            ..Spread::default()
        };
        for dialect in all() {
            let body = dialect
                .grammar()
                .column("sales", Kind::Numeric, Some(&spread));
            let text = script(dialect, Path::new("/d/sales.csv"), None, body);
            assert!(text.starts_with(dialect.grammar().import));
            assert!(text.contains("import seraplot as sp"));
            assert!(text.contains("-3.0") && text.contains("13.0"));
            assert!(text.contains("sp.histogram(\"sales\""));
            let counts = dialect.grammar().column("city", Kind::Categorical, None);
            assert!(counts.iter().any(|line| line.contains("sp.bar(\"city\"")));
            assert_eq!(counts.len(), 2);
        }
    }
}
