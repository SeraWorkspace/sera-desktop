use serde_json::json;

use super::{
    keys::days, rounded, Analysis, Ask, Customers, Field, Fit, Moments, Picture, Role, Setting,
    Sheet, Template,
};
use crate::code::{fill, literal, number};

const CODE: &str = include_str!("code/churn.py");
const STATES: [&str; 2] = ["Active", "Churned"];

const ROLES: &[Role] = &[
    Role("customer", "Customer", Fit::Any, false),
    Role("date", "Order date", Fit::Date, false),
    Role("revenue", "Revenue", Fit::Number, true),
];

const SETTINGS: &[Setting] = &[Setting("days", "Churned after (days)", Field::Number, "90")];

struct Life {
    first: f64,
    last: f64,
    orders: f64,
    revenue: f64,
}

impl Default for Life {
    fn default() -> Self {
        Self {
            first: f64::INFINITY,
            last: f64::NEG_INFINITY,
            orders: 0.0,
            revenue: 0.0,
        }
    }
}

fn run(ask: &Ask<'_>) -> Result<Analysis, String> {
    let (customer_name, customer) = ask.column("customer")?;
    let (date_name, date) = ask.column("date")?;
    let revenue = ask.optional("revenue");
    let limit: f64 = ask.option("days", 90.0);

    if limit < 0.0 {
        return Err(format!("the churn delay is 0 days or more, not {limit}"));
    }

    let moments = Moments::of(date_name, date)?;
    let customers = Customers::of(customer);
    let today = moments
        .latest()
        .ok_or_else(|| format!("`{date_name}` holds no dates"))?;
    let mut lives: Vec<Life> = (0..customers.len()).map(|_| Life::default()).collect();

    (0..date.len()).for_each(|row| {
        let (Some(at), Some(moment)) = (customers.rows[row], moments.get(row)) else {
            return;
        };

        let life = &mut lives[at];

        life.first = life.first.min(moment);
        life.last = life.last.max(moment);
        life.orders += 1.0;

        life.revenue += revenue
            .filter(|(_, column)| column.validity().get(row))
            .and_then(|(_, column)| column.numbers())
            .map_or(0.0, |values| values[row]);
    });

    let kept: Vec<usize> = (0..lives.len())
        .filter(|c| lives[*c].orders > 0.0)
        .collect();
    let pick = |read: fn(&Life) -> f64| kept.iter().map(|c| read(&lives[*c])).collect::<Vec<_>>();
    let since: Vec<f64> = pick(|life| life.last)
        .iter()
        .map(|last| days(today - last))
        .collect();
    let churned: Vec<bool> = since.iter().map(|days| *days > limit).collect();
    let names: Vec<&str> = kept.iter().map(|c| customers.names[*c].as_str()).collect();

    let lifetime: Vec<f64> = kept
        .iter()
        .map(|c| days(lives[*c].last - lives[*c].first))
        .collect();

    let mut sheet = Sheet::new()
        .texts(customer_name, &names)
        .dates("first", pick(|life| life.first))
        .dates("last", pick(|life| life.last))
        .numbers("orders", pick(|life| life.orders));

    if revenue.is_some() {
        sheet = sheet.numbers("revenue", pick(|life| life.revenue));
    }

    let flags: Vec<&str> = churned
        .iter()
        .map(|gone| if *gone { "True" } else { "False" })
        .collect();

    let table = sheet
        .numbers("lifetime_days", lifetime.clone())
        .numbers("days_since", since)
        .texts("churned", &flags)
        .finish();

    let lost = churned.iter().filter(|gone| **gone).count() as f64;
    let total = names.len() as f64;
    let rate = rounded(lost / total.max(1.0) * 100.0);
    let mean_life = rounded(lifetime.iter().sum::<f64>() / total.max(1.0));

    let picture = Picture::new(
        "bar",
        "basic",
        "Active and churned customers",
        json!({ "labels": STATES, "values": [total - lost, lost] }),
    );

    let summary = format!(
        "{lost} of {total} customers ({rate}%) have not ordered for more than {limit} days; \
         an average customer stays {mean_life} days.",
    );

    let revenue_line = match revenue {
        Some((name, _)) => format!("\n        revenue=({}, \"sum\"),", literal(name)),
        None => String::new(),
    };

    let code = fill(
        CODE,
        &[
            ("customer", &literal(customer_name)),
            ("date", &literal(date_name)),
            ("revenue", &revenue_line),
            ("days", &number(limit)),
        ],
    );

    Ok(Analysis::new(table, picture)
        .says(summary)
        .counts(&[
            ("customers", total),
            ("churned", lost),
            ("churn_rate", rate),
            ("lifetime_days", mean_life),
        ])
        .coded(code))
}

inventory::submit! {
    Template(
        "churn",
        "Lifetime and churn",
        "First and last order per customer, how long they stayed and who has gone quiet",
        4,
        ROLES,
        SETTINGS,
        run,
    )
}

#[cfg(test)]
mod tests {
    use crate::analysis::{
        find,
        tests::{ask, numbers, pairs, table, texts},
    };

    #[test]
    fn measures_lifetime_and_flags_quiet_customers() {
        let data = table(
            &["who", "day", "paid"],
            &[
                &["a", "2025-01-01", "10"],
                &["a", "2025-06-30", "5"],
                &["b", "2025-02-01", "7"],
                &["b", "2025-02-11", ""],
                &["", "2025-03-01", "9"],
            ],
        );

        let roles = pairs(&[("customer", "who"), ("date", "day"), ("revenue", "paid")]);
        let options = pairs(&[("days", "100")]);
        let found = find("churn")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();

        assert_eq!(texts(&found.table, "who"), ["a", "b"]);
        assert_eq!(numbers(&found.table, "orders"), [2.0, 2.0]);
        assert_eq!(numbers(&found.table, "revenue"), [15.0, 7.0]);
        assert_eq!(numbers(&found.table, "lifetime_days"), [180.0, 10.0]);
        assert_eq!(numbers(&found.table, "days_since"), [0.0, 139.0]);
        assert_eq!(texts(&found.table, "churned"), ["False", "True"]);
        assert!(found.code.contains("revenue=(\"paid\", \"sum\")"));
    }
}
