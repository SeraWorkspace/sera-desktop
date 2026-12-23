use std::{
    fmt::Write as _,
    io::{self, Cursor, Write},
};

use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

use super::{Formats, Sink, Styled};
use crate::store::{Cell, Column, Precision, Table};

pub const ROWS: usize = 1_048_575;
const NAME: usize = 31;
const TEXT: usize = 32_767;
const SAMPLE: usize = 2_000;
const FLUSH: usize = 1 << 16;
const EPOCH: f64 = 25_569.0;
const DAY: f64 = 86_400_000.0;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="3"><numFmt numFmtId="164" formatCode="yyyy\-mm\-dd"/><numFmt numFmtId="165" formatCode="yyyy\-mm\-dd\ hh:mm:ss"/><numFmt numFmtId="166" formatCode="yyyy\-mm"/></numFmts><fonts count="2"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style="thin"><color auto="1"/></bottom><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="5"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="1" xfId="0" applyFont="1" applyBorder="1"/><xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="165" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="166" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Typed {
    Number,
    Date(u8),
    Boolean,
    Text,
}

fn typed(column: &Column) -> Typed {
    match column {
        Column::Numeric(..) => Typed::Number,
        Column::Date(_, _, Precision::Month) => Typed::Date(4),
        Column::Date(_, _, Precision::Day) => Typed::Date(2),
        Column::Date(..) => Typed::Date(3),
        Column::Text(_, dictionary, _) => {
            let flags = dictionary
                .values()
                .filter(|v| !v.is_empty())
                .all(|v| v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false"));
            match flags && !dictionary.is_empty() {
                true => Typed::Boolean,
                false => Typed::Text,
            }
        }
    }
}

pub struct Sheet<'a>(pub &'a str, pub &'a Table, pub &'a Formats);

const FIRST_FORMAT: usize = 167;
const FIRST_STYLE: usize = 5;

struct Codes(Vec<String>);

