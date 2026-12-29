use std::collections::BTreeMap;

use serde_json::json;

use super::{
    keys::{days, DAY},
    Analysis, Ask, Customers, Fit, Moments, Picture, Role, Sheet, Template,
};
use crate::code::{fill, literal};

const CODE: &str = include_str!("code/rfm.py");
const BINS: usize = 5;

const ROLES: &[Role] = &[
    Role("customer", "Customer", Fit::Any, false),
    Role("date", "Order date", Fit::Date, false),
    Role("amount", "Amount", Fit::Number, false),
];

struct Segment(&'static str, (u8, u8), (u8, u8));

const SEGMENTS: &[Segment] = &[
    Segment("Hibernating", (1, 2), (1, 2)),
    Segment("At risk", (1, 2), (3, 4)),
    Segment("Cannot lose them", (1, 2), (5, 5)),
    Segment("About to sleep", (3, 3), (1, 2)),
    Segment("Need attention", (3, 3), (3, 3)),
    Segment("Loyal", (3, 4), (4, 5)),
    Segment("Promising", (4, 4), (1, 1)),
    Segment("New", (5, 5), (1, 1)),
    Segment("Potential loyalists", (4, 5), (2, 3)),
    Segment("Champions", (5, 5), (4, 5)),
];

impl Segment {
    fn holds(&self, r: u8, f: u8) -> bool {
        (self.1 .0..=self.1 .1).contains(&r) && (self.2 .0..=self.2 .1).contains(&f)
    }

    fn of(r: u8, f: u8) -> &'static str {
        SEGMENTS
            .iter()
            .find(|segment| segment.holds(r, f))
            .map_or("", |segment| segment.0)
    }
}

#[derive(Clone, Copy, Default)]
struct Customer {
    last: f64,
    frequency: f64,
    monetary: f64,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    let diff = b - a;

    match t >= 0.5 {
        true => b - diff * (1.0 - t),
        false => a + diff * t,
    }
}

fn edges(n: usize) -> Vec<f64> {
    (0..=BINS)
        .map(|k| match k {
            BINS => 1.0,
            _ => k as f64 * (1.0 / BINS as f64),
        })
        .map(|q| {
            let index = q * (n - 1) as f64;
            let low = index.floor();
            let high = (low + 1.0).min((n - 1) as f64);

            lerp(low + 1.0, high + 1.0, index - low)
        })
        .collect()
}

fn ranks(values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..values.len()).collect();

    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]).then(a.cmp(b)));

    let mut ranks = vec![0.0; values.len()];

    order
        .iter()
        .enumerate()
        .for_each(|(at, index)| ranks[*index] = (at + 1) as f64);

    ranks
}

fn scores(values: &[f64], rising: bool) -> Vec<u8> {
    let bounds = edges(values.len());

    ranks(values)
        .into_iter()
        .map(|rank| (1..=BINS).find(|k| rank <= bounds[*k]).unwrap_or(BINS) as u8)
        .map(|bin| match rising {
            true => bin,
            false => BINS as u8 + 1 - bin,
        })
        .collect()
}

fn gather(ask: &Ask<'_>) -> Result<(Vec<String>, Vec<Customer>, f64), String> {
    let (_, customer) = ask.column("customer")?;
    let (date_name, date) = ask.column("date")?;
    let (_, amount) = ask.column("amount")?;
    let moments = Moments::of(date_name, date)?;
    let customers = Customers::of(customer);
    let values = amount.numbers().unwrap_or_default();
    let filled = amount.validity();

    let mut seen = vec![
        Customer {
            last: f64::NEG_INFINITY,
            ..Customer::default()
        };
        customers.len()
    ];

    (0..date.len()).for_each(|row| {
        let (Some(at), Some(moment)) = (customers.rows[row], moments.get(row)) else {
            return;
        };

        let one = &mut seen[at];

        one.last = one.last.max(moment);
        one.frequency += 1.0;
        one.monetary += if filled.get(row) { values[row] } else { 0.0 };
    });

    let kept: Vec<usize> = (0..seen.len())
        .filter(|c| seen[*c].frequency > 0.0)
        .collect();
    let latest = moments
        .latest()
        .ok_or_else(|| format!("`{date_name}` holds no dates"))?;

    Ok((
        kept.iter().map(|c| customers.names[*c].clone()).collect(),
        kept.iter().map(|c| seen[*c]).collect(),
        latest + DAY,
    ))
}

