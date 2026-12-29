use std::collections::BTreeMap;

use serde_json::json;

use super::{
    rounded, Analysis, Ask, Customers, Field, Fit, Picture, Role, Setting, Sheet, Template,
};
use crate::{
    code::{fill, literal},
    shape::Codes,
    store::Column,
};

const CODE: &str = include_str!("code/funnel.py");
const STEPS: usize = 64;
const SHOWN: usize = 8;
const ASSEMBLE: &str = concat!(
    "seen.groupby(level=0).apply(reached)",
    ".reset_index(level=0).reset_index(drop=True)",
);

const ROLES: &[Role] = &[
    Role("user", "User", Fit::Any, false),
    Role("step", "Step", Fit::Any, false),
    Role("segment", "Segment", Fit::Any, true),
];

const SETTINGS: &[Setting] = &[Setting("steps", "Ordered steps", Field::Steps, "")];

struct Reached {
    segment: String,
    users: Vec<f64>,
}

impl Reached {
    fn conversion(&self) -> Vec<f64> {
        let first = self
            .users
            .first()
            .copied()
            .filter(|n| *n > 0.0)
            .unwrap_or(1.0);

        self.users
            .iter()
            .map(|users| rounded(users / first * 100.0))
            .collect()
    }

    fn previous(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let before = self.users.first().into_iter().chain(self.users.iter());

        self.users.iter().copied().zip(before.copied())
    }

    fn step_conversion(&self) -> Vec<f64> {
        self.previous()
            .map(|(users, before)| rounded(users / before.max(1.0) * 100.0))
            .collect()
    }

    fn dropped(&self) -> Vec<f64> {
        self.previous()
            .map(|(users, before)| before - users)
            .collect()
    }
}

fn chosen(ask: &Ask<'_>, step: &Column) -> Vec<String> {
    let listed: Vec<String> = ask
        .text("steps")
        .split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();

    if !listed.is_empty() {
        return listed;
    }

    let codes = Codes::of(step);
    let names = codes.names();
    let counts = codes.counts();
    let mut present: Vec<usize> = (0..names.len()).filter(|c| counts[*c] > 0).collect();

    present.sort_by(|a, b| counts[*b].cmp(&counts[*a]).then(names[*a].cmp(&names[*b])));
    present
        .into_iter()
        .map(|code| names[code].clone())
        .collect()
}

fn masks(
    users: &Customers,
    step: &Column,
    steps: &[String],
    segments: Option<&Customers>,
) -> BTreeMap<(usize, usize), u64> {
    let codes = Codes::of(step);
    let names = codes.names();

    let bits: Vec<Option<usize>> = names
        .iter()
        .map(|name| steps.iter().position(|s| s == name))
        .collect();

    let mut seen = BTreeMap::new();

    (0..step.len()).for_each(|row| {
        let segment = match segments {
            Some(groups) => groups.rows[row],
            None => Some(0),
        };

        let (Some(segment), Some(user)) = (segment, users.rows[row]) else {
            return;
        };

        let bit = codes.code(row).and_then(|code| bits[code]);
        let mask: &mut u64 = seen.entry((segment, user)).or_default();

        *mask |= bit.map_or(0, |bit| 1 << bit);
    });

    seen
}

fn reached(masks: &BTreeMap<(usize, usize), u64>, steps: usize, segment: usize) -> Vec<f64> {
    (0..steps)
        .map(|k| {
            let prefix = u64::MAX >> (63 - k);

            masks
                .range((segment, 0)..(segment + 1, 0))
                .filter(|(_, mask)| *mask & prefix == prefix)
                .count() as f64
        })
        .collect()
}

