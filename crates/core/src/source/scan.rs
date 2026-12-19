use std::borrow::Cow;

use memchr::{memchr, memchr_iter};

pub struct Lines<'a>(&'a str);

impl<'a> Lines<'a> {
    pub fn new(text: &'a str) -> Self {
        Self(text)
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        if self.0.is_empty() {
            return None;
        }
        let end = memchr(b'\n', self.0.as_bytes()).unwrap_or(self.0.len());
        let line = &self.0[..end];
        self.0 = self.0.get(end + 1..).unwrap_or_default();
        Some(line.strip_suffix('\r').unwrap_or(line))
    }
}

pub struct Records<'a>(&'a str);

impl<'a> Records<'a> {
    pub fn new(text: &'a str) -> Self {
        Self(text)
    }

    fn end(&self) -> usize {
        let bytes = self.0.as_bytes();
        let mut end = memchr(b'\n', bytes).unwrap_or(bytes.len());
        if memchr(b'"', &bytes[..end]).is_none() {
            return end;
        }
        let mut open = quotes(&self.0[..end]) % 2 == 1;
        while open && end < bytes.len() {
            let next = memchr(b'\n', &bytes[end + 1..]).map_or(bytes.len(), |i| end + 1 + i);
            open ^= quotes(&self.0[end..next]) % 2 == 1;
            end = next;
        }
        end
    }
}

impl<'a> Iterator for Records<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        if self.0.is_empty() {
            return None;
        }
        let end = self.end();
        let record = &self.0[..end];
        self.0 = self.0.get(end + 1..).unwrap_or_default();
        Some(record.strip_suffix('\r').unwrap_or(record))
    }
}

pub struct Fields<'a> {
    rest: Option<&'a str>,
    delimiter: u8,
}

impl<'a> Fields<'a> {
    pub fn new(line: &'a str, delimiter: u8) -> Self {
        Self {
            rest: Some(line),
            delimiter,
        }
    }

    fn quoted(&mut self, line: &'a str) -> Cow<'a, str> {
        let bytes = line.as_bytes();
        let (mut at, mut escaped) = (1, false);
        let close = loop {
            match memchr(b'"', &bytes[at..]) {
                Some(i) if bytes.get(at + i + 1) == Some(&b'"') => {
                    escaped = true;
                    at += i + 2;
                }
                Some(i) => break at + i,
                None => break line.len(),
            }
        };
        let inner = &line[1..close.max(1)];
        let after = line.get(close + 1..).unwrap_or_default();
        self.rest = memchr(self.delimiter, after.as_bytes()).map(|i| &after[i + 1..]);
        match escaped {
            true => Cow::Owned(inner.replace("\"\"", "\"")),
            false => Cow::Borrowed(inner),
        }
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = Cow<'a, str>;

    fn next(&mut self) -> Option<Cow<'a, str>> {
        let line = self.rest.take()?;
        if line.starts_with('"') {
            return Some(self.quoted(line));
        }
        match memchr(self.delimiter, line.as_bytes()) {
            Some(i) => {
                self.rest = Some(&line[i + 1..]);
                Some(Cow::Borrowed(&line[..i]))
            }
            None => Some(Cow::Borrowed(line)),
        }
    }
}

pub fn quotes(text: &str) -> usize {
    memchr_iter(b'"', text.as_bytes()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(line: &str) -> Vec<String> {
        Fields::new(line, b',').map(Cow::into_owned).collect()
    }

    #[test]
    fn splits_plain_quoted_and_empty_fields() {
        assert_eq!(fields("a,,b"), ["a", "", "b"]);
        assert_eq!(fields(""), [""]);
        assert_eq!(fields("x,"), ["x", ""]);
        assert_eq!(fields("\"Paris, FR\",2"), ["Paris, FR", "2"]);
        assert_eq!(fields("\"say \"\"hi\"\"\",ok"), ["say \"hi\"", "ok"]);
        assert_eq!(fields("\"unterminated"), ["unterminated"]);
    }

    #[test]
    fn borrows_unless_quotes_are_escaped() {
        let mut plain = Fields::new("\"a\",b", b',');
        assert!(matches!(plain.next(), Some(Cow::Borrowed("a"))));
        assert!(matches!(
            Fields::new("\"a\"\"\"", b',').next(),
            Some(Cow::Owned(_))
        ));
    }

    #[test]
    fn walks_lines_and_strips_carriage_returns() {
        let lines: Vec<_> = Lines::new("a\r\nb\n\nc").collect();
        assert_eq!(lines, ["a", "b", "", "c"]);
        assert_eq!(quotes("\"x\",\"y\""), 4);
    }

    #[test]
    fn records_keep_quoted_line_breaks_together() {
        let records: Vec<_> = Records::new("1,\"a\nb\"\r\n2,\"c\"\n3,\"\"\"\n\"\"\"\n").collect();
        assert_eq!(records, ["1,\"a\nb\"", "2,\"c\"", "3,\"\"\"\n\"\"\""]);
        assert_eq!(fields(records[0]), ["1", "a\nb"]);
        assert_eq!(fields(records[2]), ["3", "\"\n\""]);
    }
}
