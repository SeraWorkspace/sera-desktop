use serde_json::json;

use super::{
    rounded, Analysis, Ask, Customers, Field, Fit, Picture, Role, Setting, Sheet, Template,
};
use crate::code::{fill, literal, number};

const CODE: &str = include_str!("code/pareto.py");
const SHOWN: usize = 40;

const ROLES: &[Role] = &[
    Role("item", "Item", Fit::Any, false),
    Role("value", "Value", Fit::Number, false),
];

const SETTINGS: &[Setting] = &[
    Setting("a", "Class A up to (%)", Field::Number, "80"),
    Setting("b", "Class B up to (%)", Field::Number, "95"),
];

struct Class(&'static str, fn(f64, f64, f64) -> bool);

const CLASSES: &[Class] = &[
    Class("A", |before, a, _| before < a),
    Class("B", |before, _, b| before < b),
    Class("C", |_, _, _| true),
];

fn class(before: f64, a: f64, b: f64) -> &'static str {
    CLASSES
        .iter()
        .find(|class| (class.1)(before, a, b))
        .map_or("C", |class| class.0)
}

fn run(ask: &Ask<'_>) -> Result<Analysis, String> {
    let (item_name, item) = ask.column("item")?;
    let (value_name, value) = ask.column("value")?;
    let a: f64 = ask.option("a", 80.0);
    let b: f64 = ask.option("b", 95.0);

    if !(a > 0.0 && a <= b && b <= 100.0) {
        return Err(format!(
            "class limits need 0 < A ≤ B ≤ 100, not A = {a} and B = {b}"
        ));
    }

    let items = Customers::of(item);
    let values = value.numbers().unwrap_or_default();
    let filled = value.validity();
    let mut totals = vec![0.0; items.len()];

    (0..item.len())
        .filter(|row| filled.get(*row))
        .for_each(|row| {
            if let Some(at) = items.rows[row] {
                totals[at] += values[row];
            }
        });

    let mut order: Vec<usize> = (0..items.len()).collect();

    order.sort_by(|x, y| totals[*y].total_cmp(&totals[*x]));

    let sum: f64 = order.iter().map(|at| totals[*at]).sum();

    if sum == 0.0 {
        return Err(format!("`{value_name}` adds up to zero"));
    }

    let shares: Vec<f64> = order.iter().map(|at| totals[*at] / sum * 100.0).collect();

    let cumulative: Vec<f64> = shares
        .iter()
        .scan(0.0, |running, share| {
            *running += share;
            Some(*running)
        })
        .collect();

    let classes: Vec<&str> = shares
        .iter()
        .zip(&cumulative)
        .map(|(share, total)| class(total - share, a, b))
        .collect();

    let names: Vec<&str> = order.iter().map(|at| items.names[*at].as_str()).collect();

    let table = Sheet::new()
        .texts(item_name, &names)
        .numbers("value", order.iter().map(|at| totals[*at]).collect())
        .numbers("share", shares.iter().map(|s| rounded(*s)).collect())
        .numbers(
            "cumulative",
            cumulative.iter().map(|s| rounded(*s)).collect(),
        )
        .texts("class", &classes)
        .finish();

    let shown = names.len().min(SHOWN);

    let picture = Picture::new(
        "bar",
        "basic",
        "Value per item with the cumulative share",
        json!({
            "labels": &names[..shown],
            "values": order[..shown].iter().map(|at| totals[*at]).collect::<Vec<_>>(),
            "overlay_line": cumulative[..shown].iter().map(|s| rounded(*s)).collect::<Vec<_>>(),
        }),
    );

    let note = format!(
        "The chart shows the first {shown} of {} items. The dataset holds them all.",
        names.len(),
    );

    let leading = classes.iter().filter(|c| **c == "A").count();
    let share = rounded(leading as f64 / names.len() as f64 * 100.0);

    let summary = format!(
        "{leading} of {} items ({share}%) make {}% of {value_name}.",
        names.len(),
        rounded(cumulative[leading.max(1) - 1]),
    );

    let code = fill(
        CODE,
        &[
            ("item", &literal(item_name)),
            ("value", &literal(value_name)),
            ("a", &number(a)),
            ("b", &number(b)),
        ],
    );

    Ok(Analysis::new(table, picture)
        .says(summary)
        .notes(shown < names.len(), note)
        .counts(&[
            ("items", names.len() as f64),
            ("class_a", leading as f64),
            ("total", sum),
        ])
        .coded(code))
}

inventory::submit! {
    Template(
        "pareto",
        "ABC / Pareto",
        "Ranks items by value and splits them into A, B and C classes by cumulative share",
        3,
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
    fn ranks_items_and_classes_them_by_the_share_before_them() {
        let data = table(
            &["sku", "sales"],
            &[
                &["k", "10"],
                &["m", "50"],
                &["k", "20"],
                &["z", "5"],
                &["y", "15"],
                &["", "100"],
                &["y", ""],
            ],
        );

        let roles = pairs(&[("item", "sku"), ("value", "sales")]);
        let options = pairs(&[]);
        let found = find("pareto")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .unwrap();

        assert_eq!(texts(&found.table, "sku"), ["m", "k", "y", "z"]);
        assert_eq!(numbers(&found.table, "value"), [50.0, 30.0, 15.0, 5.0]);
        assert_eq!(numbers(&found.table, "share"), [50.0, 30.0, 15.0, 5.0]);
        assert_eq!(
            numbers(&found.table, "cumulative"),
            [50.0, 80.0, 95.0, 100.0]
        );
        assert_eq!(texts(&found.table, "class"), ["A", "A", "B", "C"]);
        assert_eq!(found.summary, "2 of 4 items (50%) make 80% of sales.");
        assert!(found.note.is_empty());
    }

    #[test]
    fn refuses_limits_out_of_order() {
        let data = table(&["sku", "sales"], &[&["k", "10"]]);
        let roles = pairs(&[("item", "sku"), ("value", "sales")]);
        let options = pairs(&[("a", "90"), ("b", "60")]);

        assert!(find("pareto")
            .unwrap()
            .run(&ask(&data, &roles, &options))
            .is_err());
    }
}