fn table(found: &[Reached], steps: &[String], segmented: Option<&str>) -> crate::store::Table {
    let repeat = |pick: fn(&Reached) -> Vec<f64>| found.iter().flat_map(pick).collect::<Vec<_>>();
    let step: Vec<&String> = found.iter().flat_map(|_| steps.iter()).collect();

    let sheet = match segmented {
        Some(name) => {
            let labels: Vec<&str> = found
                .iter()
                .flat_map(|r| steps.iter().map(|_| r.segment.as_str()))
                .collect();

            Sheet::new().texts(name, &labels)
        }
        None => Sheet::new(),
    };

    sheet
        .texts("step", &step)
        .numbers("users", repeat(|r| r.users.clone()))
        .numbers("conversion", repeat(Reached::conversion))
        .numbers("step_conversion", repeat(Reached::step_conversion))
        .numbers("dropped", repeat(Reached::dropped))
        .finish()
}

fn largest(found: &[Reached]) -> Vec<&Reached> {
    let mut shown: Vec<&Reached> = found.iter().collect();

    if shown.len() > SHOWN {
        shown.sort_by(|a, b| b.users[0].total_cmp(&a.users[0]));
        shown.truncate(SHOWN);
    }

    shown
}

fn picture(found: &[&Reached], steps: &[String], segmented: bool) -> Picture {
    match segmented {
        false => Picture::new(
            "funnel",
            "basic",
            "Users reaching each step",
            json!({ "labels": steps, "values": found[0].users }),
        ),
        true => Picture::new(
            "funnel",
            "grouped",
            "Users reaching each step by segment",
            json!({
                "labels": steps,
                "values": found[0].users,
                "series": found.iter().map(|r| &r.users).collect::<Vec<_>>(),
                "series_names": found.iter().map(|r| &r.segment).collect::<Vec<_>>(),
            }),
        ),
    }
}

fn code(user: &str, step: &str, segment: Option<&str>, steps: &[String]) -> String {
    let listed: Vec<String> = steps.iter().map(|s| literal(s)).collect();

    let (keys, assemble) = match segment {
        None => (literal(user), "reached(seen)".to_owned()),
        Some(name) => (
            format!("[{}, {}]", literal(name), literal(user)),
            ASSEMBLE.to_owned(),
        ),
    };

    fill(
        CODE,
        &[
            ("steps", &format!("[{}]", listed.join(", "))),
            ("user", &literal(user)),
            ("step", &literal(step)),
            ("keys", &keys),
            ("assemble", &assemble),
        ],
    )
}

fn run(ask: &Ask<'_>) -> Result<Analysis, String> {
    let (user_name, user) = ask.column("user")?;
    let (step_name, step) = ask.column("step")?;
    let segment = ask.optional("segment");
    let steps = chosen(ask, step);

    if steps.is_empty() {
        return Err(format!("`{step_name}` has no steps"));
    }

    if steps.len() > STEPS {
        return Err(format!("a funnel takes at most {STEPS} steps"));
    }

    let users = Customers::of(user);
    let groups = segment.map(|(_, column)| Customers::of(column));
    let seen = masks(&users, step, &steps, groups.as_ref());

    let names = match &groups {
        Some(groups) => groups.names.clone(),
        None => vec![String::new()],
    };

    let found: Vec<Reached> = names
        .into_iter()
        .enumerate()
        .map(|(at, segment)| Reached {
            segment,
            users: reached(&seen, steps.len(), at),
        })
        .filter(|r| groups.is_none() || r.users[0] > 0.0)
        .collect();

    if found.is_empty() || found.iter().all(|r| r.users[0] == 0.0) {
        return Err(format!("no user reached `{}`", steps[0]));
    }

    let segmented = segment.map(|(name, _)| name);
    let entered = found.iter().map(|r| r.users[0]).sum::<f64>();
    let converted = found.iter().map(|r| r.users[steps.len() - 1]).sum::<f64>();

    let shown = largest(&found);
    let note = format!(
        "The chart shows the {} largest of {} segments. The dataset holds them all.",
        shown.len(),
        found.len(),
    );

    let summary = format!(
        "{} of {} users who reached {} went on to {} ({}%).",
        converted,
        entered,
        steps[0],
        steps[steps.len() - 1],
        rounded(converted / entered * 100.0),
    );

    Ok(Analysis::new(
        table(&found, &steps, segmented),
        picture(&shown, &steps, segmented.is_some()),
    )
    .says(summary)
    .notes(shown.len() < found.len(), note)
    .counts(&[
        ("entered", entered),
        ("converted", converted),
        ("steps", steps.len() as f64),
    ])
    .coded(code(user_name, step_name, segmented, &steps)))
}

