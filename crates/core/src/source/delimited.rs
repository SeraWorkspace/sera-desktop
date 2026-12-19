use crate::store::{Table, TableBuilder};

use super::{Source, SourceEntry, SourceError};

pub struct Delimited(pub &'static str, pub u8, pub &'static [&'static str]);

pub fn split(line: &str, delimiter: u8) -> Vec<String> {
    let (mut fields, mut current, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (c, false) if c as u32 == delimiter as u32 => fields.push(std::mem::take(&mut current)),
            (c, _) => current.push(c),
        }
    }
    fields.push(current);
    fields
}

pub fn parse(text: &str, delimiter: u8) -> Result<Table, SourceError> {
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|line| !line.trim().is_empty());
    let header = lines.next().ok_or(SourceError::Empty)?;
    let mut builder =
        TableBuilder::new(split(header, delimiter).iter().map(|n| n.trim().to_owned()));
    lines.for_each(|line| builder.push_row(split(line, delimiter).iter().map(String::as_str)));
    Ok(builder.finish())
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
    fn rejects_a_file_without_header() {
        assert!(matches!(parse("\n \n", b','), Err(SourceError::Empty)));
    }
}
