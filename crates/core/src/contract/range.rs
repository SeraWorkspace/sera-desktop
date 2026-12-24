use serde_json::json;

use super::{Clause, Context, Finding, Rule};
use crate::store::Table;

fn check(table: &Table, clause: &Clause, _: &Context) -> Result<Finding, String> {
    let column = clause.column(table)?;
    let values = column.ordinals().ok_or("a range needs numbers or dates")?;

    let (low, high) = (
        clause.number("min").unwrap_or(f64::NEG_INFINITY),
        clause.number("max").unwrap_or(f64::INFINITY),
    );

    let validity = column.validity();

    let outside =
        (0..values.len()).filter(|&r| validity.get(r) && (values[r] < low || values[r] > high));

    let (seen_low, seen_high) = (0..values.len())
        .filter(|&r| validity.get(r))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), r| {
            (lo.min(values[r]), hi.max(values[r]))
        });

    let finite = |value: f64| value.is_finite().then_some(value);
    let measured = json!({ "min": finite(seen_low), "max": finite(seen_high) });

    Ok(Finding::rows(outside, |n| match n {
        0 => "every value is in range".into(),
        n => format!("{n} values outside the range"),
    })
    .measured(measured))
}

inventory::submit! { Rule("range", "Range", "column", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{tests::*, Clause};
    use serde_json::json;

    #[test]
    fn lists_the_rows_outside_the_bounds() {
        let data = table(&["n"], &[&["1"], &["5"], &[""], &["-2"], &["12"]]);

        let outcome = run(
            &data,
            Clause::new("range", Some("n"), json!({ "min": 0, "max": 10 })),
        );

        assert_eq!((outcome.failing, outcome.rows.clone()), (2, vec![3, 4]));
        assert_eq!(outcome.measured, json!({ "min": -2.0, "max": 12.0 }));
        assert!(run(&data, Clause::new("range", Some("n"), json!({ "min": -5 }))).passed);
    }
}
