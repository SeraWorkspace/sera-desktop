use std::cmp::Ordering;

use crate::store::{Column, Table};

pub struct Key {
    values: Vec<f64>,
    descending: bool,
}

fn ranks(column: &Column) -> Vec<f64> {
    let Column::Text(codes, dictionary, validity) = column else {
        let values = column.ordinals().unwrap_or_default();
        let validity = column.validity();
        return values
            .iter()
            .enumerate()
            .map(|(row, v)| if validity.get(row) { *v } else { f64::NAN })
            .collect();
    };
    let folded: Vec<String> = dictionary.values().map(str::to_lowercase).collect();
    let mut order: Vec<usize> = (0..folded.len()).collect();
    order.sort_by(|a, b| folded[*a].cmp(&folded[*b]).then_with(|| a.cmp(b)));
    let mut rank = vec![0.0; folded.len()];
    order
        .iter()
        .enumerate()
        .for_each(|(position, code)| rank[*code] = position as f64);
    codes
        .iter()
        .enumerate()
        .map(|(row, code)| match validity.get(row) {
            true => rank[*code as usize],
            false => f64::NAN,
        })
        .collect()
}

impl Key {
    pub fn of(column: &Column, descending: bool) -> Self {
        Self {
            values: ranks(column),
            descending,
        }
    }

    fn compare(&self, a: u32, b: u32) -> Ordering {
        let (a, b) = (self.values[a as usize], self.values[b as usize]);
        match (a.is_nan(), b.is_nan()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ if self.descending => b.total_cmp(&a),
            _ => a.total_cmp(&b),
        }
    }
}

pub fn sort(table: &Table, rows: &mut [u32], order: &[(usize, bool)]) {
    let columns: Vec<&Column> = table.columns().map(|(_, column)| column).collect();
    let keys: Vec<Key> = order
        .iter()
        .rev()
        .map(|(column, descending)| Key::of(columns[*column], *descending))
        .collect();
    rows.sort_unstable_by(|a, b| {
        keys.iter()
            .map(|key| key.compare(*a, *b))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| a.cmp(b))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn sorts_by_the_last_key_first_with_nulls_at_the_end() {
        let mut builder = TableBuilder::new(["name", "score"]);
        [
            ["bob", "3"],
            ["Alice", ""],
            ["carl", "3"],
            ["alice", "9"],
            ["", "1"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let mut rows: Vec<u32> = (0..5).collect();
        sort(&table, &mut rows, &[(0, false)]);
        assert_eq!(rows, [1, 3, 0, 2, 4]);
        sort(&table, &mut rows, &[(0, false), (1, true)]);
        assert_eq!(rows, [3, 0, 2, 4, 1]);
    }
}
