use std::borrow::Cow;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use futures_util::TryStreamExt;
use sera_desktop_core::{source::SourceError, store::Cell};
use tiberius::{AuthMethod, Client, ColumnData, Config, EncryptionLevel, FromSql, QueryItem};
use tokio::net::TcpStream;
use tokio_util::compat::TokioAsyncWriteCompatExt;

use super::{refused, text, Driver, DriverEntry, Link, Rows};

pub struct Mssql;

fn moment(data: &ColumnData<'_>) -> Option<ColumnData<'static>> {
    Some(match data {
        ColumnData::Date(v) => ColumnData::Date(*v),
        ColumnData::Time(v) => ColumnData::Time(*v),
        ColumnData::DateTime(v) => ColumnData::DateTime(*v),
        ColumnData::SmallDateTime(v) => ColumnData::SmallDateTime(*v),
        ColumnData::DateTime2(v) => ColumnData::DateTime2(*v),
        ColumnData::DateTimeOffset(v) => ColumnData::DateTimeOffset(*v),
        _ => return None,
    })
}

fn formatted(data: &ColumnData<'_>) -> Option<String> {
    let owned = moment(data);
    match (data, owned.as_ref()) {
        (ColumnData::Date(_), Some(moment)) => {
            NaiveDate::from_sql(moment).ok()?.map(|d| d.to_string())
        }
        (ColumnData::Time(_), Some(moment)) => {
            NaiveTime::from_sql(moment).ok()?.map(|t| t.to_string())
        }
        (ColumnData::DateTimeOffset(_), Some(moment)) => {
            chrono::DateTime::<chrono::Utc>::from_sql(moment)
                .ok()?
                .map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        }
        (_, Some(moment)) => NaiveDateTime::from_sql(moment)
            .ok()?
            .map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3f").to_string()),
        (ColumnData::Guid(guid), None) => guid.map(|g| g.to_string()),
        (ColumnData::Xml(xml), None) => xml.as_ref().map(|x| x.to_string()),
        _ => None,
    }
}

fn cell<'a>(data: &'a ColumnData<'_>, text_form: Option<&'a str>) -> Cell<'a> {
    if let Some(form) = text_form {
        return Cell::parse(form);
    }
    match data {
        ColumnData::U8(n) => n.map_or(Cell::Empty, |n| Cell::Number(n.into())),
        ColumnData::I16(n) => n.map_or(Cell::Empty, |n| Cell::Number(n.into())),
        ColumnData::I32(n) => n.map_or(Cell::Empty, |n| Cell::Number(n.into())),
        ColumnData::I64(n) => n.map_or(Cell::Empty, |n| Cell::Number(n as f64)),
        ColumnData::F32(n) => n.map_or(Cell::Empty, |n| Cell::Number(n.into())),
        ColumnData::F64(n) => n.map_or(Cell::Empty, Cell::Number),
        ColumnData::Bit(b) => b.map_or(Cell::Empty, |b| {
            Cell::Text(if b { "true" } else { "false" })
        }),
        ColumnData::Numeric(n) => n.map_or(Cell::Empty, |n| {
            Cell::Number(n.value() as f64 / 10f64.powi(i32::from(n.scale())))
        }),
        ColumnData::String(s) => text(s.as_deref()),
        _ => Cell::Empty,
    }
}

async fn run(
    link: &Link,
    password: &str,
    sql: &str,
    rows: &mut Rows<'_>,
) -> Result<(), SourceError> {
    let mut config = Config::new();
    config.host(&link.host);
    config.port(link.port());
    if !link.database.is_empty() {
        config.database(&link.database);
    }
    config.authentication(AuthMethod::sql_server(&link.user, password));
    match link.tls {
        true => config.encryption(EncryptionLevel::Required),
        false => {
            config.encryption(EncryptionLevel::NotSupported);
        }
    }
    config.trust_cert();
    let tcp = TcpStream::connect(config.get_addr())
        .await
        .map_err(refused)?;
    tcp.set_nodelay(true).map_err(refused)?;
    let mut client = Client::connect(config, tcp.compat_write())
        .await
        .map_err(refused)?;
    client
        .simple_query("BEGIN TRANSACTION")
        .await
        .map_err(refused)?
        .into_results()
        .await
        .map_err(refused)?;
    let mut stream = client.simple_query(sql).await.map_err(refused)?;
    while let Some(item) = stream.try_next().await.map_err(refused)? {
        match item {
            QueryItem::Metadata(meta) if meta.result_index() == 0 => rows.header(
                meta.columns()
                    .iter()
                    .map(|c| Cow::Owned(c.name().to_owned())),
            ),
            QueryItem::Row(row) if row.result_index() == 0 => {
                let data: Vec<ColumnData<'_>> = row.into_iter().collect();
                let forms: Vec<Option<String>> = data.iter().map(formatted).collect();
                let cells = data.iter().zip(&forms).map(|(d, f)| cell(d, f.as_deref()));
                if !rows.push(cells)? {
                    break;
                }
            }
            _ => {}
        }
    }
    drop(stream);
    client
        .simple_query("IF @@TRANCOUNT > 0 ROLLBACK")
        .await
        .map_err(refused)?
        .into_results()
        .await
        .map_err(refused)?;
    Ok(())
}

impl Driver for Mssql {
    fn id(&self) -> &'static str {
        "mssql"
    }

    fn label(&self) -> &'static str {
        "SQL Server"
    }

    fn port(&self) -> u16 {
        1433
    }

    fn tables(&self) -> &'static str {
        "SELECT TABLE_SCHEMA + '.' + TABLE_NAME FROM INFORMATION_SCHEMA.TABLES ORDER BY TABLE_TYPE, 1"
    }

    fn quote(&self, part: &str) -> String {
        format!("[{}]", part.replace(']', "]]"))
    }

    fn run(
        &self,
        link: &Link,
        password: &str,
        sql: &str,
        rows: &mut Rows<'_>,
    ) -> Result<(), SourceError> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(refused)?
            .block_on(run(link, password, sql, rows))
    }
}

inventory::submit! { DriverEntry(&Mssql) }
