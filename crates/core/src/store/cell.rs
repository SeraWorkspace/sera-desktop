use std::fmt;

use super::{date, Precision};

#[derive(Clone, Debug, PartialEq)]
pub enum Cell<'a> {
    Number(f64),
    Text(&'a str),
    Date(f64, Precision),
    Empty,
}

impl<'a> Cell<'a> {
    pub fn parse(raw: &'a str) -> Self {
        match raw.trim() {
            "" => Cell::Empty,
            text => fast_float(text)
                .map(Cell::Number)
                .unwrap_or(Cell::Text(text)),
        }
    }
}

fn fast_float(text: &str) -> Option<f64> {
    let first = *text.as_bytes().first()?;
    matches!(first, b'0'..=b'9' | b'-' | b'+' | b'.')
        .then(|| {
            crate::kernel::parse::number(text)
                .or_else(|| text.parse::<f64>().ok())
                .filter(|n| n.is_finite())
        })
        .flatten()
}

impl fmt::Display for Cell<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Number(n) => write!(f, "{n}"),
            Cell::Text(t) => f.write_str(t),
            Cell::Date(ms, precision) => f.write_str(&date::format(*ms, *precision)),
            Cell::Empty => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers_text_and_blanks() {
        assert_eq!(Cell::parse(" 4.5 "), Cell::Number(4.5));
        assert_eq!(Cell::parse("-1e3"), Cell::Number(-1000.0));
        assert_eq!(Cell::parse("north"), Cell::Text("north"));
        assert_eq!(Cell::parse("NaN"), Cell::Text("NaN"));
        assert_eq!(Cell::parse("  "), Cell::Empty);
    }
}
