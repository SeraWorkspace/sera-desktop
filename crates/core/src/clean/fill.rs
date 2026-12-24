use super::{Change, Cleaner, Fit, Step, Way};
use crate::{
    code::literal,
    formula::Language,
    store::{Cell, ColumnBuilder, Table},
};

#[derive(Clone, Copy)]
enum Direction {
    Down,
    Up,
}

impl Direction {
    fn rows(self, count: usize) -> Box<dyn Iterator<Item = usize>> {
        match self {
            Direction::Down => Box::new(0..count),
            Direction::Up => Box::new((0..count).rev()),
        }
    }

    fn pandas(self) -> &'static str {
        match self {
            Direction::Down => "ffill",
            Direction::Up => "bfill",
        }
    }

    fn polars(self) -> &'static str {
        match self {
            Direction::Down => "forward",
            Direction::Up => "backward",
        }
    }
}

fn filled(table: &Table, step: &Step, direction: Direction) -> Result<Change, String> {
    let column = step.source(table)?;
    let count = column.len();
    let mut cells: Vec<Cell> = (0..count).map(|row| column.cell(row)).collect();
    let mut last = Cell::Empty;

    for row in direction.rows(count) {
        match &cells[row] {
            Cell::Empty => cells[row] = last.clone(),
            cell => last = cell.clone(),
        }
    }

    let mut builder = ColumnBuilder::default();
    cells.into_iter().for_each(|cell| builder.push(cell));

    Ok(Change::Columns(vec![(
        step.column.to_owned(),
        builder.finish(),
    )]))
}

fn line(step: &Step, language: Language, direction: Direction) -> Vec<String> {
    let name = literal(step.column);

    let text = match language {
        Language::Pandas => format!("df[{name}] = df[{name}].{}()", direction.pandas()),
        _ => format!(
            "df = df.with_columns(pl.col({name}).fill_null(strategy=\"{}\"))",
            direction.polars()
        ),
    };

    vec![text]
}

fn down(table: &Table, step: &Step) -> Result<Change, String> {
    filled(table, step, Direction::Down)
}

fn up(table: &Table, step: &Step) -> Result<Change, String> {
    filled(table, step, Direction::Up)
}

fn write_down(step: &Step, language: Language) -> Vec<String> {
    line(step, language, Direction::Down)
}

fn write_up(step: &Step, language: Language) -> Vec<String> {
    line(step, language, Direction::Up)
}

inventory::submit! {
    Cleaner("fill_down", "Fill down", Fit::Any, Way::Custom(down, write_down))
}

inventory::submit! {
    Cleaner("fill_up", "Fill up", Fit::Any, Way::Custom(up, write_up))
}
