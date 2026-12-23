mod arrow;
mod copy;
mod parquet;
mod xlsx;

use std::io::{self, Write};

use crate::store::{Cell, Table};

pub use copy::{copy, Copied};
pub use xlsx::{workbook, Sheet};

pub type Formats = std::collections::BTreeMap<String, String>;

pub type StyledWriter =
    &'static (dyn Fn(&Table, &Formats, &mut dyn Write) -> io::Result<()> + Sync);

pub struct Styled(pub &'static str, pub StyledWriter);

inventory::collect!(Styled);

pub fn styled(extension: &str) -> Option<&'static Styled> {
    let wanted = extension.trim_start_matches('.').to_ascii_lowercase();
    inventory::iter::<Styled>
        .into_iter()
        .find(|styled| styled.0 == wanted)
}

impl Styled {
    pub fn write(&self, table: &Table, formats: &Formats, out: &mut dyn Write) -> io::Result<()> {
        (self.1)(table, formats, out)
    }
}

pub type Writer = &'static (dyn Fn(&Table, &mut dyn Write) -> io::Result<()> + Sync);

pub struct Sink(pub &'static str, pub &'static str, pub Writer);

impl Sink {
    pub fn extension(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn write(&self, table: &Table, out: &mut dyn Write) -> io::Result<()> {
        (self.2)(table, out)
    }

    pub fn bytes(&self, table: &Table) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        self.write(table, &mut out)?;
        Ok(out)
    }
}

inventory::collect!(Sink);

pub fn all() -> impl Iterator<Item = &'static Sink> {
    inventory::iter::<Sink>
        .into_iter()
        .chain(crate::plugin::sinks())
}

pub fn find(extension: &str) -> Option<&'static Sink> {
    let wanted = extension.trim_start_matches('.').to_ascii_lowercase();
    all().find(|sink| sink.extension() == wanted)
}

fn quoted(field: &str, delimiter: char) -> std::borrow::Cow<'_, str> {
    match field.contains([delimiter, '"', '\n', '\r']) {
        true => format!("\"{}\"", field.replace('"', "\"\"")).into(),
        false => field.into(),
    }
}

fn delimited(table: &Table, out: &mut dyn Write, delimiter: char) -> io::Result<()> {
    let separator = delimiter.to_string();
    let line = |fields: Vec<String>| {
        fields
            .iter()
            .map(|f| quoted(f, delimiter))
            .collect::<Vec<_>>()
            .join(&separator)
    };
    let mut out = io::BufWriter::new(out);
    writeln!(out, "{}", line(table.names().to_vec()))?;
    (0..table.shape().0).try_for_each(|row| {
        writeln!(
            out,
            "{}",
            line(table.row(row).map(|c| c.to_string()).collect())
        )
    })?;
    out.flush()
}

fn csv(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    delimited(table, out, ',')
}

fn tsv(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    delimited(table, out, '\t')
}

fn record(table: &Table, row: usize) -> serde_json::Value {
    table
        .names()
        .iter()
        .zip(table.row(row))
        .map(|(name, cell)| {
            let value = match cell {
                Cell::Number(n) => serde_json::json!(n),
                Cell::Empty => serde_json::Value::Null,
                cell => serde_json::json!(cell.to_string()),
            };
            (name.clone(), value)
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

fn json(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    let rows: Vec<_> = (0..table.shape().0).map(|row| record(table, row)).collect();
    serde_json::to_writer_pretty(&mut *out, &rows)?;
    writeln!(out)
}

fn lines(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    let mut out = io::BufWriter::new(out);
    (0..table.shape().0).try_for_each(|row| writeln!(out, "{}", record(table, row)))?;
    out.flush()
}

inventory::submit! { Sink("csv", "Comma-separated values", &csv) }
inventory::submit! { Sink("tsv", "Tab-separated values", &tsv) }
inventory::submit! { Sink("json", "JSON array of records", &json) }
inventory::submit! { Sink("jsonl", "JSON lines", &lines) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table() -> Table {
        let mut builder = TableBuilder::new(["city", "sales"]);
        builder.push_row(["Paris, FR", "3"]);
        builder.push_row(["say \"hi\"", ""]);
        builder.finish()
    }

    fn text(extension: &str) -> String {
        String::from_utf8(find(extension).unwrap().bytes(&table()).unwrap()).unwrap()
    }

    #[test]
    fn writes_quoted_delimited_text() {
        assert_eq!(
            text("csv"),
            "city,sales\n\"Paris, FR\",3\n\"say \"\"hi\"\"\",\n"
        );
        assert_eq!(
            text(".TSV"),
            "city\tsales\nParis, FR\t3\n\"say \"\"hi\"\"\"\t\n"
        );
    }

    #[test]
    fn writes_records_with_numbers_and_nulls() {
        let rows: serde_json::Value = serde_json::from_str(&text("json")).unwrap();
        assert_eq!(rows[0]["sales"], serde_json::json!(3.0));
        assert_eq!(rows[1]["sales"], serde_json::Value::Null);
        assert_eq!(text("jsonl").lines().count(), 2);
        assert_eq!(find(".XLSX").map(Sink::title), Some("Excel workbook"));
    }
}
