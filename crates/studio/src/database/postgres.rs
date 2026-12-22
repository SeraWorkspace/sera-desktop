use std::borrow::Cow;

use postgres::{Client, Config, NoTls, SimpleQueryMessage};
use postgres_native_tls::MakeTlsConnector;
use sera_desktop_core::source::SourceError;

use super::{refused, text, Driver, DriverEntry, Link, Rows};

pub struct Postgres;

fn connect(link: &Link, password: &str) -> Result<Client, SourceError> {
    let mut config = Config::new();
    config
        .host(&link.host)
        .port(link.port())
        .dbname(&link.database)
        .user(&link.user)
        .password(password);
    match link.tls {
        true => {
            let tls = native_tls::TlsConnector::new().map_err(refused)?;
            config.connect(MakeTlsConnector::new(tls))
        }
        false => config.connect(NoTls),
    }
    .map_err(refused)
}

impl Driver for Postgres {
    fn id(&self) -> &'static str {
        "postgres"
    }

    fn label(&self) -> &'static str {
        "PostgreSQL"
    }

    fn port(&self) -> u16 {
        5432
    }

    fn tables(&self) -> &'static str {
        "SELECT table_schema || '.' || table_name FROM information_schema.tables WHERE table_schema NOT IN ('pg_catalog', 'information_schema') ORDER BY table_type, 1"
    }

    fn quote(&self, part: &str) -> String {
        format!("\"{}\"", part.replace('"', "\"\""))
    }

    fn run(
        &self,
        link: &Link,
        password: &str,
        sql: &str,
        rows: &mut Rows<'_>,
    ) -> Result<(), SourceError> {
        let mut client = connect(link, password)?;
        let mut transaction = client
            .build_transaction()
            .read_only(true)
            .start()
            .map_err(refused)?;
        for message in transaction.simple_query(sql).map_err(refused)? {
            match message {
                SimpleQueryMessage::RowDescription(columns) => {
                    rows.header(columns.iter().map(|c| Cow::Borrowed(c.name())))
                }
                SimpleQueryMessage::Row(row) => {
                    rows.header(row.columns().iter().map(|c| Cow::Borrowed(c.name())));
                    if !rows.push((0..row.len()).map(|i| text(row.get(i))))? {
                        break;
                    }
                }
                SimpleQueryMessage::CommandComplete(_) => break,
                _ => {}
            }
        }
        transaction.rollback().map_err(refused)
    }
}

inventory::submit! { DriverEntry(&Postgres) }
