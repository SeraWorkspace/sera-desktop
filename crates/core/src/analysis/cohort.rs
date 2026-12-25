use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use super::{
    keys::DAY, rounded, Analysis, Ask, Customers, Field, Fit, Moments, Picture, Role, Setting,
    Sheet, Template,
};
use crate::{
    code::{fill, literal},
    shape::Grain,
    store::date::civil_from_days,
};

const CODE: &str = include_str!("code/cohort.py");

const ROLES: &[Role] = &[
    Role("user", "User", Fit::Any, false),
    Role("date", "Activity date", Fit::Date, false),
];

const SETTINGS: &[Setting] = &[Setting("grain", "Cohort period", Field::Grain, "month")];

type Label = fn(&'static Grain, f64) -> String;

struct Period(&'static str, &'static str, Label);

fn named(grain: &'static Grain, key: f64) -> String {
    grain.label(key, 1)
}

fn civil(key: f64) -> (i64, u32, u32) {
    civil_from_days((key / DAY).floor() as i64)
}

fn week(_: &'static Grain, key: f64) -> String {
    let (y, m, d) = civil(key);
    let (to_y, to_m, to_d) = civil(key + 6.0 * DAY);

    format!("{y:04}-{m:02}-{d:02}/{to_y:04}-{to_m:02}-{to_d:02}")
}

fn quarter(_: &'static Grain, key: f64) -> String {
    let (year, month, _) = civil(key);

    format!("{year:04}Q{}", (month - 1) / 3 + 1)
}

const PERIODS: &[Period] = &[
    Period("day", "D", named),
    Period("week", "W", week),
    Period("month", "M", named),
    Period("quarter", "Q", quarter),
    Period("year", "Y", named),
];

struct Cohort {
    label: String,
    sizes: Vec<f64>,
}

fn period(id: &str) -> Result<(&'static Period, &'static Grain), String> {
    let found = PERIODS
        .iter()
        .find(|p| p.0 == id)
        .ok_or_else(|| format!("cohorts are by day, week, month, quarter or year, not {id}"))?;

    let grain = Grain::find(found.0).ok_or_else(|| format!("no grain named {id}"))?;

    Ok((found, grain))
}

fn run(ask: &Ask<'_>) -> Result<Analysis, String> {
    let (user_name, user) = ask.column("user")?;
    let (date_name, date) = ask.column("date")?;
    let chosen = ask.text("grain");
    let (period, grain) = period(if chosen.is_empty() { "month" } else { chosen })?;
    let users = Customers::of(user);
    let moments = Moments::of(date_name, date)?;

    let active: Vec<(usize, f64)> = (0..date.len())
        .filter_map(|row| Some((users.rows[row]?, grain.floor(moments.get(row)?, 1))))
        .collect();

    if active.is_empty() {
        return Err(format!(
            "`{date_name}` and `{user_name}` share no filled row"
        ));
    }

    let mut first = vec![f64::INFINITY; users.len()];

    active
        .iter()
        .for_each(|(user, key)| first[*user] = first[*user].min(*key));

    let least = active
        .iter()
        .map(|(_, key)| *key)
        .fold(f64::INFINITY, f64::min);
    let most = active
        .iter()
        .map(|(_, key)| *key)
        .fold(f64::NEG_INFINITY, f64::max);

    let span: Vec<f64> = std::iter::successors(Some(least), |key| Some(grain.next(*key, 1)))
        .take_while(|key| *key <= most)
        .collect();

    let place = |key: f64| span.partition_point(|k| *k < key);

    let seen: BTreeSet<(usize, usize, usize)> = active
        .iter()
        .map(|(user, key)| {
            let start = place(first[*user]);

            (start, place(*key) - start, *user)
        })
        .collect();

    let mut counted: BTreeMap<(usize, usize), f64> = BTreeMap::new();

    seen.iter()
        .for_each(|(start, gap, _)| *counted.entry((*start, *gap)).or_default() += 1.0);

    let width = counted.keys().map(|(_, gap)| gap + 1).max().unwrap_or(1);

    let cohorts: Vec<Cohort> = counted
        .keys()
        .map(|(start, _)| *start)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|start| Cohort {
            label: (period.2)(grain, span[start]),
            sizes: (0..width)
                .map(|gap| counted.get(&(start, gap)).copied().unwrap_or(f64::NAN))
                .collect(),
        })
        .collect();

    let rows: Vec<(&Cohort, usize, f64)> = cohorts
        .iter()
        .flat_map(|c| (0..width).map(move |gap| (c, gap, c.sizes[gap])))
        .filter(|(_, _, users)| users.is_finite())
        .collect();

    let retention = |(c, _, users): &(&Cohort, usize, f64)| rounded(users / c.sizes[0] * 100.0);

    let table = Sheet::new()
        .texts(
            "cohort",
            &rows.iter().map(|r| r.0.label.as_str()).collect::<Vec<_>>(),
        )
        .numbers("period", rows.iter().map(|r| r.1 as f64).collect())
        .numbers("users", rows.iter().map(|r| r.2).collect())
        .numbers("size", rows.iter().map(|r| r.0.sizes[0]).collect())
        .numbers("retention", rows.iter().map(retention).collect())
        .finish();

    let matrix: Vec<f64> = cohorts
        .iter()
        .flat_map(|c| {
            c.sizes
                .iter()
                .map(|users| rounded(users / c.sizes[0] * 100.0))
        })
        .map(|value| if value.is_finite() { value } else { 0.0 })
        .collect();

    let picture = Picture::new(
        "heatmap",
        "annotated",
        "Retention by cohort, % of the cohort still active",
        json!({
            "labels": cohorts.iter().map(|c| &c.label).collect::<Vec<_>>(),
            "col_labels": (0..width).map(|gap| gap.to_string()).collect::<Vec<_>>(),
            "values": matrix,
        }),
    );

    let returning: Vec<f64> = rows.iter().filter(|r| r.1 == 1).map(retention).collect();

    let back = match returning.is_empty() {
        true => 0.0,
        false => rounded(returning.iter().sum::<f64>() / returning.len() as f64),
    };

    let summary = format!(
        "{} cohorts of {} users; on average {back}% come back one {} later.",
        cohorts.len(),
        users.len(),
        grain.title().to_lowercase(),
    );

    let code = fill(
        CODE,
        &[
            ("user", &literal(user_name)),
            ("date", &literal(date_name)),
            ("freq", &literal(period.1)),
        ],
    );

    Ok(Analysis::new(table, picture)
        .says(summary)
        .counts(&[
            ("cohorts", cohorts.len() as f64),
            ("users", users.len() as f64),
            ("returning", back),
        ])
        .coded(code))
}

