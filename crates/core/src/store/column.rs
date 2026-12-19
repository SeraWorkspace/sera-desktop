use super::{Cell, Dictionary, Kind, Validity};

#[derive(Clone, Debug)]
pub enum Column {
    Numeric(Vec<f64>, Validity),
    Text(Vec<u32>, Dictionary, Validity),
}

impl Column {
    pub fn kind(&self) -> Kind {
        match self {
            _ if self.validity().nulls() == self.len() => Kind::Empty,
            Column::Numeric(..) => Kind::Numeric,
            Column::Text(..) => Kind::Categorical,
        }
    }

    pub fn len(&self) -> usize {
        self.validity().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn validity(&self) -> &Validity {
        match self {
            Column::Numeric(_, validity) | Column::Text(_, _, validity) => validity,
        }
    }

    pub fn cell(&self, row: usize) -> Cell<'_> {
        match self {
            _ if !self.validity().get(row) => Cell::Empty,
            Column::Numeric(values, _) => Cell::Number(values[row]),
            Column::Text(codes, dictionary, _) => dictionary
                .get(codes[row])
                .map(Cell::Text)
                .unwrap_or(Cell::Empty),
        }
    }

    pub fn numbers(&self) -> Option<&[f64]> {
        match self {
            Column::Numeric(values, _) => Some(values),
            Column::Text(..) => None,
        }
    }

    pub fn dictionary(&self) -> Option<&Dictionary> {
        match self {
            Column::Text(_, dictionary, _) => Some(dictionary),
            Column::Numeric(..) => None,
        }
    }

    pub fn cast(&self, kind: Kind) -> Column {
        match (self, kind) {
            (Column::Numeric(values, validity), Kind::Categorical) => {
                let mut dictionary = Dictionary::default();
                let codes = values
                    .iter()
                    .enumerate()
                    .map(|(row, n)| match validity.get(row) {
                        true => dictionary.intern(&Cell::Number(*n).to_string()),
                        false => 0,
                    })
                    .collect();
                Column::Text(codes, dictionary, validity.clone())
            }
            (Column::Text(codes, dictionary, validity), Kind::Numeric) => {
                let parsed: Vec<Option<f64>> = dictionary
                    .values()
                    .map(|value| match Cell::parse(value) {
                        Cell::Number(n) => Some(n),
                        _ => None,
                    })
                    .collect();
                let mut kept = Validity::with_capacity(codes.len());
                let values = codes
                    .iter()
                    .enumerate()
                    .map(|(row, code)| {
                        let value = parsed[*code as usize].filter(|_| validity.get(row));
                        kept.push(value.is_some());
                        value.unwrap_or(0.0)
                    })
                    .collect();
                Column::Numeric(values, kept)
            }
            (column, _) => column.clone(),
        }
    }

    pub fn gather(&self, rows: &[u32]) -> Column {
        let validity = self.validity();
        let mut kept = Validity::with_capacity(rows.len());
        rows.iter()
            .for_each(|row| kept.push(validity.get(*row as usize)));
        match self {
            Column::Numeric(values, _) => {
                Column::Numeric(rows.iter().map(|row| values[*row as usize]).collect(), kept)
            }
            Column::Text(codes, dictionary, _) => {
                let mut compact = Dictionary::default();
                let mut remap = vec![u32::MAX; dictionary.len()];
                let codes = rows
                    .iter()
                    .map(|&row| match validity.get(row as usize) {
                        false => 0,
                        true => {
                            let code = codes[row as usize];
                            let slot = &mut remap[code as usize];
                            if *slot == u32::MAX {
                                *slot = compact.intern(dictionary.get(code).unwrap_or_default());
                            }
                            *slot
                        }
                    })
                    .collect();
                Column::Text(codes, compact, kept)
            }
        }
    }

    pub fn bytes(&self) -> usize {
        match self {
            Column::Numeric(values, validity) => values.len() * 8 + validity.bytes(),
            Column::Text(codes, dictionary, validity) => {
                codes.len() * 4 + dictionary.bytes() + validity.bytes()
            }
        }
    }
}

#[derive(Debug)]
pub enum ColumnBuilder {
    Numeric(Vec<f64>, Validity),
    Text(Vec<u32>, Dictionary, Validity),
}

impl Default for ColumnBuilder {
    fn default() -> Self {
        ColumnBuilder::Numeric(Vec::new(), Validity::default())
    }
}

impl ColumnBuilder {
    pub fn push(&mut self, cell: Cell<'_>) {
        if let (ColumnBuilder::Numeric(..), Cell::Text(_)) = (&*self, &cell) {
            self.promote();
        }
        match (self, cell) {
            (ColumnBuilder::Numeric(values, validity), Cell::Number(n)) => {
                values.push(n);
                validity.push(true);
            }
            (ColumnBuilder::Numeric(values, validity), _) => {
                values.push(0.0);
                validity.push(false);
            }
            (ColumnBuilder::Text(codes, dictionary, validity), Cell::Text(text)) => {
                codes.push(dictionary.intern(text));
                validity.push(true);
            }
            (ColumnBuilder::Text(codes, dictionary, validity), Cell::Number(n)) => {
                codes.push(dictionary.intern(&n.to_string()));
                validity.push(true);
            }
            (ColumnBuilder::Text(codes, _, validity), Cell::Empty) => {
                codes.push(0);
                validity.push(false);
            }
        }
    }

