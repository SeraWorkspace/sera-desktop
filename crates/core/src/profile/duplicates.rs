use crate::{
    pool,
    store::{Column, Table},
};

pub const SAMPLE: usize = 1_000;
const MINIMUM: usize = 1 << 14;
const MIX: u64 = 0x9e37_79b9_7f4a_7c15;
const NULL: u64 = 0x5bd1_e995_c6a4_a793;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Duplicates {
    pub rows: usize,
    pub groups: usize,
    pub sample: Vec<u32>,
}

fn value(column: &Column, row: usize) -> u64 {
    match (column.validity().get(row), column) {
        (false, _) => NULL,
        (true, Column::Numeric(values, _) | Column::Date(values, _, _)) => {
            (values[row] + 0.0).to_bits()
        }
        (true, Column::Text(codes, _, _)) => codes[row] as u64,
    }
}

fn mix(hash: u64, value: u64) -> u64 {
    (hash.rotate_left(23) ^ value).wrapping_mul(MIX)
}

fn hashes(columns: &[&Column], rows: usize) -> Vec<(u64, u32)> {
    let mut keyed = vec![(0u64, 0u32); rows];
    pool::chunks(&mut keyed, MINIMUM, |start, part| {
        part.iter_mut().enumerate().for_each(|(i, slot)| {
            let row = start + i;
            *slot = (
                columns.iter().fold(MIX, |hash, c| mix(hash, value(c, row))),
                row as u32,
            );
        })
    });
    pool::sort(&mut keyed);
    keyed
}

fn same(columns: &[&Column], a: u32, b: u32) -> bool {
    columns
        .iter()
        .all(|c| value(c, a as usize) == value(c, b as usize))
}

fn settle(columns: &[&Column], run: &[(u64, u32)], found: &mut Duplicates) {
    let mut firsts: Vec<(u32, bool)> = Vec::new();
    run.iter().for_each(|&(_, row)| {
        match firsts
            .iter_mut()
            .find(|(first, _)| same(columns, *first, row))
        {
            Some((_, repeated)) => {
                found.rows += 1;
                found.groups += usize::from(!*repeated);
                *repeated = true;
                found.sample.push(row);
            }
            None => firsts.push((row, false)),
        }
    });
}

pub fn duplicates(table: &Table) -> Duplicates {
    let columns: Vec<&Column> = table.columns().map(|(_, c)| c).collect();
    let rows = table.shape().0;
    let keyed = hashes(&columns, rows);
    let mut found = Duplicates::default();
    keyed
        .chunk_by(|a, b| a.0 == b.0)
        .filter(|run| run.len() > 1)
        .for_each(|run| settle(&columns, run, &mut found));
    found.sample.sort_unstable();
    found.sample.truncate(SAMPLE);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(rows: &[[&str; 2]]) -> Table {
        let mut builder = TableBuilder::new(["city", "sales"]);
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    #[test]
    fn counts_repeated_rows_after_their_first_occurrence() {
        let found = duplicates(&table(&[
            ["paris", "3"],
            ["lyon", "3"],
            ["paris", "3"],
            ["paris", ""],
            ["paris", ""],
            ["paris", "3"],
            ["nice", "-0"],
            ["nice", "0"],
        ]));
        assert_eq!(found.rows, 4);
        assert_eq!(found.groups, 3);
        assert_eq!(found.sample, [2, 4, 5, 7]);
    }

    #[test]
    fn finds_nothing_in_distinct_or_empty_tables() {
        assert_eq!(
            duplicates(&table(&[["a", "1"], ["a", "2"], ["b", "1"]])),
            Duplicates::default()
        );
        assert_eq!(duplicates(&table(&[])), Duplicates::default());
    }

    #[test]
    fn scans_large_tables_in_parallel() {
        let mut builder = TableBuilder::new(["id", "group"]);
        (0..200_000)
            .for_each(|i| builder.push_row([(i % 50_000).to_string(), (i % 3).to_string()]));
        let found = duplicates(&builder.finish());
        assert_eq!(found.rows, 200_000 - 150_000);
        assert_eq!(found.sample.len(), SAMPLE);
        assert_eq!(found.sample[0], 150_000);
    }
}
