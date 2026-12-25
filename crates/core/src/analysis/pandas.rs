use std::path::PathBuf;

use crate::{
    analysis::{
        find,
        tests::{ask, pairs},
    },
    source,
    store::Table,
};

const TOLERANCE: f64 = 0.011;

struct Case(
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [(&'static str, &'static str)],
);

const STEPS: &[(&str, &str)] = &[("steps", "visit, signup, cart, paid")];

const CASES: &[Case] = &[
    Case(
        "funnel",
        "funnel",
        "events",
        &[("user", "user"), ("step", "event")],
        STEPS,
    ),
    Case(
        "funnel_plan",
        "funnel",
        "events",
        &[("user", "user"), ("step", "event"), ("segment", "plan")],
        STEPS,
    ),
    Case(
        "cohort",
        "cohort",
        "orders",
        &[("user", "customer"), ("date", "day")],
        &[("grain", "month")],
    ),
    Case(
        "rfm",
        "rfm",
        "orders",
        &[
            ("customer", "customer"),
            ("date", "day"),
            ("amount", "amount"),
        ],
        &[],
    ),
    Case(
        "pareto",
        "pareto",
        "orders",
        &[("item", "product"), ("value", "amount")],
        &[("a", "80"), ("b", "95")],
    ),
    Case(
        "churn",
        "churn",
        "orders",
        &[
            ("customer", "customer"),
            ("date", "day"),
            ("revenue", "amount"),
        ],
        &[("days", "90")],
    ),
];

fn fixture(name: &str) -> Table {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("analysis")
        .join(format!("{name}.csv"));

    source::open(&path).unwrap()
}

fn cells(table: &Table, name: &str) -> Vec<String> {
    let column = table
        .column(name)
        .unwrap_or_else(|| panic!("no column {name}"));

    (0..column.len())
        .map(|row| column.cell(row).to_string())
        .collect()
}

fn same(found: &str, wanted: &str) -> bool {
    match (found.parse::<f64>(), wanted.parse::<f64>()) {
        (Ok(found), Ok(wanted)) => (found - wanted).abs() <= TOLERANCE,
        _ => found == wanted,
    }
}

#[test]
fn every_template_matches_its_generated_pandas_code() {
    CASES.iter().for_each(|case| {
        let data = fixture(case.2);
        let roles = pairs(case.3);
        let options = pairs(case.4);
        let template = find(case.1).unwrap();
        let found = template.run(&ask(&data, &roles, &options)).unwrap();
        let wanted = fixture(&format!("{}.expected", case.0));

        assert_eq!(found.table.names(), wanted.names(), "{} columns", case.0);

        wanted.names().iter().for_each(|name| {
            let pairs = cells(&found.table, name)
                .into_iter()
                .zip(cells(&wanted, name));

            pairs.enumerate().for_each(|(row, (found, wanted))| {
                assert!(
                    same(&found, &wanted),
                    "{} {name} row {row}: {found} against {wanted}",
                    case.0,
                );
            });
        });

        assert_eq!(found.table.shape(), wanted.shape(), "{} shape", case.0);
    });
}