    pub fn append(&mut self, mut other: ColumnBuilder) {
        match (&*self, &other) {
            (ColumnBuilder::Numeric(..), ColumnBuilder::Text(..)) => self.promote(),
            (ColumnBuilder::Text(..), ColumnBuilder::Numeric(..)) => other.promote(),
            _ => {}
        }
        match (self, other) {
            (ColumnBuilder::Numeric(values, validity), ColumnBuilder::Numeric(more, theirs)) => {
                values.extend_from_slice(&more);
                validity.extend(&theirs);
            }
            (
                ColumnBuilder::Text(codes, dictionary, validity),
                ColumnBuilder::Text(more, entries, theirs),
            ) => {
                let remap: Vec<u32> = entries.values().map(|v| dictionary.intern(v)).collect();
                codes.extend(
                    more.iter()
                        .map(|c| remap.get(*c as usize).copied().unwrap_or(0)),
                );
                validity.extend(&theirs);
            }
            _ => unreachable!("both sides share a kind after promotion"),
        }
    }

    fn promote(&mut self) {
        let ColumnBuilder::Numeric(values, validity) = std::mem::take(self) else {
            return;
        };
        let mut dictionary = Dictionary::default();
        let codes = values
            .iter()
            .zip(validity.iter())
            .map(|(n, valid)| {
                if valid {
                    dictionary.intern(&n.to_string())
                } else {
                    0
                }
            })
            .collect();
        *self = ColumnBuilder::Text(codes, dictionary, validity);
    }

    pub fn finish(self) -> Column {
        match self {
            ColumnBuilder::Numeric(values, validity) => Column::Numeric(values, validity),
            ColumnBuilder::Text(codes, dictionary, validity) => {
                Column::Text(codes, dictionary, validity)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(raw: &[&str]) -> Column {
        let mut builder = ColumnBuilder::default();
        raw.iter().for_each(|r| builder.push(Cell::parse(r)));
        builder.finish()
    }

    #[test]
    fn keeps_numbers_numeric_with_nulls() {
        let column = build(&["1", "", "3.5"]);
        assert_eq!(column.kind(), Kind::Numeric);
        assert_eq!(column.numbers(), Some(&[1.0, 0.0, 3.5][..]));
        assert_eq!(column.cell(1), Cell::Empty);
        assert_eq!(column.validity().nulls(), 1);
    }

    #[test]
    fn promotes_to_text_when_a_label_appears() {
        let column = build(&["1", "", "north", "1"]);
        assert_eq!(column.kind(), Kind::Categorical);
        assert_eq!(column.cell(0), Cell::Text("1"));
        assert_eq!(column.cell(1), Cell::Empty);
        assert_eq!(column.cell(2), Cell::Text("north"));
        assert_eq!(column.dictionary().map(Dictionary::len), Some(2));
    }

    fn builder(raw: &[&str]) -> ColumnBuilder {
        let mut builder = ColumnBuilder::default();
        raw.iter().for_each(|r| builder.push(Cell::parse(r)));
        builder
    }

    #[test]
    fn appending_matches_a_single_pass() {
        let cases: [(&[&str], &[&str]); 4] = [
            (&["1", ""], &["2.5"]),
            (&["a", "b"], &["b", "", "c"]),
            (&["1", "2"], &["x"]),
            (&["y", ""], &["3"]),
        ];
        for (left, right) in cases {
            let mut joined = builder(left);
            joined.append(builder(right));
            let joined = joined.finish();
            let whole = build(&[left, right].concat());
            assert_eq!(joined.kind(), whole.kind());
            assert_eq!(
                (0..whole.len()).map(|r| joined.cell(r)).collect::<Vec<_>>(),
                (0..whole.len()).map(|r| whole.cell(r)).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn gathering_rows_compacts_the_dictionary() {
        let text = build(&["a", "b", "", "c", "b"]).gather(&[4, 2, 1]);
        assert_eq!(
            (0..3).map(|r| text.cell(r)).collect::<Vec<_>>(),
            vec![Cell::Text("b"), Cell::Empty, Cell::Text("b")]
        );
        assert_eq!(text.dictionary().map(Dictionary::len), Some(1));
        let numbers = build(&["1", "", "3"]).gather(&[2, 1]);
        assert_eq!(numbers.cell(0), Cell::Number(3.0));
        assert_eq!(numbers.validity().nulls(), 1);
    }

    #[test]
    fn casts_between_numbers_and_text() {
        let text = build(&["3", "", "2.5"]).cast(Kind::Categorical);
        assert_eq!(text.kind(), Kind::Categorical);
        assert_eq!(text.cell(0), Cell::Text("3"));
        assert_eq!(text.cell(1), Cell::Empty);
        let numbers = build(&["7", "n/a", "", "1e2"]).cast(Kind::Numeric);
        assert_eq!(numbers.kind(), Kind::Numeric);
        assert_eq!(
            (0..4).map(|r| numbers.cell(r)).collect::<Vec<_>>(),
            vec![
                Cell::Number(7.0),
                Cell::Empty,
                Cell::Empty,
                Cell::Number(100.0)
            ]
        );
    }

    #[test]
    fn an_all_blank_column_is_empty() {
        assert_eq!(build(&["", " "]).kind(), Kind::Empty);
    }
}
