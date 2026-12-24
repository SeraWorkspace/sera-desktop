use serde_json::json;

use super::{Clause, Context, Finding, Rule};
use crate::store::{Kind, Table};

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let column = clause.column(table)?;
    let wanted = clause.text("kind").ok_or("this rule needs a kind")?;

    let expected =
        Kind::from_label(wanted).ok_or_else(|| format!("`{wanted}` is not a column type"))?;

    let found = column.kind();
    let fits = found == expected || found == Kind::Empty;

    Ok(Finding {
        failing: usize::from(!fits),
        message: match fits {
            true => format!("is {wanted}"),
            false => format!("is {} instead of {wanted}", found.label()),
        },
        ..Finding::default()
    }
    .measured(json!(found.label())))
}

inventory::submit! { Rule("kind", "Type", "column", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn compares_the_detected_type() {
        let data = table(&["n", "city"], &[&["1", "Paris"], &["2", "Lyon"]]);

        assert!(
            run(
                &data,
                Clause::new("kind", Some("n"), json!({ "kind": "numeric" }))
            )
            .passed
        );

        let wrong = run(
            &data,
            Clause::new("kind", Some("city"), json!({ "kind": "numeric" })),
        );

        assert_eq!(
            (wrong.passed, wrong.message.as_str()),
            (false, "is categorical instead of numeric")
        );

        assert!(
            !run(
                &data,
                Clause::new("kind", Some("n"), json!({ "kind": "blob" }))
            )
            .passed
        );
    }
}
