use std::borrow::Cow;

use mysql::{prelude::Queryable, AccessMode, Conn, OptsBuilder, SslOpts, TxOpts, Value};
use sera_desktop_core::{source::SourceError, store::Cell};

use super::{refused, text, Driver, DriverEntry, Link, Rows};

pub struct Mysql;

fn cell(value: &Value) -> Cell<'_> {
    match value {
        Value::NULL => Cell::Empty,
        Value::Bytes(bytes) => text(std::str::from_utf8(bytes).ok()),
        Value::Int(n) => Cell::Number(*n as f64),
        Value::UInt(n) => Cell::Number(*n as f64),
        Value::Float(n) => Cell::Number(f64::from(*n)),
        Value::Double(n) => Cell::Number(*n),
        Value::Date(..) | Value::Time(..) => Cell::Empty,
    }
}

fn dated(value: &Value) -> Option<String> {
    match value {
        Value::Date(y, mo, d, 0, 0, 0, 0) => Some(format!("{y:04}-{mo:02}-{d:02}")),
        Value::Date(y, mo, d, h, mi, s, _) => {
            Some(format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}"))
        }
        Value::Time(negative, days, h, mi, s, _) => Some(format!(
            "{}{:02}:{mi:02}:{s:02}",
            if *negative { "-" } else { "" },
            u32::from(*h) + days * 24
        )),
        _ => None,
    }
}

impl Driver for Mysql {
    fn id(&self) -> &'static str {
        "mysql"
    }

    fn label(&self) -> &'static str {
        "MySQL or MariaDB"
    }

    fn port(&self) -> u16 {
        3306
    }

    fn tables(&self) -> &'static str {
        "SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE() ORDER BY table_type, table_name"
    }

    fn quote(&self, part: &str) -> String {
        format!("`{}`", part.replace('`', "``"))
    }

    fn select(&self, table: &str) -> String {
        format!("SELECT * FROM {}", self.quote(table))
    }

    fn run(
        &self,
        link: &Link,
        password: &str,
        sql: &str,
        rows: &mut Rows<'_>,
    ) -> Result<(), SourceError> {
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(link.host.clone()))
            .tcp_port(link.port())
            .db_name(Some(link.database.clone()).filter(|d| !d.is_empty()))
            .user(Some(link.user.clone()))
            .pass(Some(password.to_owned()))
            .ssl_opts(link.tls.then(SslOpts::default));
        let mut connection = Conn::new(options).map_err(refused)?;
        let mut transaction = connection
            .start_transaction(TxOpts::default().set_access_mode(Some(AccessMode::ReadOnly)))
            .map_err(refused)?;
        let mut result = transaction.query_iter(sql).map_err(refused)?;
        if let Some(set) = result.iter() {
            rows.header(
                set.columns()
                    .as_ref()
                    .iter()
                    .map(|c| Cow::Owned(c.name_str().into_owned())),
            );
            for row in set {
                let values = row.map_err(refused)?.unwrap();
                let dates: Vec<Option<String>> = values.iter().map(dated).collect();
                let cells = values
                    .iter()
                    .zip(&dates)
                    .map(|(value, date)| date.as_deref().map_or_else(|| cell(value), Cell::parse));
                if !rows.push(cells)? {
                    break;
                }
            }
        }
        drop(result);
        transaction.rollback().map_err(refused)
    }
}

inventory::submit! { DriverEntry(&Mysql) }
