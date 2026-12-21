mod mssql;
mod mysql;
mod postgres;
pub mod vault;

use std::borrow::Cow;

use sera_desktop_core::{
    source::{header, Section, Source, SourceEntry, SourceError, Watch},
    store::{Cell, ColumnBuilder, Table, TableBuilder},
};
use serde::{Deserialize, Serialize};

pub const EXTENSION: &str = "seradb";
const CHECK: usize = 4096;
const READING: [&str; 8] = [
    "select", "with", "values", "table", "show", "explain", "describe", "desc",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub tls: bool,
}

impl Link {
    pub fn parse(bytes: &[u8]) -> Result<Self, SourceError> {
        serde_json::from_slice(bytes).map_err(|e| SourceError::Malformed(e.to_string()))
    }

    pub fn driver(&self) -> Result<&'static dyn Driver, SourceError> {
        find(&self.driver).ok_or_else(|| SourceError::Unsupported(self.driver.clone()))
    }

    pub fn port(&self) -> u16 {
        match self.port {
            0 => self.driver().map_or(0, |d| d.port()),
            port => port,
        }
    }

    pub fn password(&self) -> String {
        vault::read(&self.id).unwrap_or_default()
    }
}

pub struct Rows<'a> {
    names: Vec<String>,
    builders: Vec<ColumnBuilder>,
    watch: &'a Watch,
    count: usize,
}

impl<'a> Rows<'a> {
    pub fn new(watch: &'a Watch) -> Self {
        Self {
            names: Vec::new(),
            builders: Vec::new(),
            watch,
            count: 0,
        }
    }

    pub fn header<'n>(&mut self, names: impl IntoIterator<Item = Cow<'n, str>>) {
        if self.names.is_empty() {
            let names: Vec<Cow<'_, str>> = names.into_iter().collect();
            self.names = header::names(&names);
            self.builders = self
                .names
                .iter()
                .map(|_| ColumnBuilder::default())
                .collect();
        }
    }

    pub fn push<'c>(
        &mut self,
        cells: impl IntoIterator<Item = Cell<'c>>,
    ) -> Result<bool, SourceError> {
        self.builders
            .iter_mut()
            .zip(cells)
            .for_each(|(builder, cell)| builder.push(cell));
        self.count += 1;
        if self.count % CHECK == 0 {
            self.watch.advance(CHECK)?;
        }
        Ok(self.count < self.watch.rows())
    }

    pub fn finish(self) -> Result<Table, SourceError> {
        match self.names.is_empty() {
            true => Err(SourceError::Empty),
            false => Ok(TableBuilder::from_columns(self.names, self.builders).finish()),
        }
    }
}

pub fn text(value: Option<&str>) -> Cell<'_> {
    value.map_or(Cell::Empty, Cell::parse)
}

pub trait Driver: Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn port(&self) -> u16;
    fn tables(&self) -> &'static str;
    fn quote(&self, part: &str) -> String;
    fn run(
        &self,
        link: &Link,
        password: &str,
        sql: &str,
        rows: &mut Rows<'_>,
    ) -> Result<(), SourceError>;

    fn select(&self, table: &str) -> String {
        let parts: Vec<String> = table.split('.').map(|part| self.quote(part)).collect();
        format!("SELECT * FROM {}", parts.join("."))
    }
}

pub struct DriverEntry(pub &'static dyn Driver);

inventory::collect!(DriverEntry);

pub fn drivers() -> impl Iterator<Item = &'static dyn Driver> {
    inventory::iter::<DriverEntry>
        .into_iter()
        .map(|entry| entry.0)
}

pub fn find(id: &str) -> Option<&'static dyn Driver> {
    drivers().find(|driver| driver.id() == id)
}

pub fn reads(sql: &str) -> bool {
    let first = sql
        .trim_start_matches(|c: char| c.is_whitespace() || c == '(')
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    READING.contains(&first.as_str())
}

pub fn refused(error: impl ToString) -> SourceError {
    SourceError::Query(error.to_string())
}

pub struct Database;

impl Database {
    fn query(link: &Link, password: &str, sql: &str, watch: &Watch) -> Result<Table, SourceError> {
        if !reads(sql) {
            return Err(SourceError::Query(
                "only queries that read data can run".into(),
            ));
        }
        watch.begin(0);
        let mut rows = Rows::new(watch);
        link.driver()?.run(link, password, sql, &mut rows)?;
        watch.finish();
        rows.finish().map(|table| watch.head(table))
    }
}

impl Source for Database {
    fn id(&self) -> &'static str {
        "database"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &[EXTENSION]
    }

    fn section(&self) -> Section {
        Section("table", true)
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        let first = self
            .sections(bytes)?
            .into_iter()
            .next()
            .ok_or(SourceError::Empty)?;
        self.read_section(bytes, &first)
    }

    fn sections(&self, bytes: &[u8]) -> Result<Vec<String>, SourceError> {
        let link = Link::parse(bytes)?;
        let listed = Self::query(
            &link,
            &link.password(),
            link.driver()?.tables(),
            &Watch::default(),
        )?;
        let names = listed.columns().next().map(|(_, column)| column);
        Ok(names.map_or_else(Vec::new, |column| {
            (0..column.len())
                .map(|row| column.cell(row).to_string())
                .collect()
        }))
    }

    fn read_section(&self, bytes: &[u8], section: &str) -> Result<Table, SourceError> {
        self.stream_section(bytes, section, &Watch::default())
    }

    fn stream_section(
        &self,
        bytes: &[u8],
        section: &str,
        watch: &Watch,
    ) -> Result<Table, SourceError> {
        let link = Link::parse(bytes)?;
        let sql = match self.sections(bytes)?.iter().any(|name| name == section) {
            true => link.driver()?.select(section),
            false => section.to_owned(),
        };
        Self::query(&link, &link.password(), &sql, watch)
    }
}

