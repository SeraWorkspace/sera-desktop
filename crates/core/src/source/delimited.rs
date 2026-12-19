use std::borrow::Cow;

use crate::store::{Table, TableBuilder};

use super::{
    chunk::chunks,
    scan::{Fields, Lines, Records},
    Source, SourceEntry, SourceError,
};

pub struct Delimited(pub &'static str, pub u8, pub &'static [&'static str]);

pub fn split(line: &str, delimiter: u8) -> Vec<String> {
    Fields::new(line, delimiter).map(Cow::into_owned).collect()
}

fn rows(text: &str, delimiter: u8, width: usize) -> TableBuilder {
    let mut builder = TableBuilder::with_width(width);
    Records::new(text)
        .filter(|line| !line.trim().is_empty())
        .for_each(|line| builder.push_row(Fields::new(line, delimiter)));
    builder
}

pub fn parse(text: &str, delimiter: u8) -> Result<Table, SourceError> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = Lines::new(text);
    let header = lines
        .by_ref()
        .find(|line| !line.trim().is_empty())
        .ok_or(SourceError::Empty)?;
    let names: Vec<String> = Fields::new(header, delimiter)
        .map(|n| n.trim().to_owned())
        .collect();
    let body =
        &text[(header.as_ptr() as usize - text.as_ptr() as usize + header.len()).min(text.len())..];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let parts = chunks(body, threads);
    let mut builders = std::thread::scope(|scope| {
        let width = names.len();
        let handles: Vec<_> = parts
            .iter()
            .map(|part| scope.spawn(move || rows(part, delimiter, width)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a parser thread panicked"))
            .collect::<Vec<_>>()
            .into_iter()
    });
    let mut table = builders
        .next()
        .unwrap_or_else(|| TableBuilder::with_width(names.len()));
    builders.for_each(|part| table.append(part));
    Ok(table.named(names).finish())
}

impl Source for Delimited {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.2
    }

    fn read(&self, text: &str) -> Result<Table, SourceError> {
        parse(text, self.1)
    }
}

inventory::submit! { SourceEntry(&Delimited("csv", b',', &["csv"])) }
inventory::submit! { SourceEntry(&Delimited("tsv", b'\t', &["tsv", "tab"])) }
inventory::submit! { SourceEntry(&Delimited("semicolon", b';', &["ssv"])) }
inventory::submit! { SourceEntry(&Delimited("pipe", b'|', &["psv"])) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Cell;

    #[test]
    fn reads_quoted_fields_and_a_byte_order_mark() {
        let table = parse(
            "\u{feff}city,note\n\"Paris, FR\",\"say \"\"hi\"\"\"\n\nLyon,ok\n",
            b',',
        )
        .unwrap();
        assert_eq!(table.names(), ["city", "note"]);
        assert_eq!(
            table.row(0).collect::<Vec<_>>(),
            vec![Cell::Text("Paris, FR"), Cell::Text("say \"hi\"")]
        );
        assert_eq!(table.shape(), (2, 2));
    }

    #[test]
    fn a_large_file_parses_in_parallel_like_a_small_one() {
        let rows: String = (0..200_000)
            .map(|i| match i % 3 {
                0 => format!("{i},\"north, {}\",{}.5\r\n", i % 7, i),
                1 => format!("{i},south,\n"),
                _ => format!("{i},\"multi\nline\",x{i}\n"),
            })
            .collect();
        let text = format!("id,region,value\n{rows}");
        assert!(text.len() > crate::source::chunk::PARALLEL_THRESHOLD);
        let table = parse(&text, b',').unwrap();
        assert_eq!(table.shape(), (200_000, 3));
        assert_eq!(table.kind("id"), Some(crate::store::Kind::Numeric));
        assert_eq!(table.kind("value"), Some(crate::store::Kind::Categorical));
        let row = |r: usize| table.row(r).map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(row(0), ["0", "north, 0", "0.5"]);
        assert_eq!(row(1), ["1", "south", ""]);
        assert_eq!(row(2), ["2", "multi\nline", "x2"]);
        assert_eq!(row(199_999), ["199999", "south", ""]);
        let ids = table.column("id").unwrap().numbers().unwrap();
        assert!(ids.iter().enumerate().all(|(i, v)| *v == i as f64));
    }

    #[test]
    fn rejects_a_file_without_header() {
        assert!(matches!(parse("\n \n", b','), Err(SourceError::Empty)));
    }
}
