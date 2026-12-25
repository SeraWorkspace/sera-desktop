use serde_json::json;

use super::{Clause, Context, Finding, Rule};
use crate::store::Table;

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let rows = table.shape().0 as f64;

    let (low, high) = (
        clause.number("min").unwrap_or(0.0),
        clause.number("max").unwrap_or(f64::INFINITY),
    );

    let fits = (low..=high).contains(&rows);

    Ok(Finding {
        failing: usize::from(!fits),
        message: match fits {
            true => format!("{rows} rows"),
            false => format!("{rows} rows, outside {low} to {high}"),
        },
        ..Finding::default()
    }
    .measured(json!(rows)))
}

inventory::submit! { Rule("rows", "Row count", "table", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn keeps_the_row_count_in_its_band() {
        let data = table(&["n"], &[&["1"], &["2"], &["3"]]);

        assert!(
            run(
                &data,
                Clause::new("rows", None, json!({ "min": 1, "max": 3 }))
            )
            .passed
        );

        let short = run(&data, Clause::new("rows", None, json!({ "min": 10 })));

        assert_eq!(
            (short.passed, short.message.as_str()),
            (false, "3 rows, outside 10 to inf")
        );
    }
}
