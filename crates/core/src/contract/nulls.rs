use serde_json::json;

use super::{Clause, Context, Finding, Rule};
use crate::store::Table;

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let column = clause.column(table)?;
    let allowed = clause.number("share").unwrap_or(0.0).clamp(0.0, 1.0);
    let validity = column.validity();
    let missing = validity.nulls();

    let share = if column.is_empty() {
        0.0
    } else {
        missing as f64 / column.len() as f64
    };

    let fits = share <= allowed;
    let rows = (0..column.len()).filter(|&r| !validity.get(r));

    let mut finding = match fits {
        true => Finding::rows(std::iter::empty(), |_| String::new()),
        false => Finding::rows(rows, |n| format!("{n} missing cells")),
    };

    if fits {
        finding.message = format!("{missing} missing cells, within the allowed share");
    }

    Ok(finding.measured(json!(share)))
}

inventory::submit! { Rule("nulls", "Not null", "column", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn counts_missing_cells_against_the_allowed_share() {
        let data = table(&["email"], &[&["a"], &[""], &["c"], &["d"]]);
        let strict = run(&data, Clause::new("nulls", Some("email"), json!({})));
        assert_eq!((strict.passed, strict.rows.clone()), (false, vec![1]));

        assert!(
            run(
                &data,
                Clause::new("nulls", Some("email"), json!({ "share": 0.25 }))
            )
            .passed
        );
    }
}
