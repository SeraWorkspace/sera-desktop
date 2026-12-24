use std::collections::HashSet;

use super::{Clause, Context, Finding, Rule};
use crate::store::{Column, Table};

fn key(column: &Column, row: usize) -> Option<u64> {
    column.validity().get(row).then(|| match column {
        Column::Numeric(values, _) | Column::Date(values, _, _) => (values[row] + 0.0).to_bits(),
        Column::Text(codes, _, _) => codes[row] as u64,
    })
}

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let column = clause.column(table)?;
    let mut seen = HashSet::with_capacity(column.len());
    let repeated = (0..column.len()).filter(|&r| key(column, r).is_some_and(|k| !seen.insert(k)));

    Ok(Finding::rows(repeated, |n| match n {
        0 => "every value is unique".into(),
        n => format!("{n} values repeat an earlier one"),
    }))
}

inventory::submit! { Rule("unique", "Unique", "column", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn flags_every_repeat_after_the_first() {
        let data = table(
            &["id", "n"],
            &[&["a", "1"], &["b", "1"], &["a", ""], &["c", ""]],
        );

        let ids = run(&data, Clause::new("unique", Some("id"), json!({})));
        assert_eq!((ids.failing, ids.rows.clone()), (1, vec![2]));

        assert_eq!(
            run(&data, Clause::new("unique", Some("n"), json!({}))).rows,
            [1]
        );
    }
}