inventory::submit! {
    Template(
        "cohort",
        "Cohort retention",
        "Groups users by their first active period and follows how many come back",
        1,
        ROLES,
        SETTINGS,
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

    fn visits() -> crate::store::Table {
        table(
            &["user", "day"],
            &[
                &["a", "2025-01-05"],
                &["b", "2025-01-20"],
                &["a", "2025-02-02"],
                &["c", "2025-02-14"],
                &["a", "2025-03-30"],
                &["c", "2025-03-01"],
                &["b", ""],
            ],
        )
    }

    #[test]
    fn follows_each_monthly_cohort_like_pandas_periods() {
        let data = visits();
        let roles = pairs(&[("user", "user"), ("date", "day")]);
        let options = pairs(&[]);
        let found = find("cohort")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();

        assert_eq!(
            texts(&found.table, "cohort"),
            ["2025-01", "2025-01", "2025-01", "2025-02", "2025-02"]
        );

        assert_eq!(numbers(&found.table, "period"), [0.0, 1.0, 2.0, 0.0, 1.0]);
        assert_eq!(numbers(&found.table, "users"), [2.0, 1.0, 1.0, 1.0, 1.0]);
        assert_eq!(
            numbers(&found.table, "retention"),
            [100.0, 50.0, 50.0, 100.0, 100.0]
        );
        assert_eq!(found.picture.kwargs["col_labels"], json!(["0", "1", "2"]));
        assert_eq!(
            found.picture.kwargs["values"],
            json!([100.0, 50.0, 50.0, 100.0, 100.0, 0.0])
        );
    }

    #[test]
    fn labels_weeks_and_quarters_as_pandas_prints_periods() {
        let data = visits();
        let roles = pairs(&[("user", "user"), ("date", "day")]);

        let label = |grain: &str| {
            let options = pairs(&[("grain", grain)]);
            let found = find("cohort")
                .unwrap()
                .run(&ask(&data, &roles, &options))
                .unwrap();

            texts(&found.table, "cohort")[0].clone()
        };

        assert_eq!(label("week"), "2024-12-30/2025-01-05");
        assert_eq!(label("quarter"), "2025Q1");
        assert_eq!(label("year"), "2025");
        assert!(find("cohort")
            .unwrap()
            .run(&ask(&data, &roles, &pairs(&[("grain", "hour")])))
            .is_err());
    }
}
