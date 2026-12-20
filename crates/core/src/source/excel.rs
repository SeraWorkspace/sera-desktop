use std::{borrow::Cow, io::Cursor};

use calamine::{open_workbook_auto_from_rs, Data, Range, Reader, Sheets};

use crate::store::{Cell, ColumnBuilder, Precision, Table, TableBuilder};

use super::{header, Source, SourceEntry, SourceError};

const EPOCH: f64 = 25_569.0;
const DAY: f64 = 86_400_000.0;

pub struct Excel;

type Book<'a> = Sheets<Cursor<&'a [u8]>>;

fn book(bytes: &[u8]) -> Result<Book<'_>, SourceError> {
    open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|e| SourceError::Malformed(e.to_string()))
}

fn range(book: &mut Book<'_>, name: &str) -> Result<Range<Data>, SourceError> {
    book.worksheet_range(name)
        .map_err(|e| SourceError::Malformed(format!("sheet {name}: {e}")))
}

fn moment(serial: f64) -> Cell<'static> {
    let ms = ((serial - EPOCH) * DAY).round();
    let precision = match serial.fract() {
        0.0 => Precision::Day,
        f if (f * 1_440.0).fract().abs() < 1e-6 => Precision::Minute,
        _ => Precision::Second,
    };
    Cell::Date(ms, precision)
}

fn cell(data: &Data) -> Cell<'_> {
    match data {
        Data::Int(n) => Cell::Number(*n as f64),
        Data::Float(n) => Cell::Number(*n),
        Data::String(text) | Data::DateTimeIso(text) | Data::DurationIso(text) => Cell::parse(text),
        Data::Bool(flag) => Cell::Text(if *flag { "true" } else { "false" }),
        Data::DateTime(stamp) if stamp.is_datetime() => moment(stamp.as_f64()),
        Data::DateTime(stamp) => Cell::Number(stamp.as_f64()),
        Data::Error(_) | Data::Empty => Cell::Empty,
    }
}

fn text(data: &Data) -> Cow<'_, str> {
    match data {
        Data::String(text) => Cow::Borrowed(text.as_str()),
        Data::Empty => Cow::Borrowed(""),
        other => Cow::Owned(other.to_string()),
    }
}

fn table(range: &Range<Data>) -> Result<Table, SourceError> {
    let rows: Vec<&[Data]> = range.rows().collect();
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if width == 0 {
        return Err(SourceError::Empty);
    }
    let sample: Vec<Vec<Cow<'_, str>>> = rows
        .iter()
        .take(header::SAMPLE)
        .map(|r| r.iter().map(text).collect())
        .collect();
    let (names, body) = match header::present(&sample) {
        true => (header::names(&sample[0]), &rows[1..]),
        false => (header::generated(width), &rows[..]),
    };
    let mut names = names;
    names.extend(header::generated(width).into_iter().skip(names.len()));
    let mut builders: Vec<ColumnBuilder> = (0..width).map(|_| ColumnBuilder::default()).collect();
    for row in body
        .iter()
        .filter(|r| r.iter().any(|d| !matches!(d, Data::Empty)))
    {
        builders.iter_mut().enumerate().for_each(|(i, builder)| {
            builder.push(row.get(i).map_or(Cell::Empty, cell));
        });
    }
    Ok(TableBuilder::from_columns(names, builders).finish())
}

impl Source for Excel {
    fn id(&self) -> &'static str {
        "excel"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["xlsx", "xlsm", "xlsb", "xls", "ods"]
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
        Ok(book(bytes)?.sheet_names())
    }

    fn read_section(&self, bytes: &[u8], section: &str) -> Result<Table, SourceError> {
        table(&range(&mut book(bytes)?, section)?)
    }
}

inventory::submit! { SourceEntry(&Excel) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Kind;

    const BOOK: &[u8] = include_bytes!("../../fixtures/book.xlsx");

    #[test]
    fn lists_sheets_and_reads_the_first_by_default() {
        assert_eq!(Excel.sections(BOOK).unwrap(), ["Sales", "Grid", "Empty"]);
        let table = Excel.read(BOOK).unwrap();
        assert_eq!(table.shape(), (3, 5));
        assert_eq!(
            table.names(),
            ["region", "day", "amount", "units", "active"]
        );
        let kinds: Vec<Kind> = table.columns().map(|(_, c)| c.kind()).collect();
        assert_eq!(
            kinds,
            [
                Kind::Categorical,
                Kind::Date,
                Kind::Numeric,
                Kind::Numeric,
                Kind::Categorical
            ]
        );
        assert_eq!(
            table.column("day").unwrap().cell(0).to_string(),
            "2026-01-05"
        );
        assert!(matches!(
            table.column("amount").unwrap().cell(2),
            Cell::Empty
        ));
    }

    #[test]
    fn reads_a_headerless_sheet_and_rejects_empty_or_unknown_ones() {
        let grid = Excel.read_section(BOOK, "Grid").unwrap();
        assert_eq!(grid.names(), ["column_1", "column_2", "column_3"]);
        assert_eq!(grid.shape(), (2, 3));
        assert_eq!(
            Excel.read_section(BOOK, "Empty").err(),
            Some(SourceError::Empty)
        );
        assert!(matches!(
            Excel.read_section(BOOK, "Nope"),
            Err(SourceError::Malformed(_))
        ));
        assert!(matches!(
            Excel.sections(b"not a workbook"),
            Err(SourceError::Malformed(_))
        ));
    }
}
