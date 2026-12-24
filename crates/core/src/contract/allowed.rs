use std::collections::HashSet;

use serde_json::Value;

use super::{Clause, Context, Finding, Rule};
use crate::store::Table;

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let column = clause.column(table)?;

    let listed: HashSet<String> = clause
        .params
        .get("values")
        .and_then(Value::as_array)
        .ok_or("this rule needs a list of values")?
        .iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
        .collect();

    let validity = column.validity();

    let outside = (0..column.len())
        .filter(|&r| validity.get(r) && !listed.contains(&column.cell(r).to_string()));

    Ok(Finding::rows(outside, |n| match n {
        0 => "every value is allowed".into(),
        n => format!("{n} values not in the list"),
    }))
}

inventory::submit! { Rule("allowed", "Allowed values", "column", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn rejects_values_outside_the_list() {
        let data = table(
            &["region", "n"],
            &[&["north", "1"], &["south", "2"], &["mars", "3"]],
        );

        let outcome = run(
            &data,
            Clause::new(
                "allowed",
                Some("region"),
                json!({ "values": ["north", "south"] }),
            ),
        );

        assert_eq!((outcome.failing, outcome.rows.clone()), (1, vec![2]));

        assert!(
            run(
                &data,
                Clause::new("allowed", Some("n"), json!({ "values": [1, 2, 3] }))
            )
            .passed
        );

        assert!(!run(&data, Clause::new("allowed", Some("region"), json!({}))).passed);
    }
}
