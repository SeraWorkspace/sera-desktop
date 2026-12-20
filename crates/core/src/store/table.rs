use super::{Cell, Column, ColumnBuilder, Kind};

#[derive(Clone, Debug, Default)]
pub struct Table {
    names: Vec<String>,
    columns: Vec<Column>,
}

impl Table {
    pub fn from_parts(names: Vec<String>, columns: Vec<Column>) -> Table {
        Table { names, columns }
    }

    pub fn into_parts(self) -> (Vec<String>, Vec<Column>) {
        (self.names, self.columns)
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn columns(&self) -> impl Iterator<Item = (&str, &Column)> {
        self.names.iter().map(String::as_str).zip(&self.columns)
    }

    pub fn shape(&self) -> (usize, usize) {
        (
            self.columns.first().map_or(0, Column::len),
            self.columns.len(),
        )
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.names
            .iter()
            .position(|n| n == name)
            .map(|i| &self.columns[i])
    }

    pub fn kind(&self, name: &str) -> Option<Kind> {
        self.column(name).map(Column::kind)
    }

    pub fn row(&self, index: usize) -> impl Iterator<Item = Cell<'_>> {
        self.columns.iter().map(move |c| c.cell(index))
    }

    pub fn select(&self, rows: Option<&[u32]>, picked: &[usize]) -> Table {
        let columns = std::thread::scope(|scope| {
            let handles: Vec<_> = picked
                .iter()
                .map(|&index| {
                    let column = &self.columns[index];
                    scope.spawn(move || match rows {
                        Some(rows) => column.gather(rows),
                        None => column.clone(),
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("a gather thread panicked"))
                .collect::<Vec<_>>()
        });
        Table {
            names: picked
                .iter()
                .map(|&index| self.names[index].clone())
                .collect(),
            columns,
        }
    }

    pub fn cast(mut self, casts: &[(usize, Kind)]) -> Table {
        casts
            .iter()
            .for_each(|(index, kind)| self.columns[*index] = self.columns[*index].cast(*kind));
        self
    }

    pub fn bytes(&self) -> usize {
        self.columns.iter().map(Column::bytes).sum::<usize>()
            + self.names.iter().map(String::len).sum::<usize>()
    }
}

#[derive(Debug, Default)]
pub struct TableBuilder {
    names: Vec<String>,
    builders: Vec<ColumnBuilder>,
}

impl TableBuilder {
    pub fn new<I: IntoIterator<Item = S>, S: Into<String>>(names: I) -> Self {
        let names: Vec<String> = names.into_iter().map(Into::into).collect();
        let builders = names.iter().map(|_| ColumnBuilder::default()).collect();
        Self { names, builders }
    }

    pub fn push_row<I: IntoIterator<Item = S>, S: AsRef<str>>(&mut self, fields: I) {
        let mut fields = fields.into_iter();
        for builder in &mut self.builders {
            match fields.next() {
                Some(field) => builder.push(Cell::parse(field.as_ref())),
                None => builder.push(Cell::Empty),
            }
        }
    }

    pub fn from_columns(names: Vec<String>, builders: Vec<ColumnBuilder>) -> Self {
        Self { names, builders }
    }

    pub fn with_width(width: usize) -> Self {
        Self {
            names: Vec::new(),
            builders: (0..width).map(|_| ColumnBuilder::default()).collect(),
        }
    }

    pub fn named(mut self, names: Vec<String>) -> Self {
        self.names = names;
        self
    }

    pub fn append(&mut self, other: TableBuilder) {
        self.builders
            .iter_mut()
            .zip(other.builders)
            .for_each(|(mine, theirs)| mine.append(theirs));
    }

    pub fn finish(self) -> Table {
        Table {
            names: self.names,
            columns: self
                .builders
                .into_iter()
                .map(ColumnBuilder::finish)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Table {
        let mut builder = TableBuilder::new(["region", "sales"]);
        builder.push_row(["north", "12"]);
        builder.push_row(["south", ""]);
        builder.push_row(["east"]);
        builder.finish()
    }

    #[test]
    fn pads_short_rows_and_infers_kinds() {
        let table = sample();
        assert_eq!(table.shape(), (3, 2));
        assert_eq!(table.kind("region"), Some(Kind::Categorical));
        assert_eq!(table.kind("sales"), Some(Kind::Numeric));
        assert_eq!(table.kind("missing"), None);
        assert_eq!(
            table.row(2).collect::<Vec<_>>(),
            vec![Cell::Text("east"), Cell::Empty]
        );
    }

    #[test]
    fn selects_rows_and_reorders_columns() {
        let view = sample().select(Some(&[2, 0]), &[1, 0]);
        assert_eq!(view.names(), ["sales", "region"]);
        assert_eq!(
            view.row(1).collect::<Vec<_>>(),
            vec![Cell::Number(12.0), Cell::Text("north")]
        );
        assert_eq!(sample().select(None, &[0]).shape(), (3, 1));
    }

    #[test]
    fn reports_its_memory_footprint() {
        assert!(sample().bytes() > 0);
    }
}