impl Codes {
    fn of(sheets: &[Sheet<'_>]) -> Self {
        let mut codes: Vec<String> = sheets
            .iter()
            .flat_map(|Sheet(_, _, formats)| formats.values().cloned())
            .collect();
        codes.sort();
        codes.dedup();
        Self(codes)
    }

    fn style(&self, code: &str) -> Option<u8> {
        self.0
            .iter()
            .position(|c| c == code)
            .and_then(|at| u8::try_from(FIRST_STYLE + at).ok())
    }

    fn sheet(&self) -> String {
        let mut formats = String::new();
        let mut styles = String::new();
        self.0.iter().enumerate().for_each(|(at, code)| {
            let id = FIRST_FORMAT + at;
            let _ = write!(formats, r#"<numFmt numFmtId="{id}" formatCode=""#);
            escape(code, &mut formats);
            formats.push_str(r#""/>"#);
            let _ = write!(
                styles,
                r#"<xf numFmtId="{id}" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#
            );
        });
        let count = self.0.len();
        STYLES
            .replace(
                r#"<numFmts count="3">"#,
                &format!(r#"<numFmts count="{}">"#, 3 + count),
            )
            .replace("</numFmts>", &format!("{formats}</numFmts>"))
            .replace(
                r#"<cellXfs count="5">"#,
                &format!(r#"<cellXfs count="{}">"#, FIRST_STYLE + count),
            )
            .replace("</cellXfs>", &format!("{styles}</cellXfs>"))
    }
}

fn letters(mut index: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

fn escape(text: &str, out: &mut String) {
    text.chars().take(TEXT).for_each(|c| match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\t' | '\n' | '\r' => out.push(c),
        c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
        c => out.push(c),
    })
}

fn title(name: &str, taken: &[String]) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
        .collect();
    let clean = clean.trim_matches('\'').trim();
    let base: String = match clean.is_empty() {
        true => "Sheet".into(),
        false => clean.chars().take(NAME).collect(),
    };
    (1..)
        .map(|n| match n {
            1 => base.clone(),
            n => {
                let suffix = format!(" ({n})");
                let kept: String = base.chars().take(NAME - suffix.len()).collect();
                format!("{kept}{suffix}")
            }
        })
        .find(|candidate| {
            !taken
                .iter()
                .any(|t| t.to_lowercase() == candidate.to_lowercase())
        })
        .unwrap_or(base)
}

fn width(table: &Table, index: usize, name: &str) -> f64 {
    let (_, column) = table.columns().nth(index).expect("index is in range");
    let rows = table.shape().0.min(SAMPLE);
    let widest = (0..rows)
        .map(|row| column.cell(row).to_string().chars().count())
        .chain([name.chars().count() + 2])
        .max()
        .unwrap_or(8);
    (widest as f64 + 2.0).clamp(6.0, 60.0)
}

fn cell(
    out: &mut String,
    reference: &str,
    row: usize,
    value: Cell<'_>,
    kind: Typed,
    look: Option<u8>,
) {
    match (value, kind) {
        (Cell::Empty, _) => {}
        (Cell::Number(n), _) if !n.is_finite() => {}
        (Cell::Number(n), _) => match look {
            Some(style) => {
                let _ = write!(out, r#"<c r="{reference}{row}" s="{style}"><v>{n}</v></c>"#);
            }
            None => {
                let _ = write!(out, r#"<c r="{reference}{row}"><v>{n}</v></c>"#);
            }
        },
        (Cell::Date(ms, _), Typed::Date(style)) => {
            let style = look.unwrap_or(style);
            let serial = ms / DAY + EPOCH;
            let _ = write!(
                out,
                r#"<c r="{reference}{row}" s="{style}"><v>{serial}</v></c>"#
            );
        }
        (Cell::Text(text), Typed::Boolean) => {
            let flag = u8::from(text.eq_ignore_ascii_case("true"));
            let _ = write!(out, r#"<c r="{reference}{row}" t="b"><v>{flag}</v></c>"#);
        }
        (value, _) => {
            let _ = write!(
                out,
                r#"<c r="{reference}{row}" t="inlineStr"><is><t xml:space="preserve">"#
            );
            escape(&value.to_string(), out);
            out.push_str("</t></is></c>");
        }
    }
}

fn sheet(
    table: &Table,
    rows: std::ops::Range<usize>,
    looks: &[Option<u8>],
    out: &mut dyn Write,
) -> io::Result<()> {
    let names = table.names();
    let references: Vec<String> = (0..names.len()).map(letters).collect();
    let kinds: Vec<Typed> = table.columns().map(|(_, c)| typed(c)).collect();
    let columns: Vec<&Column> = table.columns().map(|(_, c)| c).collect();
    let last = references.last().cloned().unwrap_or_else(|| "A".into());
    let bottom = rows.len() + 1;
    let mut text = String::with_capacity(FLUSH * 2);
    text.push_str(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#);
    let _ = write!(text, r#"<dimension ref="A1:{last}{bottom}"/>"#);
    text.push_str(r#"<sheetViews><sheetView tabSelected="0" workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft"/></sheetView></sheetViews><sheetFormatPr defaultRowHeight="15"/>"#);
    if !names.is_empty() {
        text.push_str("<cols>");
        names.iter().enumerate().for_each(|(i, name)| {
            let _ = write!(
                text,
                r#"<col min="{n}" max="{n}" width="{w}" customWidth="1"/>"#,
                n = i + 1,
                w = width(table, i, name)
            );
        });
        text.push_str("</cols>");
    }
    text.push_str(r#"<sheetData><row r="1">"#);
    names.iter().zip(&references).for_each(|(name, reference)| {
        let _ = write!(
            text,
            r#"<c r="{reference}1" s="1" t="inlineStr"><is><t xml:space="preserve">"#
        );
        escape(name, &mut text);
        text.push_str("</t></is></c>");
    });
    text.push_str("</row>");
    for (at, row) in rows.enumerate() {
        let line = at + 2;
        let _ = write!(text, r#"<row r="{line}">"#);
        columns
            .iter()
            .zip(&references)
            .zip(&kinds)
            .zip(looks)
            .for_each(|(((column, reference), kind), look)| {
                cell(&mut text, reference, line, column.cell(row), *kind, *look)
            });
        text.push_str("</row>");
        if text.len() > FLUSH {
            out.write_all(text.as_bytes())?;
            text.clear();
        }
    }
    text.push_str("</sheetData>");
    if !names.is_empty() {
        let _ = write!(text, r#"<autoFilter ref="A1:{last}{bottom}"/>"#);
    }
    text.push_str(r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/></worksheet>"#);
    out.write_all(text.as_bytes())
}

type Part<'a> = (String, &'a Table, std::ops::Range<usize>, Vec<Option<u8>>);

fn parts<'a>(sheets: &[Sheet<'a>], codes: &Codes) -> Vec<Part<'a>> {
    let mut taken: Vec<String> = Vec::new();
    let mut parts = Vec::new();
    for Sheet(name, table, formats) in sheets {
        let looks: Vec<Option<u8>> = table
            .names()
            .iter()
            .map(|name| formats.get(name).and_then(|code| codes.style(code)))
            .collect();
        let rows = table.shape().0;
        let pieces = rows.div_ceil(ROWS).max(1);
        for piece in 0..pieces {
            let wanted = match piece {
                0 => name.to_string(),
                n => format!("{name} ({})", n + 1),
            };
            let named = title(&wanted, &taken);
            taken.push(named.clone());
            parts.push((
                named,
                *table,
                piece * ROWS..((piece + 1) * ROWS).min(rows),
                looks.clone(),
            ));
        }
    }
    parts
}

pub fn workbook(sheets: &[Sheet<'_>], out: &mut dyn Write) -> io::Result<()> {
    let codes = Codes::of(sheets);
    let parts = parts(sheets, &codes);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(false);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut content = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
    );
    let mut book = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><bookViews><workbookView/></bookViews><sheets>"#,
    );
    let mut links = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    let mut filters = String::new();
    for (i, (name, table, rows, _)) in parts.iter().enumerate() {
        let n = i + 1;
        let _ = write!(
            content,
            r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        );
        book.push_str(r#"<sheet name=""#);
        escape(name, &mut book);
        let _ = write!(book, r#"" sheetId="{n}" r:id="rId{n}"/>"#);
        let _ = write!(
            links,
            r#"<Relationship Id="rId{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{n}.xml"/>"#
        );
        let width = table.shape().1;
        if width > 0 {
            let _ = write!(
                filters,
                r#"<definedName name="_xlnm._FilterDatabase" localSheetId="{i}" hidden="1">'"#
            );
            escape(&name.replace('\'', "''"), &mut filters);
            let _ = write!(
                filters,
                "'!$A$1:${}${}</definedName>",
                letters(width - 1),
                rows.len() + 1
            );
        }
    }
    content.push_str(r#"<Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/></Types>"#);
    book.push_str("</sheets>");
    if !filters.is_empty() {
        let _ = write!(book, "<definedNames>{filters}</definedNames>");
    }
    book.push_str("</workbook>");
    let _ = write!(
        links,
        r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
        parts.len() + 1
    );
    let fixed = [
        ("[Content_Types].xml", content),
        ("_rels/.rels", ROOT_RELS.replace("</Relationships>", r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/></Relationships>"#)),
        ("docProps/app.xml", r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Sera Desktop</Application></Properties>"#.to_owned()),
        ("xl/workbook.xml", book),
        ("xl/_rels/workbook.xml.rels", links),
        ("xl/styles.xml", codes.sheet()),
    ];
    for (path, text) in fixed {
        zip.start_file(path, options).map_err(io::Error::other)?;
        zip.write_all(text.as_bytes())?;
    }
    for (i, (_, table, rows, looks)) in parts.iter().enumerate() {
        zip.start_file(format!("xl/worksheets/sheet{}.xml", i + 1), options)
            .map_err(io::Error::other)?;
        sheet(table, rows.clone(), looks, &mut zip)?;
    }
    let bytes = zip.finish().map_err(io::Error::other)?.into_inner();
    out.write_all(&bytes)
}

fn styled(table: &Table, formats: &Formats, out: &mut dyn Write) -> io::Result<()> {
    workbook(&[Sheet("Data", table, formats)], out)
}

fn xlsx(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    styled(table, &Formats::new(), out)
}

inventory::submit! { Sink("xlsx", "Excel workbook", &xlsx) }
inventory::submit! { Styled("xlsx", &styled) }

#[cfg(test)]
mod tests {
    use std::io::Read;

    use zip::ZipArchive;

    use super::*;
    use crate::{sink::find, store::TableBuilder};

    fn table() -> Table {
        let mut builder = TableBuilder::new(["day", "city", "sales", "paid"]);
        builder.push_row(["2025-03-01", "Paris & <Lyon>", "1250.5", "true"]);
        builder.push_row(["2025-03-02", "Nice", "", "FALSE"]);
        builder.finish()
    }

    fn entry(bytes: &[u8], name: &str) -> String {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn writes_typed_cells_with_a_frozen_filtered_header() {
        let bytes = find("xlsx").unwrap().bytes(&table()).unwrap();
        let data = entry(&bytes, "xl/worksheets/sheet1.xml");
        assert!(data.contains(r#"<c r="A2" s="2"><v>45717</v></c>"#));
        assert!(data.contains(r#"<c r="C2"><v>1250.5</v></c>"#));
        assert!(data.contains(r#"<c r="D2" t="b"><v>1</v></c>"#));
        assert!(data.contains(r#"<c r="D3" t="b"><v>0</v></c>"#));
        assert!(data.contains("Paris &amp; &lt;Lyon&gt;"));
        assert!(!data.contains(r#"r="C3""#));
        assert!(
            data.contains(r#"<c r="A1" s="1" t="inlineStr"><is><t xml:space="preserve">day</t>"#)
        );
        assert!(data.contains(r#"state="frozen""#));
        assert!(data.contains(r#"<autoFilter ref="A1:D3"/>"#));
        assert!(data.contains(r#"<col min="2" max="2" width="16" customWidth="1"/>"#));
        let book = entry(&bytes, "xl/workbook.xml");
        assert!(book.contains(r#"<sheet name="Data" sheetId="1" r:id="rId1"/>"#));
        assert!(book.contains("'Data'!$A$1:$D$3"));
    }

    #[test]
    fn reads_back_with_its_types() {
        use crate::source::Source;
        let bytes = find("xlsx").unwrap().bytes(&table()).unwrap();
        let read = crate::source::Excel.read(&bytes).unwrap();
        assert_eq!(read.names(), table().names());
        assert_eq!(read.shape(), (2, 4));
        assert_eq!(
            read.column("day").unwrap().precision(),
            Some(Precision::Day)
        );
        assert_eq!(read.column("sales").unwrap().numbers().unwrap()[0], 1250.5);
        assert_eq!(
            read.column("city").unwrap().cell(0).to_string(),
            "Paris & <Lyon>"
        );
    }

    #[test]
    fn names_columns_and_sheets_like_excel() {
        assert_eq!(
            [0, 25, 26, 51, 52, 701, 702].map(letters),
            ["A", "Z", "AA", "AZ", "BA", "ZZ", "AAA"]
        );
        let taken = vec!["Sales".to_string()];
        assert_eq!(title("sales", &taken), "sales (2)");
        assert_eq!(title("a/b:c*?", &[]), "abc");
        assert_eq!(title("", &[]), "Sheet");
        assert_eq!(title(&"x".repeat(40), &[]).chars().count(), 31);
    }

    #[test]
    fn applies_the_number_format_of_each_column() {
        let formats = Formats::from([
            ("sales".to_string(), "#,##0\\ \"€\"".to_string()),
            ("day".to_string(), "dd/mm/yyyy".to_string()),
        ]);
        let mut bytes = Vec::new();
        crate::sink::styled("xlsx")
            .unwrap()
            .write(&table(), &formats, &mut bytes)
            .unwrap();
        let styles = entry(&bytes, "xl/styles.xml");
        assert!(styles.contains(r#"<numFmts count="5">"#));
        assert!(styles.contains(r##"<numFmt numFmtId="167" formatCode="#,##0\ &quot;€&quot;"/>"##));
        assert!(styles.contains(r#"<numFmt numFmtId="168" formatCode="dd/mm/yyyy"/>"#));
        assert!(styles.contains(r#"<cellXfs count="7">"#));
        let data = entry(&bytes, "xl/worksheets/sheet1.xml");
        assert!(data.contains(r#"<c r="C2" s="5"><v>1250.5</v></c>"#));
        assert!(data.contains(r#"<c r="A2" s="6"><v>45717</v></c>"#));
        let read = crate::source::Source::read(&crate::source::Excel, &bytes).unwrap();
        assert_eq!(read.shape(), (2, 4));
    }

    #[test]
    fn puts_several_tables_in_one_workbook() {
        let (first, second) = (table(), table());
        let mut bytes = Vec::new();
        workbook(
            &[
                Sheet("North", &first, &Formats::new()),
                Sheet("North", &second, &Formats::new()),
            ],
            &mut bytes,
        )
        .unwrap();
        let book = entry(&bytes, "xl/workbook.xml");
        assert!(book.contains(r#"name="North (2)""#));
        assert!(entry(&bytes, "xl/worksheets/sheet2.xml").contains("Nice"));
        assert!(entry(&bytes, "[Content_Types].xml").contains("sheet2.xml"));
    }
}
