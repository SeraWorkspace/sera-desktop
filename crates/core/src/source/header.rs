use std::{borrow::Cow, collections::HashSet};

use crate::store::Cell;

pub const SAMPLE: usize = 32;

type Record<'a> = Vec<Cow<'a, str>>;

fn integral(value: f64) -> bool {
    value.fract() == 0.0
}

fn numbers<'a>(body: &'a [Record], column: usize) -> impl Iterator<Item = Option<f64>> + 'a {
    body.iter()
        .filter_map(move |record| record.get(column))
        .filter(|field| !field.trim().is_empty())
        .map(|field| match Cell::parse(field) {
            Cell::Number(n) => Some(n),
            _ => None,
        })
}

fn numeric(body: &[Record], column: usize) -> Option<bool> {
    let mut values = numbers(body, column).peekable();
    values.peek()?;
    Some(values.all(|v| v.is_some()))
}

fn same_form(value: f64, body: &[Record], column: usize) -> bool {
    numbers(body, column)
        .flatten()
        .all(|v| integral(v) == integral(value))
}

pub fn present(sample: &[Record]) -> bool {
    let Some((first, body)) = sample.split_first() else {
        return false;
    };
    if body.is_empty() {
        return true;
    }
    let cells: Vec<_> = first.iter().map(|f| Cell::parse(f)).collect();
    let labels_numbers = cells
        .iter()
        .enumerate()
        .any(|(i, cell)| matches!(cell, Cell::Text(_)) && numeric(body, i) == Some(true));
    let data_like = cells.iter().enumerate().all(|(i, cell)| match cell {
        Cell::Number(n) => numeric(body, i) == Some(true) && same_form(*n, body, i),
        _ => true,
    });
    let has_number = cells.iter().any(|cell| matches!(cell, Cell::Number(_)));
    labels_numbers || !has_number || !data_like
}

pub fn generated(width: usize) -> Vec<String> {
    (1..=width).map(|i| format!("column_{i}")).collect()
}

pub fn names(header: &[Cow<'_, str>]) -> Vec<String> {
    let mut seen = HashSet::new();
    header
        .iter()
        .enumerate()
        .map(|(i, raw)| {
            let base = match raw.trim() {
                "" => format!("column_{}", i + 1),
                name => name.to_owned(),
            };
            let name = (1..)
                .map(|n| match n {
                    1 => base.clone(),
                    n => format!("{base}_{n}"),
                })
                .find(|candidate| !seen.contains(candidate))
                .expect("an unused suffix always exists");
            seen.insert(name.clone());
            name
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(text: &str) -> Vec<Record<'_>> {
        text.lines()
            .map(|line| line.split(',').map(Cow::Borrowed).collect())
            .collect()
    }

    #[test]
    fn recognises_a_header_row() {
        assert!(present(&sample("region,sales\nnorth,3\nsouth,5")));
        assert!(present(&sample("city,country\nParis,France\nLyon,France")));
        assert!(present(&sample(
            "country,2020,2021\nFrance,1.5,2.5\nItaly,3.5,4.5"
        )));
        assert!(present(&sample("only,one row")));
    }

    #[test]
    fn spots_a_file_that_starts_with_data() {
        assert!(!present(&sample("north,3\nsouth,5\neast,8")));
        assert!(!present(&sample("1.5,2.5\n3.5,4.5")));
        assert!(!present(&sample("1,2,3\n4,5,6")));
    }

    #[test]
    fn fills_blank_names_and_suffixes_duplicates() {
        let header = sample(",value,value,value").remove(0);
        assert_eq!(names(&header), ["column_1", "value", "value_2", "value_3"]);
        assert_eq!(generated(2), ["column_1", "column_2"]);
    }
}
