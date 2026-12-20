use std::borrow::Cow;

use rusqlite::{types::ValueRef, Connection, Statement};

use crate::store::{Cell, ColumnBuilder, Table, TableBuilder};

use super::{header, Section, Source, SourceEntry, SourceError};

const TABLES: &str = "SELECT name FROM sqlite_schema WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY type, name";

pub struct Sqlite;

fn fault(error: rusqlite::Error) -> SourceError {
    SourceError::Malformed(error.to_string())
}

fn connect(bytes: &[u8]) -> Result<Connection, SourceError> {
    let mut connection = Connection::open_in_memory().map_err(fault)?;
    connection
        .deserialize_read_exact("main", bytes, bytes.len(), true)
        .map_err(fault)?;
    Ok(connection)
}

fn names(connection: &Connection) -> Result<Vec<String>, SourceError> {
    let mut statement = connection.prepare(TABLES).map_err(fault)?;
    let rows = statement.query_map([], |row| row.get(0)).map_err(fault)?;
    rows.collect::<Result<_, _>>().map_err(fault)
}

fn quoted(name: &str) -> String {
    format!("SELECT * FROM \"{}\"", name.replace('"', "\"\""))
}

fn cell(value: ValueRef<'_>) -> Cell<'_> {
    match value {
        ValueRef::Integer(n) => Cell::Number(n as f64),
        ValueRef::Real(n) => Cell::Number(n),
        ValueRef::Text(text) => std::str::from_utf8(text).map_or(Cell::Empty, Cell::parse),
        ValueRef::Null | ValueRef::Blob(_) => Cell::Empty,
    }
}

fn refused(error: rusqlite::Error) -> SourceError {
    SourceError::Query(error.to_string())
}

fn table(connection: &Connection, sql: &str) -> Result<Table, SourceError> {
    let mut statement: Statement<'_> = connection.prepare(sql).map_err(refused)?;
    if !statement.readonly() {
        return Err(SourceError::Query(
            "only queries that read data can run".into(),
        ));
    }
    let header: Vec<Cow<'_, str>> = statement
        .column_names()
        .map(|name| Cow::Owned(name.to_owned()))
        .collect();
    if header.is_empty() {
        return Err(SourceError::Empty);
    }
    let names = header::names(&header);
    let mut builders: Vec<ColumnBuilder> = names.iter().map(|_| ColumnBuilder::default()).collect();
    let mut rows = statement.query([]).map_err(refused)?;
    while let Some(row) = rows.next().map_err(refused)? {
        for (index, builder) in builders.iter_mut().enumerate() {
            builder.push(row.get_ref(index).map_or(Cell::Empty, cell));
        }
    }
    Ok(TableBuilder::from_columns(names, builders).finish())
}

impl Source for Sqlite {
    fn id(&self) -> &'static str {
        "sqlite"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["sqlite", "sqlite3", "db", "db3"]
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
        names(&connect(bytes)?)
    }

    fn read_section(&self, bytes: &[u8], section: &str) -> Result<Table, SourceError> {
        let connection = connect(bytes)?;
        let sql = match names(&connection)?.iter().any(|name| name == section) {
            true => quoted(section),
            false => section.to_owned(),
        };
        table(&connection, &sql)
    }
}

inventory::submit! { SourceEntry(&Sqlite) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Kind;

    fn database() -> Vec<u8> {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE sales (region TEXT, day TEXT, amount REAL, units INTEGER);
                 INSERT INTO sales VALUES ('North', '2024-01-05', 12.5, 3), ('South', '2024-01-06', NULL, 7), ('North', '2024-01-07', 4.0, 1);
                 CREATE TABLE \"odd \"\"name\" (x INTEGER);
                 INSERT INTO \"odd \"\"name\" VALUES (1), (2);
                 CREATE VIEW north AS SELECT * FROM sales WHERE region = 'North';",
            )
            .unwrap();
        connection.serialize("main").unwrap().to_vec()
    }

    #[test]
    fn lists_tables_then_views_and_reads_the_first() {
        let bytes = database();
        assert_eq!(
            Sqlite.sections(&bytes).unwrap(),
            ["odd \"name", "sales", "north"]
        );
        let sales = Sqlite.read_section(&bytes, "sales").unwrap();
        assert_eq!(sales.shape(), (3, 4));
        let kinds: Vec<Kind> = sales.columns().map(|(_, c)| c.kind()).collect();
        assert_eq!(
            kinds,
            [Kind::Categorical, Kind::Date, Kind::Numeric, Kind::Numeric]
        );
        assert_eq!(Sqlite.read(&bytes).unwrap().shape(), (2, 1));
        assert_eq!(
            Sqlite.read_section(&bytes, "north").unwrap().shape(),
            (2, 4)
        );
    }

    #[test]
    fn runs_read_only_queries_and_refuses_writes() {
        let bytes = database();
        let grouped = Sqlite
            .read_section(
                &bytes,
                "SELECT region, SUM(units) AS units FROM sales GROUP BY region ORDER BY region",
            )
            .unwrap();
        assert_eq!(grouped.shape(), (2, 2));
        assert_eq!(grouped.names(), ["region", "units"]);
        assert_eq!(
            Sqlite
                .read_section(&bytes, "DELETE FROM sales")
                .unwrap_err()
                .to_string(),
            "the query cannot run: only queries that read data can run"
        );
        assert!(matches!(
            Sqlite.read_section(&bytes, "SELECT * FROM nowhere"),
            Err(SourceError::Query(_))
        ));
        assert!(Sqlite.sections(b"not a database").is_err());
    }
}
