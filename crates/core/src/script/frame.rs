use std::sync::Arc;

use rhai::{Array, Dynamic, EvalAltResult, Map};

use crate::store::{Cell, Column, ColumnBuilder, Table};

pub type Fallible<T> = Result<T, Box<EvalAltResult>>;

#[derive(Clone, Debug)]
pub struct Frame(pub Arc<Table>);

pub fn value(cell: Cell<'_>) -> Dynamic {
    match cell {
        Cell::Number(n) => Dynamic::from_float(n),
        Cell::Empty => Dynamic::UNIT,
        cell => cell.to_string().into(),
    }
}

pub fn push(builder: &mut ColumnBuilder, value: &Dynamic) {
    if value.is_unit() {
        return builder.push(Cell::Empty);
    }
    let number = value
        .as_float()
        .ok()
        .or_else(|| value.as_int().ok().map(|n| n as f64));
    match number {
        Some(n) if n.is_finite() => builder.push(Cell::Number(n)),
        Some(_) => builder.push(Cell::Empty),
        None => builder.push(Cell::parse(&value.to_string())),
    }
}

pub fn column<'a>(values: impl IntoIterator<Item = &'a Dynamic>) -> Column {
    let mut builder = ColumnBuilder::default();
    values
        .into_iter()
        .for_each(|value| push(&mut builder, value));
    builder.finish()
}

impl Frame {
    pub fn new(table: Table) -> Self {
        Self(Arc::new(table))
    }

    pub fn table(&self) -> &Table {
        &self.0
    }

    pub fn rows(&self) -> usize {
        self.0.shape().0
    }

    pub fn index(&self, name: &str) -> Fallible<usize> {
        self.0
            .names()
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| format!("no column named {name}").into())
    }

    pub fn source(&self, name: &str) -> Fallible<&Column> {
        self.index(name)
            .map(|index| self.0.columns().nth(index).expect("index is in range").1)
    }

    pub fn record(&self, row: usize) -> Map {
        self.0
            .names()
            .iter()
            .zip(self.0.row(row))
            .map(|(name, cell)| (name.as_str().into(), value(cell)))
            .collect()
    }

    pub fn values(&self, name: &str) -> Fallible<Array> {
        let column = self.source(name)?;
        Ok((0..column.len())
            .map(|row| value(column.cell(row)))
            .collect())
    }

    pub fn parts(&mut self) -> (Vec<String>, Vec<Column>) {
        std::mem::take(Arc::make_mut(&mut self.0)).into_parts()
    }

    pub fn replace(&mut self, names: Vec<String>, columns: Vec<Column>) {
        self.0 = Arc::new(Table::from_parts(names, columns));
    }

    pub fn put(&mut self, name: &str, column: Column) {
        let (mut names, mut columns) = self.parts();
        match names.iter().position(|n| n == name) {
            Some(index) => columns[index] = column,
            None => {
                names.push(name.to_owned());
                columns.push(column);
            }
        }
        self.replace(names, columns);
    }

    pub fn rows_where(&mut self, keep: &[bool]) {
        let rows: Vec<u32> = keep
            .iter()
            .enumerate()
            .filter(|(_, kept)| **kept)
            .map(|(row, _)| row as u32)
            .collect();
        self.gather(&rows);
    }

    pub fn gather(&mut self, rows: &[u32]) {
        let width = self.0.shape().1;
        self.0 = Arc::new(self.0.select(Some(rows), &(0..width).collect::<Vec<_>>()));
    }

    pub fn summary(&self) -> String {
        let (rows, columns) = self.0.shape();
        format!("table of {rows} rows and {columns} columns")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Kind, TableBuilder};

    #[test]
    fn cells_round_trip_through_script_values() {
        let values: Vec<Dynamic> = vec![
            Dynamic::from_float(1.5),
            Dynamic::from_int(2),
            "3".into(),
            Dynamic::UNIT,
            Dynamic::from_float(f64::NAN),
        ];
        let numbers = column(&values);
        assert_eq!(numbers.kind(), Kind::Numeric);
        assert_eq!(numbers.validity().nulls(), 2);
        let text = column(&[Dynamic::from("north"), Dynamic::from_float(4.0)]);
        assert_eq!(text.cell(1), Cell::Text("4"));
        assert!(value(Cell::Empty).is_unit());
    }

    #[test]
    fn puts_and_gathers_columns() {
        let mut builder = TableBuilder::new(["a"]);
        ["1", "2", "3"].iter().for_each(|v| builder.push_row([*v]));
        let mut frame = Frame::new(builder.finish());
        frame.put("b", column(&[Dynamic::from("x"), "y".into(), "z".into()]));
        frame.rows_where(&[true, false, true]);
        assert_eq!(frame.table().names(), ["a", "b"]);
        assert_eq!(frame.rows(), 2);
        assert_eq!(frame.record(1)["b"].to_string(), "z");
        assert!(frame.index("c").is_err());
    }
}
