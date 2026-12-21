use std::borrow::Cow;

use crate::store::{Table, TableBuilder};

use super::{
    chunk::chunks,
    encoding, header,
    scan::{Fields, Records},
    Source, SourceEntry, SourceError, Watch, STEP,
};

pub struct Delimited(pub &'static str, pub u8, pub &'static [&'static str]);

pub fn split(line: &str, delimiter: u8) -> Vec<String> {
    Fields::new(line, delimiter).map(Cow::into_owned).collect()
}

fn rows(
    text: &str,
    delimiter: u8,
    width: usize,
    watch: &Watch,
) -> Result<TableBuilder, SourceError> {
    let mut builder = TableBuilder::with_width(width);
    let mut pending = 0;
    for line in Records::new(text) {
        pending += line.len() + 1;
        if pending >= STEP {
            watch.advance(std::mem::take(&mut pending))?;
        }
        if !line.trim().is_empty() {
            builder.push_row(Fields::new(line, delimiter));
        }
    }
    watch.advance(pending)?;
    Ok(builder)
}

fn budgeted(body: &str, rows: usize) -> &str {
    let end = Records::new(body)
        .filter(|line| !line.trim().is_empty())
        .take(rows)
        .last()
        .map_or(0, |line| {
            line.as_ptr() as usize - body.as_ptr() as usize + line.len()
        });
    &body[..end]
}

pub fn parse(text: &str, delimiter: u8) -> Result<Table, SourceError> {
    parse_watched(text, delimiter, &Watch::default())
}

pub fn parse_watched(text: &str, delimiter: u8, watch: &Watch) -> Result<Table, SourceError> {
    watch.begin(text.len());
    let text = text.trim_start_matches('\u{feff}');
    let mut records = Records::new(text).filter(|record| !record.trim().is_empty());
    let first = records.next().ok_or(SourceError::Empty)?;
    let sample: Vec<Vec<Cow<str>>> = std::iter::once(first)
        .chain(records.take(header::SAMPLE))
        .map(|record| Fields::new(record, delimiter).collect())
        .collect();
    let start = first.as_ptr() as usize - text.as_ptr() as usize;
    let (names, body) = match header::present(&sample) {
        true => (
            header::names(&sample[0]),
            &text[(start + first.len()).min(text.len())..],
        ),
        false => (
            header::generated(sample.iter().map(Vec::len).max().unwrap_or(0)),
            &text[start..],
        ),
    };
    let body = match watch.budgeted() {
        true => budgeted(body, watch.rows()),
        false => body,
    };
    watch.advance(text.len() - body.len())?;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let parts = chunks(body, threads);
    let mut builders = std::thread::scope(|scope| {
        let width = names.len();
        let handles: Vec<_> = parts
            .iter()
            .map(|part| scope.spawn(move || rows(part, delimiter, width, watch)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a parser thread panicked"))
            .collect::<Result<Vec<_>, _>>()
    })?
    .into_iter();
    let mut table = builders
        .next()
        .unwrap_or_else(|| TableBuilder::with_width(names.len()));
    builders.for_each(|part| table.append(part));
    watch.finish();
    Ok(table.named(names).finish())
}

impl Source for Delimited {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.2
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        parse(&encoding::decode(bytes).1, self.1)
    }

    fn stream(&self, bytes: &[u8], watch: &Watch) -> Result<Table, SourceError> {
        parse_watched(&encoding::decode(bytes).1, self.1, watch)
    }
}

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
    fn names_the_columns_of_a_file_without_header() {
        let table = parse("north,3\nsouth,5\neast,8\n", b',').unwrap();
        assert_eq!(table.names(), ["column_1", "column_2"]);
        assert_eq!(table.shape(), (3, 2));
        assert_eq!(
            table.row(0).map(|c| c.to_string()).collect::<Vec<_>>(),
            ["north", "3"]
        );
    }

    #[test]
    fn a_header_may_span_lines_inside_quotes() {
        let table = parse("\"unit\nprice\",qty\n2.5,3\n", b',').unwrap();
        assert_eq!(table.names(), ["unit\nprice", "qty"]);
        assert_eq!(table.shape(), (1, 2));
    }

    #[test]
    fn stops_at_the_row_budget_and_on_cancel() {
        let text: String = std::iter::once("n,label\n".to_owned())
            .chain((0..50_000).map(|i| format!("{i},\"row\n{i}\"\n")))
            .collect();
        let watch = Watch::new(3);
        let head = parse_watched(&text, b',', &watch).unwrap();
        assert_eq!(head.shape(), (3, 2));
        assert_eq!(head.row(2).nth(1).unwrap().to_string(), "row\n2");
        assert_eq!(watch.fraction(), 1.0);
        let all = Watch::default();
        assert_eq!(
            parse_watched(&text, b',', &all).unwrap().shape(),
            (50_000, 2)
        );
        assert_eq!(all.progress().0, text.len());
        let cancelled = Watch::default();
        cancelled.cancel();
        assert_eq!(
            parse_watched(&text, b',', &cancelled).unwrap_err(),
            SourceError::Cancelled
        );
    }

    #[test]
    fn rejects_a_file_without_header() {
        assert!(matches!(parse("\n \n", b','), Err(SourceError::Empty)));
    }
}