inventory::submit! {
    Template(
        "funnel",
        "Funnel",
        "Ordered steps with the conversion and the drop-off at each step, per segment",
        0,
        ROLES,
        SETTINGS,
        run,
    )
}

#[cfg(test)]
mod tests {
    use crate::analysis::{
        find,
        tests::{ask, numbers, pairs, table as rows, texts},
    };

    fn events() -> crate::store::Table {
        rows(
            &["user", "event", "plan"],
            &[
                &["1", "visit", "free"],
                &["1", "signup", "free"],
                &["1", "paid", "free"],
                &["2", "visit", "pro"],
                &["2", "signup", "pro"],
                &["3", "visit", "free"],
                &["3", "paid", "free"],
                &["4", "visit", "pro"],
                &["", "visit", "pro"],
                &["5", "signup", "free"],
            ],
        )
    }

    #[test]
    fn counts_users_who_reached_every_step_before() {
        let data = events();
        let roles = pairs(&[("user", "user"), ("step", "event")]);
        let options = pairs(&[("steps", "visit, signup, paid")]);
        let found = find("funnel")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();

        assert_eq!(numbers(&found.table, "users"), [4.0, 2.0, 1.0]);
        assert_eq!(numbers(&found.table, "conversion"), [100.0, 50.0, 25.0]);
        assert_eq!(
            numbers(&found.table, "step_conversion"),
            [100.0, 50.0, 50.0]
        );
        assert_eq!(numbers(&found.table, "dropped"), [0.0, 2.0, 1.0]);
        assert_eq!(found.picture.family, "funnel");
        assert_eq!(
            found.summary,
            "1 of 4 users who reached visit went on to paid (25%)."
        );
    }

    #[test]
    fn splits_by_segment_and_orders_steps_by_reach_when_unset() {
        let data = events();
        let roles = pairs(&[("user", "user"), ("step", "event"), ("segment", "plan")]);
        let options = pairs(&[]);
        let found = find("funnel")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();

        assert_eq!(
            texts(&found.table, "plan"),
            ["free", "free", "free", "pro", "pro", "pro"]
        );

        assert_eq!(
            texts(&found.table, "step"),
            ["visit", "signup", "paid", "visit", "signup", "paid"]
        );

        assert_eq!(
            numbers(&found.table, "users"),
            [2.0, 1.0, 1.0, 2.0, 1.0, 0.0]
        );
        assert_eq!(found.picture.variant, "grouped");
        assert!(found.code.contains("groupby(level=0)"));
        assert!(found.note.is_empty());
    }

    #[test]
    fn thousands_of_segments_draw_the_largest_and_keep_the_table_whole() {
        const SEGMENTS: usize = 5_000;

        let mut builder = crate::store::TableBuilder::new(["user", "event", "city"]);
        let mut push = |user: String, event: &str, city: usize| {
            builder.push_row([user, event.to_owned(), format!("c{city:04}")].iter());
        };

        for city in 0..SEGMENTS {
            let users = if city >= SEGMENTS - 3 { 3 } else { 1 };

            for user in 0..users {
                push(format!("{city}-{user}"), "visit", city);
            }

            push(format!("{city}-0"), "paid", city);
        }

        let data = builder.finish();
        let roles = pairs(&[("user", "user"), ("step", "event"), ("segment", "city")]);
        let options = pairs(&[("steps", "visit, paid")]);
        let found = find("funnel")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();
        let named = found.picture.kwargs["series_names"].as_array().unwrap();

        assert_eq!(found.table.shape().0, SEGMENTS * 2);
        assert_eq!(named.len(), 8);
        assert_eq!(named[..3], ["c4997", "c4998", "c4999"]);
        assert_eq!(found.picture.kwargs["series"].as_array().unwrap().len(), 8);
        assert_eq!(
            found.note,
            "The chart shows the 8 largest of 5000 segments. The dataset holds them all."
        );
    }
}
