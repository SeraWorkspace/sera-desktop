use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Number(f64),
    Text(String),
    Empty,
}

impl From<&str> for Cell {
    fn from(raw: &str) -> Self {
        match raw.trim() {
            "" => Cell::Empty,
            text => text
                .parse::<f64>()
                .map(Cell::Number)
                .unwrap_or_else(|_| Cell::Text(text.to_owned())),
        }
    }
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Number(n) => write!(f, "{n}"),
            Cell::Text(t) => f.write_str(t),
            Cell::Empty => Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Numeric,
    Categorical,
    Empty,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

impl Table {
    pub fn new(columns: Vec<String>, rows: Vec<Vec<Cell>>) -> Self {
        let width = columns.len();
        let rows = rows
            .into_iter()
            .map(|mut row| {
                row.resize(width, Cell::Empty);
                row
            })
            .collect();
        Self { columns, rows }
    }

    pub fn shape(&self) -> (usize, usize) {
        (self.rows.len(), self.columns.len())
    }

    pub fn column(&self, name: &str) -> Option<impl Iterator<Item = &Cell>> {
        let index = self.columns.iter().position(|c| c == name)?;
        Some(self.rows.iter().map(move |row| &row[index]))
    }

    pub fn kind(&self, name: &str) -> Option<Kind> {
        self.column(name).map(|cells| {
            cells.fold(Kind::Empty, |kind, cell| match (kind, cell) {
                (Kind::Categorical, _) | (_, Cell::Text(_)) => Kind::Categorical,
                (_, Cell::Number(_)) => Kind::Numeric,
                (kind, Cell::Empty) => kind,
            })
        })
    }

    pub fn numbers(&self, name: &str) -> Option<Vec<f64>> {
        self.column(name).map(|cells| {
            cells
                .filter_map(|cell| match cell {
                    Cell::Number(n) => Some(*n),
                    _ => None,
                })
                .collect()
        })
    }

    pub fn labels(&self, name: &str) -> Option<Vec<String>> {
        self.column(name)
            .map(|cells| cells.map(ToString::to_string).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Table {
        Table::new(
            vec!["region".into(), "sales".into()],
            vec![
                vec!["north".into(), "12".into()],
                vec!["south".into(), "".into()],
                vec!["east".into()],
            ],
        )
    }

    #[test]
    fn parses_numbers_text_and_blanks() {
        assert_eq!(Cell::from(" 4.5 "), Cell::Number(4.5));
        assert_eq!(Cell::from("north"), Cell::Text("north".into()));
        assert_eq!(Cell::from("  "), Cell::Empty);
    }

    #[test]
    fn pads_short_rows_to_the_header_width() {
        let table = sample();
        assert_eq!(table.shape(), (3, 2));
        assert_eq!(table.rows[2][1], Cell::Empty);
    }

    #[test]
    fn infers_column_kinds() {
        let table = sample();
        assert_eq!(table.kind("region"), Some(Kind::Categorical));
        assert_eq!(table.kind("sales"), Some(Kind::Numeric));
        assert_eq!(table.kind("missing"), None);
    }

    #[test]
    fn extracts_numbers_and_labels() {
        let table = sample();
        assert_eq!(table.numbers("sales"), Some(vec![12.0]));
        assert_eq!(
            table.labels("region"),
            Some(vec!["north".into(), "south".into(), "east".into()])
        );
    }
}
