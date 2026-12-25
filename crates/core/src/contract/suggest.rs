use std::collections::BTreeSet;

use serde_json::json;

use super::{Clause, Contract};
use crate::{
    kernel::stats,
    store::{Column, Kind, Table},
};

const LISTED: usize = 12;
const MARGIN: f64 = 0.1;
const BAND: f64 = 0.5;
const STALE: f64 = 2.0;
const DAY: f64 = 86_400_000.0;

fn widened(low: f64, high: f64) -> (f64, f64) {
    let reach = match (high - low) * MARGIN {
        0.0 => high.abs().max(1.0) * MARGIN,
        reach => reach,
    };

    let floor = match low >= 0.0 {
        true => (low - reach).max(0.0),
        false => low - reach,
    };

    (
        (floor * 1000.0).floor() / 1000.0,
        ((high + reach) * 1000.0).ceil() / 1000.0,
    )
}

fn column(name: &str, column: &Column, rows: usize, now: f64) -> Vec<Clause> {
    let kind = column.kind();

    if kind == Kind::Empty {
        return Vec::new();
    }

    let mut found = vec![Clause::new(
        "kind",
        Some(name),
        json!({ "kind": kind.label() }),
    )];

    if column.validity().nulls() == 0 {
        found.push(Clause::new("nulls", Some(name), json!({})));
    }

    match column {
        Column::Numeric(..) => {
            if let Some(s) = stats(column) {
                let (low, high) = widened(s.min, s.max);

                found.push(Clause::new(
                    "range",
                    Some(name),
                    json!({ "min": low, "max": high }),
                ));
            }
        }

        Column::Date(values, validity, _) => {
            let newest = (0..values.len())
                .filter(|&r| validity.get(r))
                .map(|r| values[r])
                .fold(f64::NEG_INFINITY, f64::max);

            let oldest = (0..values.len())
                .filter(|&r| validity.get(r))
                .map(|r| values[r])
                .fold(f64::INFINITY, f64::min);

            if newest > oldest {
                let cadence = (newest - oldest) / DAY / (rows.max(2) - 1) as f64;
                let age = ((now - newest) / DAY).max(0.0);
                let days = (cadence * STALE).max(age + cadence).ceil().max(1.0);
                found.push(Clause::new("fresh", Some(name), json!({ "days": days })));
            }
        }

        Column::Text(codes, dictionary, validity) => {
            let distinct = dictionary.len();

            if distinct <= LISTED && distinct * 4 <= rows {
                let used: BTreeSet<&str> = (0..codes.len())
                    .filter(|&r| validity.get(r))
                    .filter_map(|r| dictionary.get(codes[r]))
                    .collect();

                found.push(Clause::new(
                    "allowed",
                    Some(name),
                    json!({ "values": used }),
                ));
            }
        }
    }

    if rows > 1
        && column.validity().nulls() == 0
        && column.dictionary().is_some_and(|d| d.len() == rows)
    {
        found.push(Clause::new("unique", Some(name), json!({})));
    }

    found
}

pub fn suggest(table: &Table, now: f64) -> Contract {
    let rows = table.shape().0;

    let band = json!({
        "min": (rows as f64 * (1.0 - BAND)).floor(),
        "max": (rows as f64 * (1.0 + BAND)).ceil(),
    });

    Contract {
        clauses: std::iter::once(Clause::new("rows", None, band))
            .chain(
                table
                    .columns()
                    .flat_map(|(name, c)| column(name, c, rows, now)),
            )
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{check, tests::table, Context};

    #[test]
    fn drafts_a_contract_that_the_data_meets() {
        let data = table(
            &["id", "region", "revenue", "day", "note"],
            &[
                &["a1", "north", "120", "2026-12-01", "x"],
                &["a2", "south", "80", "2026-12-02", ""],
                &["a3", "north", "200", "2026-12-03", "y"],
                &["a4", "north", "150", "2026-12-04", "z"],
                &["a5", "south", "90", "2026-12-05", "w"],
                &["a6", "north", "95", "2026-12-06", "v"],
                &["a7", "south", "110", "2026-12-07", "u"],
                &["a8", "north", "130", "2026-12-08", "t"],
            ],
        );

        let now = crate::store::date::days_from_civil(2026, 12, 20) as f64 * DAY;
        let contract = suggest(&data, now);

        let rules: Vec<(&str, Option<&str>)> = contract
            .clauses
            .iter()
            .map(|c| (c.rule.as_str(), c.column.as_deref()))
            .collect();

        assert!(rules.contains(&("unique", Some("id"))));
        assert!(rules.contains(&("allowed", Some("region"))));
        assert!(rules.contains(&("range", Some("revenue"))));
        assert!(rules.contains(&("fresh", Some("day"))));
        assert!(!rules.contains(&("nulls", Some("note"))));
        let outcomes = check(&data, &contract, &Context { now });
        assert!(outcomes.iter().all(|o| o.passed), "{outcomes:?}");
    }
}
