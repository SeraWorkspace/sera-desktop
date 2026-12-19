use std::collections::HashMap;

use memchr::memchr;
use serde_json::Value;

use crate::store::{Cell, ColumnBuilder, Table, TableBuilder};

use super::{encoding, Source, SourceEntry, SourceError, PARALLEL_THRESHOLD};

const SCALAR: &str = "value";

#[derive(Default)]
struct Columns {
    names: Vec<String>,
    index: HashMap<String, usize>,
    builders: Vec<ColumnBuilder>,
    rows: usize,
}

fn pad(builder: &mut ColumnBuilder, count: usize) {
    (0..count).for_each(|_| builder.push(Cell::Empty));
}

fn flatten(name: &str, value: &Value, emit: &mut impl FnMut(&str, Cell<'_>)) {
    match value {
        Value::Object(map) if !map.is_empty() => map.iter().for_each(|(key, value)| match name {
            "" => flatten(key, value, emit),
            _ => flatten(&format!("{name}.{key}"), value, emit),
        }),
        Value::Null => emit(name, Cell::Empty),
        Value::Bool(flag) => emit(name, Cell::Text(if *flag { "true" } else { "false" })),
        Value::Number(number) => emit(name, number.as_f64().map_or(Cell::Empty, Cell::Number)),
        Value::String(text) => emit(name, Cell::parse(text)),
        other => emit(name, Cell::Text(&other.to_string())),
    }
}

impl Columns {
    fn slot(&mut self, name: &str) -> usize {
        if let Some(index) = self.index.get(name) {
            return *index;
        }
        let mut builder = ColumnBuilder::default();
        pad(&mut builder, self.rows);
        self.index.insert(name.to_owned(), self.builders.len());
        self.names.push(name.to_owned());
        self.builders.push(builder);
        self.builders.len() - 1
    }

    fn push(&mut self, value: &Value) {
        let mut filled = vec![false; self.builders.len()];
        let root = match value {
            Value::Object(_) => "",
            _ => SCALAR,
        };
        flatten(root, value, &mut |name, cell| {
            let index = self.slot(name);
            filled.resize(self.builders.len(), false);
            if !filled[index] {
                filled[index] = true;
                self.builders[index].push(cell);
            }
        });
        self.builders
            .iter_mut()
            .zip(filled.iter().chain(std::iter::repeat(&false)))
            .filter(|(_, filled)| !**filled)
            .for_each(|(builder, _)| builder.push(Cell::Empty));
        self.rows += 1;
    }

    fn merge(&mut self, other: Columns) {
        let mut seen = vec![false; self.builders.len()];
        for (name, builder) in other.names.into_iter().zip(other.builders) {
            let index = self.slot(&name);
            seen.resize(self.builders.len(), false);
            seen[index] = true;
            self.builders[index].append(builder);
        }
        self.builders
            .iter_mut()
            .zip(seen)
            .filter(|(_, seen)| !seen)
            .for_each(|(builder, _)| pad(builder, other.rows));
        self.rows += other.rows;
    }

    fn finish(self) -> Table {
        TableBuilder::from_columns(self.names, self.builders).finish()
    }
}

fn rows(value: &Value) -> Option<&[Value]> {
    match value {
        Value::Array(items) => Some(items),
        Value::Object(map) => map.values().find_map(|v| match v {
            Value::Array(items) if items.iter().any(Value::is_object) => Some(items.as_slice()),
            _ => None,
        }),
        _ => None,
    }
}

fn document(value: &Value) -> Table {
    let mut columns = Columns::default();
    match rows(value) {
        Some(items) => items.iter().for_each(|item| columns.push(item)),
        None => columns.push(value),
    }
    columns.finish()
}

fn lines(text: &str, first: usize) -> Result<Columns, SourceError> {
    let mut columns = Columns::default();
    for (offset, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|e| SourceError::Malformed(format!("line {}: {e}", first + offset + 1)))?;
        columns.push(&value);
    }
    Ok(columns)
}

fn parts(text: &str, count: usize) -> Vec<(usize, &str)> {
    let size = text.len().div_ceil(count.max(1)).max(1);
    let mut parts = Vec::with_capacity(count);
    let (mut start, mut line) = (0, 0);
    while start < text.len() {
        let end = match (start + size).min(text.len()) {
            end if end == text.len() => end,
            end => memchr(b'\n', &text.as_bytes()[end..]).map_or(text.len(), |i| end + i + 1),
        };
        parts.push((line, &text[start..end]));
        line += memchr::memchr_iter(b'\n', &text.as_bytes()[start..end]).count();
        start = end;
    }
    parts
}

