use crate::store::{Column, Dictionary, Precision, Table, Validity};

#[derive(Default)]
pub struct Sheet {
    names: Vec<String>,
    columns: Vec<Column>,
}

fn validity(present: impl Iterator<Item = bool>) -> Validity {
    let mut validity = Validity::default();

    present.for_each(|valid| validity.push(valid));
    validity
}

impl Sheet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn numbers(mut self, name: &str, values: Vec<f64>) -> Self {
        let valid = validity(values.iter().map(|value| value.is_finite()));

        self.names.push(name.into());
        self.columns.push(Column::Numeric(values, valid));
        self
    }

    pub fn texts<S: AsRef<str>>(mut self, name: &str, values: &[S]) -> Self {
        let mut dictionary = Dictionary::default();

        let codes = values
            .iter()
            .map(|value| dictionary.intern(value.as_ref()))
            .collect();

        let valid = validity(values.iter().map(|_| true));

        self.names.push(name.into());
        self.columns.push(Column::Text(codes, dictionary, valid));
        self
    }

    pub fn dates(mut self, name: &str, moments: Vec<f64>) -> Self {
        let valid = validity(moments.iter().map(|value| value.is_finite()));

        self.names.push(name.into());
        self.columns
            .push(Column::Date(moments, valid, Precision::Day));
        self
    }

    pub fn finish(self) -> Table {
        Table::from_parts(self.names, self.columns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, Kind};

    #[test]
    fn builds_typed_columns_with_gaps() {
        let table = Sheet::new()
            .texts("name", &["a", "b"])
            .numbers("value", vec![1.5, f64::NAN])
            .dates("day", vec![0.0, 86_400_000.0])
            .finish();

        assert_eq!(table.shape(), (2, 3));
        assert_eq!(table.kind("name"), Some(Kind::Categorical));
        assert_eq!(table.column("value").unwrap().cell(1), Cell::Empty);
        assert_eq!(
            table.column("day").unwrap().cell(1).to_string(),
            "1970-01-02"
        );
    }
}
