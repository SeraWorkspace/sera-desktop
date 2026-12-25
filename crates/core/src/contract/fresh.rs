use serde_json::json;

use super::{Clause, Context, Finding, Rule};
use crate::store::{date, Precision, Table};

const DAY: f64 = 86_400_000.0;

fn check(table: &Table, clause: &Clause, context: &Context) -> Result<Finding, String> {
    let column = clause.column(table)?;

    if column.precision().is_none() {
        return Err("freshness needs a date column".into());
    }

    let days = clause
        .number("days")
        .ok_or("this rule needs a number of days")?;

    let values = column.ordinals().unwrap_or_default();
    let validity = column.validity();

    let newest = (0..values.len())
        .filter(|&r| validity.get(r))
        .map(|r| values[r])
        .fold(f64::NEG_INFINITY, f64::max);

    if !newest.is_finite() {
        return Err("the column has no date".into());
    }

    let age = (context.now - newest) / DAY;
    let stale = age > days;

    Ok(Finding {
        failing: usize::from(stale),
        message: format!(
            "newest date {}, {} days old",
            date::format(newest, Precision::Day),
            age.floor().max(0.0)
        ),
        ..Finding::default()
    }
    .measured(json!(age)))
}

inventory::submit! { Rule("fresh", "Freshness", "column", check) }

#[cfg(test)]
mod tests {
    use crate::contract::{check, tests::*, Clause, Context, Contract};
    use crate::store::date::days_from_civil;
    use serde_json::json;

    #[test]
    fn measures_the_age_of_the_newest_date() {
        let data = table(&["day", "n"], &[&["2026-12-01", "1"], &["2026-12-20", "2"]]);
        let now = days_from_civil(2026, 12, 23) as f64 * 86_400_000.0;

        let at = |days: u32| {
            let clause = Clause::new("fresh", Some("day"), json!({ "days": days }));

            check(
                &data,
                &Contract {
                    clauses: vec![clause],
                },
                &Context { now },
            )
            .remove(0)
        };

        assert!(at(7).passed);
        let stale = at(2);

        assert_eq!(
            (stale.passed, stale.message.as_str()),
            (false, "newest date 2026-12-20, 3 days old")
        );

        assert!(!run(&data, Clause::new("fresh", Some("n"), json!({ "days": 1 }))).passed);
    }
}