fn delimited(text: &str) -> Result<Table, SourceError> {
    let threads = match text.len() >= PARALLEL_THRESHOLD {
        true => std::thread::available_parallelism().map_or(1, |n| n.get()),
        false => 1,
    };
    let parsed: Vec<Result<Columns, SourceError>> = std::thread::scope(|scope| {
        let handles: Vec<_> = parts(text, threads)
            .into_iter()
            .map(|(first, part)| scope.spawn(move || lines(part, first)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a json thread panicked"))
            .collect()
    });
    let mut parsed = parsed.into_iter();
    let mut columns = parsed.next().transpose()?.unwrap_or_default();
    for part in parsed {
        columns.merge(part?);
    }
    match columns.rows {
        0 => Err(SourceError::Empty),
        _ => Ok(columns.finish()),
    }
}

pub fn parse(text: &str) -> Result<Table, SourceError> {
    let text = text.trim_start_matches('\u{feff}');
    match text.trim().is_empty() {
        true => Err(SourceError::Empty),
        false => match serde_json::from_str::<Value>(text) {
            Ok(value) => Ok(document(&value)),
            Err(_) => delimited(text),
        },
    }
}

pub struct Json(pub &'static str, pub &'static [&'static str]);

impl Source for Json {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.1
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        parse(&encoding::decode(bytes).1)
    }
}

inventory::submit! { SourceEntry(&Json("json", &["json"])) }
inventory::submit! { SourceEntry(&Json("ndjson", &["ndjson", "jsonl"])) }

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(table: &Table, row: usize) -> Vec<String> {
        table.row(row).map(|c| c.to_string()).collect()
    }

    #[test]
    fn reads_an_array_of_objects_and_flattens_nested_keys() {
        let table = parse(
            r#"[{"city":"Paris","sales":{"q1":3,"q2":5},"tags":["a"],"open":true},
                {"city":"Lyon","sales":{"q1":2},"extra":null}]"#,
        )
        .unwrap();
        assert_eq!(
            table.names(),
            ["city", "sales.q1", "sales.q2", "tags", "open", "extra"]
        );
        assert_eq!(cells(&table, 0), ["Paris", "3", "5", "[\"a\"]", "true", ""]);
        assert_eq!(cells(&table, 1), ["Lyon", "2", "", "", "", ""]);
        assert_eq!(table.kind("sales.q1"), Some(crate::store::Kind::Numeric));
    }

    #[test]
    fn finds_the_rows_inside_a_wrapping_object_or_reads_a_single_object() {
        let wrapped = parse(r#"{"count":2,"data":[{"x":1},{"x":2}]}"#).unwrap();
        assert_eq!(wrapped.shape(), (2, 1));
        let single = parse(r#"{"x":1,"y":"a"}"#).unwrap();
        assert_eq!(single.shape(), (1, 2));
        let scalars = parse("[1, 2, 3]").unwrap();
        assert_eq!(
            (scalars.names(), scalars.shape()),
            (&["value".to_owned()][..], (3, 1))
        );
    }

    #[test]
    fn reads_line_delimited_json_and_reports_the_broken_line() {
        let table = parse("{\"a\":1}\n\n{\"b\":\"x\"}\r\n{\"a\":3,\"b\":\"y\"}\n").unwrap();
        assert_eq!(table.names(), ["a", "b"]);
        assert_eq!(cells(&table, 1), ["", "x"]);
        assert_eq!(
            parse("{\"a\":1}\n{oops}\n").err(),
            Some(SourceError::Malformed(
                "line 2: key must be a string at line 1 column 2".into()
            ))
        );
        assert_eq!(parse("  \n").err(), Some(SourceError::Empty));
    }

    #[test]
    fn a_large_line_delimited_file_parses_in_parallel_like_a_small_one() {
        let text: String = (0..200_000)
            .map(|i| match i % 3 {
                0 => format!("{{\"id\":{i},\"region\":\"north\"}}\n"),
                1 => format!("{{\"id\":{i}}}\n"),
                _ => format!("{{\"id\":{i},\"late\":{{\"flag\":true}}}}\n"),
            })
            .collect();
        assert!(text.len() > PARALLEL_THRESHOLD);
        let table = parse(&text).unwrap();
        assert_eq!(table.shape(), (200_000, 3));
        assert_eq!(table.names(), ["id", "region", "late.flag"]);
        let ids = table.column("id").unwrap().numbers().unwrap();
        assert!(ids.iter().enumerate().all(|(i, v)| *v == i as f64));
        assert_eq!(cells(&table, 199_999), ["199999", "", ""]);
        assert_eq!(cells(&table, 199_997), ["199997", "", "true"]);
        assert_eq!(cells(&table, 199_998), ["199998", "north", ""]);
    }
}
