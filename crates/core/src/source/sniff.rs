use crate::store::Table;

use super::{delimited, encoding, Source, SourceEntry, SourceError, Watch};

const CANDIDATES: &[u8; 4] = b",\t;|";
const SAMPLE_LINES: usize = 20;

pub fn delimiter(text: &str) -> u8 {
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(SAMPLE_LINES)
        .collect();
    CANDIDATES
        .iter()
        .copied()
        .map(|d| (d, score(&lines, d)))
        .max_by_key(|(_, s)| *s)
        .filter(|(_, s)| *s > 0)
        .map_or(b',', |(d, _)| d)
}

fn score(lines: &[&str], delimiter: u8) -> usize {
    let counts: Vec<usize> = lines
        .iter()
        .map(|l| delimited::split(l, delimiter).len() - 1)
        .collect();
    match counts.first() {
        Some(&first) if first > 0 => {
            let consistent = counts.iter().filter(|&&c| c == first).count();
            consistent * 1000 + first
        }
        _ => 0,
    }
}

pub struct Sniffed(pub &'static str, pub &'static [&'static str]);

impl Source for Sniffed {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.1
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        let text = encoding::decode(bytes).1;
        delimited::parse(&text, delimiter(&text))
    }

    fn stream(&self, bytes: &[u8], watch: &Watch) -> Result<Table, SourceError> {
        let text = encoding::decode(bytes).1;
        delimited::parse_watched(&text, delimiter(&text), watch)
    }
}

inventory::submit! { SourceEntry(&Sniffed("csv", &["csv"])) }
inventory::submit! { SourceEntry(&Sniffed("text", &["txt", "dat"])) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_consistent_delimiter() {
        assert_eq!(delimiter("a;b;c\n1;2,5;3\n4;5;6"), b';');
        assert_eq!(delimiter("a\tb\n1\t2"), b'\t');
        assert_eq!(delimiter("a|b|c\n1|2|3"), b'|');
        assert_eq!(delimiter("\"x, y\",z\n1,2"), b',');
        assert_eq!(delimiter("single"), b',');
    }

    #[test]
    fn reads_a_text_file_with_any_delimiter() {
        let table = Sniffed("text", &["txt"]).read(b"a;b\n1;2\n3;4").unwrap();
        assert_eq!(table.shape(), (2, 2));
    }

    #[test]
    fn a_european_csv_with_semicolons_and_latin_1_is_read() {
        let table = Sniffed("csv", &["csv"])
            .read(b"ville;prix\nOrl\xe9ans;3,5\nN\xeemes;4\n")
            .unwrap();
        assert_eq!(table.names(), ["ville", "prix"]);
        assert_eq!(
            table.row(0).next().map(|c| c.to_string()).as_deref(),
            Some("Orl\u{e9}ans")
        );
    }
}