fn run(ask: &Ask<'_>) -> Result<Analysis, String> {
    let (names, customers, today) = gather(ask)?;

    if customers.len() < 2 {
        return Err("RFM needs at least two customers with an order".into());
    }

    let recency: Vec<f64> = customers.iter().map(|c| days(today - c.last)).collect();
    let frequency: Vec<f64> = customers.iter().map(|c| c.frequency).collect();
    let monetary: Vec<f64> = customers.iter().map(|c| c.monetary).collect();
    let r = scores(&recency, false);
    let f = scores(&frequency, true);
    let m = scores(&monetary, true);

    let segments: Vec<&str> = r.iter().zip(&f).map(|(r, f)| Segment::of(*r, *f)).collect();

    let mut sizes: BTreeMap<&str, f64> = BTreeMap::new();

    segments
        .iter()
        .for_each(|segment| *sizes.entry(segment).or_default() += 1.0);

    let mut ranked: Vec<(&str, f64)> = sizes.into_iter().collect();

    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));

    let widened = |scores: &[u8]| scores.iter().map(|s| *s as f64).collect::<Vec<_>>();
    let customer = ask.roles["customer"].as_str();

    let table = Sheet::new()
        .texts(customer, &names)
        .numbers("recency", recency)
        .numbers("frequency", frequency)
        .numbers("monetary", monetary)
        .numbers("r", widened(&r))
        .numbers("f", widened(&f))
        .numbers("m", widened(&m))
        .texts("segment", &segments)
        .finish();

    let picture = Picture::new(
        "bar",
        "horizontal",
        "Customers per RFM segment",
        json!({
            "labels": ranked.iter().map(|s| s.0).collect::<Vec<_>>(),
            "values": ranked.iter().map(|s| s.1).collect::<Vec<_>>(),
        }),
    );

    let champions = segments.iter().filter(|s| **s == "Champions").count();
    let risk = segments
        .iter()
        .filter(|s| s.contains("risk") || s.contains("lose"))
        .count();

    let summary = format!(
        "{} customers in {} segments; {champions} champions and {risk} at risk or about to be lost.",
        names.len(),
        ranked.len(),
    );

    let code = fill(
        CODE,
        &[
            ("customer", &literal(customer)),
            ("date", &literal(&ask.roles["date"])),
            ("amount", &literal(&ask.roles["amount"])),
        ],
    );

    Ok(Analysis::new(table, picture)
        .says(summary)
        .counts(&[
            ("customers", names.len() as f64),
            ("champions", champions as f64),
            ("at_risk", risk as f64),
        ])
        .coded(code))
}

inventory::submit! {
    Template(
        "rfm",
        "RFM segmentation",
        "Scores customers on recency, frequency and spend, then names their segment",
        2,
        ROLES,
        &[],
        run,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{
        find,
        tests::{ask, numbers, pairs, table, texts},
    };

    #[test]
    fn splits_ranks_into_quintiles_as_pandas_qcut() {
        assert_eq!(scores(&[1.0, 2.0, 3.0, 4.0, 5.0], true), [1, 2, 3, 4, 5]);
        assert_eq!(scores(&[3.0, 1.0, 3.0, 2.0], true), [4, 1, 5, 2]);
        assert_eq!(scores(&[10.0, 20.0], false), [5, 1]);

        let eleven: Vec<f64> = (1..=11).map(f64::from).collect();

        assert_eq!(scores(&eleven, true), [1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]);
    }

    #[test]
    fn names_every_recency_and_frequency_pair() {
        let named = (1..=5).flat_map(|r| (1..=5).map(move |f| Segment::of(r, f)));

        assert!(named.into_iter().all(|segment| !segment.is_empty()));
        assert_eq!(Segment::of(5, 5), "Champions");
        assert_eq!(Segment::of(2, 3), "At risk");
    }

    #[test]
    fn scores_customers_on_their_orders() {
        let data = table(
            &["who", "day", "spent"],
            &[
                &["a", "2025-03-01", "10"],
                &["a", "2025-03-09", "30"],
                &["b", "2025-01-02", "5"],
                &["c", "2025-03-10", "200"],
                &["c", "2025-02-10", ""],
                &["c", "2025-03-04", "15"],
                &["d", "", "99"],
            ],
        );

        let roles = pairs(&[("customer", "who"), ("date", "day"), ("amount", "spent")]);
        let options = pairs(&[]);
        let found = find("rfm")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();

        assert_eq!(texts(&found.table, "who"), ["a", "b", "c"]);
        assert_eq!(numbers(&found.table, "recency"), [2.0, 68.0, 1.0]);
        assert_eq!(numbers(&found.table, "frequency"), [2.0, 1.0, 3.0]);
        assert_eq!(numbers(&found.table, "monetary"), [40.0, 5.0, 215.0]);
        assert_eq!(numbers(&found.table, "r"), [3.0, 1.0, 5.0]);
        assert_eq!(texts(&found.table, "segment")[2], "Champions");
    }
}
