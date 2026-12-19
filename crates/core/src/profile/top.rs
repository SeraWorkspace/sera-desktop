use std::cmp::Reverse;

use crate::store::Column;

pub fn top(column: &Column, limit: usize) -> Vec<(&str, usize)> {
    let Column::Text(codes, dictionary, validity) = column else {
        return Vec::new();
    };
    let mut counts = vec![0usize; dictionary.len()];
    codes
        .iter()
        .zip(validity.iter())
        .filter(|(_, ok)| *ok)
        .for_each(|(code, _)| counts[*code as usize] += 1);
    let mut ranked: Vec<_> = dictionary.values().zip(counts).collect();
    ranked.sort_by_key(|(value, count)| (Reverse(*count), *value));
    ranked.truncate(limit);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, ColumnBuilder};

    #[test]
    fn ranks_categories_by_frequency_then_name() {
        let mut builder = ColumnBuilder::default();
        ["b", "a", "b", "c", "a", "b", ""]
            .iter()
            .for_each(|r| builder.push(Cell::parse(r)));
        let column = builder.finish();
        assert_eq!(top(&column, 2), vec![("b", 3), ("a", 2)]);
        assert_eq!(top(&column, 9).len(), 3);
    }
}