inventory::submit! { SourceEntry(&Database) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_every_driver_and_the_connection_files() {
        let ids: Vec<_> = drivers().map(|d| d.id()).collect();
        assert!(["postgres", "mysql", "mssql"]
            .iter()
            .all(|id| ids.contains(id)));
        assert_eq!(
            sera_desktop_core::source::for_extension("SERADB").map(|s| s.id()),
            Some("database")
        );
        let link = Link::parse(br#"{"driver":"postgres","host":"db"}"#).unwrap();
        assert_eq!((link.port(), link.host.as_str()), (5432, "db"));
        assert!(Link::parse(b"nope").is_err());
        let odd = Link::parse(br#"{"driver":"oracle"}"#).unwrap();
        assert_eq!(
            odd.driver().err(),
            Some(SourceError::Unsupported("oracle".into()))
        );
    }

    #[test]
    fn only_reading_queries_pass_and_names_are_quoted_per_dialect() {
        assert!(reads("  (SELECT 1)"));
        assert!(reads("with x as (select 1) select * from x"));
        assert!(!reads("DELETE FROM sales"));
        assert!(!reads("update t set a = 1"));
        assert!(!reads(""));
        let select = |id: &str, table: &str| find(id).unwrap().select(table);
        assert_eq!(
            select("postgres", "public.odd\"name"),
            "SELECT * FROM \"public\".\"odd\"\"name\""
        );
        assert_eq!(select("mysql", "we`ird"), "SELECT * FROM `we``ird`");
        assert_eq!(select("mssql", "dbo.a]b"), "SELECT * FROM [dbo].[a]]b]");
        let link = Link::parse(br#"{"driver":"mysql"}"#).unwrap();
        assert_eq!(
            Database::query(&link, "", "DROP TABLE x", &Watch::default()).unwrap_err(),
            SourceError::Query("only queries that read data can run".into())
        );
    }

    #[test]
    fn rows_build_a_table_honour_the_budget_and_cancel() {
        let watch = Watch::new(2);
        let mut rows = Rows::new(&watch);
        rows.header(["n", "n"].map(Cow::Borrowed));
        assert!(rows.push([Cell::Number(1.0), Cell::Text("a")]).unwrap());
        assert!(!rows.push([text(Some("2")), text(None)]).unwrap());
        let table = rows.finish().unwrap();
        assert_eq!(table.shape(), (2, 2));
        assert_eq!(table.names()[0], "n");
        assert_ne!(table.names()[0], table.names()[1]);
        assert_eq!(Rows::new(&watch).finish().unwrap_err(), SourceError::Empty);
        let stopped = Watch::default();
        stopped.cancel();
        let mut rows = Rows::new(&stopped);
        rows.header([Cow::Borrowed("n")]);
        let result = (0..CHECK).try_for_each(|_| rows.push([Cell::Number(1.0)]).map(drop));
        assert_eq!(result, Err(SourceError::Cancelled));
    }

    fn live(id: &str) -> Option<(Link, String)> {
        let spec = std::env::var(format!("SERA_TEST_{}", id.to_ascii_uppercase())).ok()?;
        let mut link = Link {
            driver: id.into(),
            ..Link::default()
        };
        let mut password = String::new();
        for (key, value) in spec.split(';').filter_map(|pair| pair.split_once('=')) {
            match key {
                "host" => link.host = value.into(),
                "port" => link.port = value.parse().unwrap_or(0),
                "user" => link.user = value.into(),
                "database" => link.database = value.into(),
                "password" => password = value.into(),
                _ => {}
            }
        }
        Some((link, password))
    }

    #[test]
    fn reads_from_live_servers_when_they_are_configured() {
        let sql = "SELECT 1 AS n, 'north' AS region, CAST('2024-01-05' AS DATE) AS day UNION ALL SELECT 2, 'south', CAST('2024-02-07' AS DATE)";
        for driver in drivers() {
            let Some((link, password)) = live(driver.id()) else {
                continue;
            };
            let table = Database::query(&link, &password, sql, &Watch::default()).unwrap();
            assert_eq!(table.shape(), (2, 3), "{}", driver.id());
            let kinds: Vec<_> = table.columns().map(|(_, c)| c.kind()).collect();
            assert_eq!(
                kinds,
                [
                    sera_desktop_core::Kind::Numeric,
                    sera_desktop_core::Kind::Categorical,
                    sera_desktop_core::Kind::Date
                ],
                "{}",
                driver.id()
            );
            assert_eq!(
                table.row(1).map(|c| c.to_string()).collect::<Vec<_>>()[..2],
                ["2", "south"]
            );
            let head = Database::query(&link, &password, sql, &Watch::new(1)).unwrap();
            assert_eq!(head.shape(), (1, 3), "{}", driver.id());
            Database::query(&link, &password, driver.tables(), &Watch::default())
                .or_else(|e| match e {
                    SourceError::Empty => Ok(Table::default()),
                    e => Err(e),
                })
                .unwrap();
        }
    }
}
