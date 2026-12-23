use super::{
    date::{self, Precision},
    Cell, Dictionary, Kind, Validity,
};

#[derive(Clone, Debug)]
pub enum Column {
    Numeric(Vec<f64>, Validity),
    Text(Vec<u32>, Dictionary, Validity),
    Date(Vec<f64>, Validity, Precision),
}

impl Column {
    pub fn kind(&self) -> Kind {
        match self {
            _ if self.validity().nulls() == self.len() => Kind::Empty,
            Column::Numeric(..) => Kind::Numeric,
            Column::Text(..) => Kind::Categorical,
            Column::Date(..) => Kind::Date,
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
            Column::Numeric(_, validity)
            | Column::Text(_, _, validity)
            | Column::Date(_, validity, _) => validity,
        }
    }

    pub fn cell(&self, row: usize) -> Cell<'_> {
        match self {
            _ if !self.validity().get(row) => Cell::Empty,
            Column::Numeric(values, _) => Cell::Number(values[row]),
            Column::Date(values, _, precision) => Cell::Date(values[row], *precision),
            Column::Text(codes, dictionary, _) => dictionary
                .get(codes[row])
                .map(Cell::Text)
                .unwrap_or(Cell::Empty),
        }
    }

    pub fn numbers(&self) -> Option<&[f64]> {
        match self {
            Column::Numeric(values, _) => Some(values),
            _ => None,
        }
    }

    pub fn ordinals(&self) -> Option<&[f64]> {
        match self {
            Column::Numeric(values, _) | Column::Date(values, _, _) => Some(values),
            Column::Text(..) => None,
        }
    }

    pub fn precision(&self) -> Option<Precision> {
        match self {
            Column::Date(_, _, precision) => Some(*precision),
            _ => None,
        }
    }

    pub fn dated(self) -> Column {
        let Column::Text(codes, dictionary, validity) = &self else {
            return self;
        };
        match date::detect(dictionary.values()) {
            Some(format) => dates(codes, dictionary, validity, format),
            None => self,
        }
    }

    pub fn dictionary(&self) -> Option<&Dictionary> {
        match self {
            Column::Text(_, dictionary, _) => Some(dictionary),
            _ => None,
        }
    }

    pub fn cast(&self, kind: Kind) -> Column {
        match (self, kind) {
            (Column::Numeric(..) | Column::Date(..), Kind::Categorical) => {
                let mut dictionary = Dictionary::default();
                let validity = self.validity();
                let codes = (0..self.len())
                    .map(|row| match validity.get(row) {
                        true => dictionary.intern(&self.cell(row).to_string()),
                        false => 0,
                    })
                    .collect();
                Column::Text(codes, dictionary, validity.clone())
            }
            (Column::Text(codes, dictionary, validity), Kind::Date) => {
                dates(codes, dictionary, validity, date::best(dictionary.values()))
            }
            (Column::Date(values, validity, _), Kind::Numeric) => {
                Column::Numeric(values.clone(), validity.clone())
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
            Column::Date(values, _, precision) => Column::Date(
                rows.iter().map(|row| values[*row as usize]).collect(),
                kept,
                *precision,
            ),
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

    pub fn pick(&self, rows: &[Option<u32>]) -> Column {
        let validity = self.validity();
        let mut kept = Validity::with_capacity(rows.len());
        rows.iter()
            .for_each(|row| kept.push(row.is_some_and(|r| validity.get(r as usize))));
        let at = |row: &Option<u32>| row.map_or(0, |r| r as usize);
        match self {
            Column::Numeric(values, _) if values.is_empty() => {
                Column::Numeric(vec![0.0; rows.len()], kept)
            }
            Column::Numeric(values, _) => {
                Column::Numeric(rows.iter().map(|row| values[at(row)]).collect(), kept)
            }
            Column::Date(values, _, precision) if values.is_empty() => {
                Column::Date(vec![0.0; rows.len()], kept, *precision)
            }
            Column::Date(values, _, precision) => Column::Date(
                rows.iter().map(|row| values[at(row)]).collect(),
                kept,
                *precision,
            ),
            Column::Text(codes, dictionary, _) => {
                let mut compact = Dictionary::default();
                let mut remap = vec![u32::MAX; dictionary.len()];
                let codes = rows
                    .iter()
                    .map(|row| match row.filter(|r| validity.get(*r as usize)) {
                        None => 0,
                        Some(row) => {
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
            Column::Numeric(values, validity) | Column::Date(values, validity, _) => {
                values.len() * 8 + validity.bytes()
            }
            Column::Text(codes, dictionary, validity) => {
                codes.len() * 4 + dictionary.bytes() + validity.bytes()
            }
        }
    }
}

fn dates(
    codes: &[u32],
    dictionary: &Dictionary,
    validity: &Validity,
    format: &date::DateFormat,
) -> Column {
    let parsed: Vec<Option<(f64, Precision)>> =
        dictionary.values().map(|v| format.parse(v)).collect();
    let precision = parsed
        .iter()
        .flatten()
        .map(|(_, p)| *p)
        .max()
        .unwrap_or(Precision::Day);
    let mut kept = Validity::with_capacity(codes.len());
    let values = codes
        .iter()
        .enumerate()
        .map(|(row, code)| {
            let value = parsed[*code as usize].filter(|_| validity.get(row));
            kept.push(value.is_some());
            value.map_or(0.0, |(ms, _)| ms)
        })
        .collect();
    Column::Date(values, kept, precision)
}

#[derive(Debug)]
pub enum ColumnBuilder {
    Numeric(Vec<f64>, Validity),
    Text(Vec<u32>, Dictionary, Validity),
    Date(Vec<f64>, Validity, Precision),
}

impl Default for ColumnBuilder {
    fn default() -> Self {
        ColumnBuilder::Numeric(Vec::new(), Validity::default())
    }
}

fn blank(validity: &Validity) -> bool {
    validity.nulls() == validity.len()
}

impl ColumnBuilder {
    fn read<'a>(&self, cell: Cell<'a>) -> Cell<'a> {
        match (self, cell) {
            (ColumnBuilder::Date(..), Cell::Text(text)) => {
                date::iso(text).map_or(Cell::Text(text), |(ms, p)| Cell::Date(ms, p))
            }
            (ColumnBuilder::Numeric(_, validity), Cell::Text(text)) if blank(validity) => {
                date::iso(text).map_or(Cell::Text(text), |(ms, p)| Cell::Date(ms, p))
            }
            (_, cell) => cell,
        }
    }

    pub fn push(&mut self, cell: Cell<'_>) {
        let cell = self.read(cell);
        match (&*self, &cell) {
            (ColumnBuilder::Numeric(_, validity), Cell::Date(..)) if blank(validity) => self.date(),
            (ColumnBuilder::Numeric(..), Cell::Text(_) | Cell::Date(..))
            | (ColumnBuilder::Date(..), Cell::Text(_) | Cell::Number(_)) => self.promote(),
            _ => {}
        }
        match (self, cell) {
            (ColumnBuilder::Numeric(values, validity), Cell::Number(n)) => {
                values.push(n);
                validity.push(true);
            }
            (ColumnBuilder::Date(values, validity, precision), Cell::Date(ms, p)) => {
                values.push(ms);
                validity.push(true);
                *precision = (*precision).max(p);
            }
            (
                ColumnBuilder::Numeric(values, validity) | ColumnBuilder::Date(values, validity, _),
                _,
            ) => {
                values.push(0.0);
                validity.push(false);
            }
            (ColumnBuilder::Text(codes, dictionary, validity), Cell::Text(text)) => {
                codes.push(dictionary.intern(text));
                validity.push(true);
            }
            (
                ColumnBuilder::Text(codes, dictionary, validity),
                cell @ (Cell::Number(_) | Cell::Date(..)),
            ) => {
                codes.push(dictionary.intern(&cell.to_string()));
                validity.push(true);
            }
            (ColumnBuilder::Text(codes, _, validity), Cell::Empty) => {
                codes.push(0);
                validity.push(false);
            }
        }
    }

    fn kind(&self) -> Kind {
        match self {
            ColumnBuilder::Numeric(_, validity) if blank(validity) => Kind::Empty,
            ColumnBuilder::Numeric(..) => Kind::Numeric,
            ColumnBuilder::Text(..) => Kind::Categorical,
            ColumnBuilder::Date(..) => Kind::Date,
        }
    }

    fn settle(&mut self, other: &mut ColumnBuilder) {
        match (self.kind(), other.kind()) {
            (Kind::Empty, Kind::Date) => self.date(),
            (Kind::Date, Kind::Empty) => other.date(),
            (Kind::Empty, _) | (_, Kind::Empty) => {}
            (mine, theirs) if mine == theirs => {}
            _ => {
                self.promote();
                other.promote();
            }
        }
    }

    pub fn append(&mut self, mut other: ColumnBuilder) {
        self.settle(&mut other);
        if let (ColumnBuilder::Text(..), ColumnBuilder::Numeric(..)) = (&*self, &other) {
            other.promote();
        }
        if let (ColumnBuilder::Numeric(..), ColumnBuilder::Text(..)) = (&*self, &other) {
            self.promote();
        }
        match (self, other) {
            (ColumnBuilder::Numeric(values, validity), ColumnBuilder::Numeric(more, theirs)) => {
                values.extend_from_slice(&more);
                validity.extend(&theirs);
            }
            (
                ColumnBuilder::Date(values, validity, precision),
                ColumnBuilder::Date(more, theirs, p),
            ) => {
                values.extend_from_slice(&more);
                validity.extend(&theirs);
                *precision = (*precision).max(p);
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
            _ => unreachable!("both sides share a kind after settling"),
        }
    }

    fn date(&mut self) {
        if let ColumnBuilder::Numeric(values, validity) = std::mem::take(self) {
            *self = ColumnBuilder::Date(values, validity, Precision::Month);
        }
    }

    fn promote(&mut self) {
        let (values, validity, precision) = match std::mem::take(self) {
            ColumnBuilder::Numeric(values, validity) => (values, validity, None),
            ColumnBuilder::Date(values, validity, precision) => (values, validity, Some(precision)),
            text => {
                *self = text;
                return;
            }
        };
        let mut dictionary = Dictionary::default();
        let codes = values
            .iter()
            .zip(validity.iter())
            .map(|(n, valid)| match (valid, precision) {
                (false, _) => 0,
                (true, Some(p)) => dictionary.intern(&Cell::Date(*n, p).to_string()),
                (true, None) => dictionary.intern(&n.to_string()),
            })
            .collect();
        *self = ColumnBuilder::Text(codes, dictionary, validity);
    }

    pub fn finish(self) -> Column {
        match self {
            ColumnBuilder::Numeric(values, validity) => Column::Numeric(values, validity),
            ColumnBuilder::Date(values, validity, precision) => {
                Column::Date(values, validity, precision)
            }
            ColumnBuilder::Text(codes, dictionary, validity) => {
                Column::Text(codes, dictionary, validity).dated()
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
        let cases: [(&[&str], &[&str]); 9] = [
            (&["1", ""], &["2.5"]),
            (&["a", "b"], &["b", "", "c"]),
            (&["1", "2"], &["x"]),
            (&["y", ""], &["3"]),
            (&["2025-01-02", ""], &["2025-01-03T10:00"]),
            (&["", ""], &["2025-01-02"]),
            (&["2025-01-02"], &["", ""]),
            (&["2025-01-02"], &["later"]),
            (&["4"], &["2025-01-02"]),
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
    fn text_that_is_all_dates_becomes_a_date_column() {
        let column = build(&["2025-01", "", "2025-03"]);
        assert_eq!(column.kind(), Kind::Date);
        assert_eq!(column.precision(), Some(Precision::Month));
        assert_eq!(column.cell(2).to_string(), "2025-03");
        assert_eq!(column.cell(1), Cell::Empty);
        let mixed = build(&["2025-01-02", "2025-01-03 10:30"]);
        assert_eq!(mixed.precision(), Some(Precision::Minute));
        assert_eq!(mixed.cell(0).to_string(), "2025-01-02 00:00");
        assert_eq!(build(&["2025-01-02", "later"]).kind(), Kind::Categorical);
        let text = mixed.cast(Kind::Categorical);
        assert_eq!(text.cell(1), Cell::Text("2025-01-03 10:30"));
        let forced = build(&["2025-01-02", "later"]).cast(Kind::Date);
        assert_eq!((forced.kind(), forced.cell(1)), (Kind::Date, Cell::Empty));
        assert_eq!(mixed.gather(&[1]).cell(0).to_string(), "2025-01-03 10:30");
    }

    #[test]
    fn an_all_blank_column_is_empty() {
        assert_eq!(build(&["", " "]).kind(), Kind::Empty);
    }
}
