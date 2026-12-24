use super::{Clause, Context, Finding, Rule};
use crate::{
    script::{self, Limits, Script},
    store::Table,
};

const PASSED: &str = "__contract";

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let expression = clause
        .text("expression")
        .ok_or("this rule needs an expression")?;

    let code = format!("table.add(\"{PASSED}\", |row| if ({expression}) {{ 1 }} else {{ 0 }});");

    let outcome = script::run(
        table,
        &[Script {
            name: "contract".into(),
            code,
            enabled: true,
        }],
        Limits::default(),
    );

    if let Some(fault) = outcome.faults.first() {
        return Err(fault.message.clone());
    }

    let result = outcome.table.ok_or("the expression gave no result")?;

    let column = result
        .column(PASSED)
        .ok_or("the expression gave no result")?;

    let values = column
        .numbers()
        .ok_or("the expression must be true or false")?;

    let validity = column.validity();
    let broken = (0..values.len()).filter(|&r| !validity.get(r) || values[r] != 1.0);

    Ok(Finding::rows(broken, |n| match n {
        0 => format!("every row meets {expression}"),
        n => format!("{n} rows break {expression}"),
    }))
}

inventory::submit! { Rule("expression", "Expression", "table", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn evaluates_a_sandboxed_expression_on_every_row() {
        let data = table(
            &["revenue", "cost"],
            &[&["10", "4"], &["3", "5"], &["8", "8"]],
        );

        let outcome = run(
            &data,
            Clause::new(
                "expression",
                None,
                json!({ "expression": "row.revenue >= row.cost" }),
            ),
        );

        assert_eq!((outcome.failing, outcome.rows.clone()), (1, vec![1]));
        assert_eq!(outcome.message, "1 rows break row.revenue >= row.cost");

        assert!(
            !run(
                &data,
                Clause::new(
                    "expression",
                    None,
                    json!({ "expression": "row.revenue >=" })
                )
            )
            .passed
        );
    }
}
