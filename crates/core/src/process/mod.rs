mod action;
mod calculate;
mod condition;
mod derive;
mod operator;
mod order;
mod period;
mod selection;

use crate::store::Table;

pub use action::{all as actions, find as action, Action, Form};
pub use calculate::{
    name as calculated, order as calculation_order, partition as calculation_partition,
    span as calculated_span,
};
pub use derive::{derive, derives, Derived, Effect, CLEAN, FORMULA};
pub use operator::{all as operators, find as operator, Needle, Operator};
pub use period::{today, Period, Window};
pub use selection::Selection;

pub(crate) use condition::evaluate;
pub(crate) use order::sort;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Process {
    pub action: String,
    pub enabled: bool,
    pub column: String,
    pub operator: String,
    pub value: String,
    pub targets: Vec<String>,
    pub rows: Vec<usize>,
}

#[derive(Default)]
pub struct Outcome {
    pub table: Option<Table>,
    pub origin: Option<Vec<u32>>,
    pub faults: Vec<(usize, String)>,
    pub effects: Vec<Effect>,
    pub columns: Option<Vec<String>>,
}

fn prepare(table: &Table, processes: &[Process], selection: &mut Selection) {
    let conditions: Vec<&Process> = processes
        .iter()
        .filter(|p| p.enabled)
        .filter(|p| action(&p.action).is_some_and(|a| a.form() == Form::Condition))
        .collect();
    if conditions.len() < 2 {
        return;
    }
    let shared: &Selection = selection;
    let masks = crate::pool::map(&conditions, |process| {
        action::matches(table, process, shared)
            .ok()
            .map(|hits| (action::condition(process), hits))
    });
    selection.prepared.extend(masks.into_iter().flatten());
}

pub fn apply(source: &Table, processes: &[Process]) -> Outcome {
    let Derived {
        table: derived,
        mut faults,
        effects,
    } = derive::derive(source, processes);
    let mut outcome = select(derived.as_ref().unwrap_or(source), processes);
    faults.append(&mut outcome.faults);
    faults.sort_by_key(|(index, _)| *index);
    outcome.faults = faults;
    outcome.effects = effects;
    outcome.columns = derived.as_ref().map(|table| table.names().to_vec());
    if outcome.table.is_none() {
        outcome.table = derived;
    }
    outcome
}

fn select(table: &Table, processes: &[Process]) -> Outcome {
    let mut selection = Selection::all(table);
    prepare(table, processes, &mut selection);
    let faults = processes
        .iter()
        .enumerate()
        .filter(|(_, process)| process.enabled)
        .filter_map(|(index, process)| {
            action(&process.action)
                .ok_or_else(|| format!("no action named {}", process.action))
                .and_then(|action| action.run(table, process, &mut selection))
                .err()
                .map(|fault| (index, fault))
        })
        .collect();
    if selection.is_everything() {
        return Outcome {
            faults,
            ..Outcome::default()
        };
    }
    let mut origin = selection.kept_rows();
    if let Some(rows) = origin.as_mut().filter(|_| !selection.order.is_empty()) {
        order::sort(table, rows, &selection.order);
    }
    let view = table
        .select(origin.as_deref(), &selection.kept_columns())
        .cast(&selection.casts());
    let view = match selection.derived.is_empty() {
        true => view,
        false => {
            let every: Vec<u32>;
            let rows = match origin.as_deref() {
                Some(rows) => rows,
                None => {
                    every = (0..table.shape().0 as u32).collect();
                    &every
                }
            };
            calculate::extend(table, view, rows, &selection.derived)
        }
    };
    Outcome {
        table: Some(view),
        origin,
        faults,
        ..Outcome::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table() -> Table {
        let mut builder = TableBuilder::new(["species", "length", "width"]);
        [
            ["aurora", "4.8", "3.1"],
            ["boreal", "6.2", "2.9"],
            ["aurora", "5.4", ""],
            ["cirrus", "7.0", "3.3"],
        ]
        .iter()
        .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn step(action: &str) -> Process {
        Process {
            action: action.into(),
            enabled: true,
            ..Process::default()
        }
    }

    fn condition(action: &str, column: &str, operator: &str, value: &str) -> Process {
        Process {
            column: column.into(),
            operator: operator.into(),
            value: value.into(),
            ..step(action)
        }
    }

    fn rows(action: &str, rows: &[usize]) -> Process {
        Process {
            rows: rows.to_vec(),
            ..step(action)
        }
    }

    fn columns(action: &str, names: &[&str]) -> Process {
        Process {
            targets: names.iter().map(|n| n.to_string()).collect(),
            ..step(action)
        }
    }

    #[test]
    fn independent_conditions_prepared_together_match_the_plain_order() {
        let mut builder = TableBuilder::new(["n", "region"]);
        (0..5_000).for_each(|i| builder.push_row([i.to_string(), ["a", "b"][i % 2].to_owned()]));
        let table = builder.finish();
        let steps = [
            condition("keep_where", "n", "ge", "100"),
            condition("drop_where", "n", "gt", "4000"),
            condition("keep_where", "region", "eq", "a"),
            condition("keep_where", "missing", "eq", "a"),
        ];
        let outcome = apply(&table, &steps);
        let expected: Vec<u32> = (100..=4000).filter(|i| i % 2 == 0).collect();
        assert_eq!(outcome.origin, Some(expected));
        assert_eq!(outcome.faults, [(3, "no column named missing".to_owned())]);
        let mut selection = Selection::all(&table);
        prepare(&table, &steps, &mut selection);
        assert_eq!(selection.prepared.len(), 3);
    }

    #[test]
    fn nothing_enabled_keeps_the_source_untouched() {
        let mut off = condition("keep_where", "length", "gt", "5");
        off.enabled = false;
        let outcome = apply(&table(), &[off]);
        assert!(outcome.table.is_none() && outcome.origin.is_none() && outcome.faults.is_empty());
    }

    #[test]
    fn steps_run_in_order_and_forced_rows_come_back() {
        let outcome = apply(
            &table(),
            &[
                condition("keep_where", "length", "ge", "5"),
                condition("drop_where", "species", "eq", "CIRRUS"),
                rows("show_rows", &[0]),
                columns("hide_columns", &["width"]),
            ],
        );
        let view = outcome.table.unwrap();
        assert_eq!(outcome.origin, Some(vec![0, 1, 2]));
        assert_eq!(view.names(), ["species", "length"]);
        assert_eq!(
            view.column("length").unwrap().numbers(),
            Some(&[4.8, 6.2, 5.4][..])
        );
        assert_eq!(
            view.column("species")
                .unwrap()
                .dictionary()
                .map(|d| d.len()),
            Some(2)
        );
    }

    #[test]
    fn column_steps_hide_force_and_restrict() {
        let only = apply(&table(), &[columns("only_columns", &["width", "species"])]);
        assert_eq!(only.table.unwrap().names(), ["species", "width"]);
        let forced = apply(
            &table(),
            &[
                columns("hide_columns", &["width", "length"]),
                columns("show_columns", &["width"]),
            ],
        );
        assert_eq!(forced.table.unwrap().names(), ["species", "width"]);
        assert!(forced.origin.is_none());
    }

    #[test]
    fn column_types_can_be_forced_and_conditions_follow_the_source() {
        let kind = |column: &str, value: &str| Process {
            column: column.into(),
            value: value.into(),
            ..step("set_kind")
        };
        let outcome = apply(
            &table(),
            &[
                kind("length", "categorical"),
                kind("species", "numeric"),
                columns("hide_columns", &["width"]),
            ],
        );
        let view = outcome.table.unwrap();
        assert_eq!(view.kind("length"), Some(crate::store::Kind::Categorical));
        assert_eq!(view.kind("species"), Some(crate::store::Kind::Empty));
        assert!(outcome.origin.is_none() && outcome.faults.is_empty());
        let wrong = apply(&table(), &[kind("length", "colour")]);
        assert_eq!(wrong.faults.len(), 1);
    }

    #[test]
    fn sorting_reorders_the_kept_rows_and_keeps_their_origin() {
        let sort = |column: &str, value: &str| Process {
            column: column.into(),
            value: value.into(),
            ..step("sort_rows")
        };
        let outcome = apply(&table(), &[sort("length", "desc")]);
        assert_eq!(outcome.origin, Some(vec![3, 1, 2, 0]));
        let filtered = apply(
            &table(),
            &[
                condition("drop_where", "species", "eq", "boreal"),
                sort("width", "asc"),
            ],
        );
        assert_eq!(filtered.origin, Some(vec![0, 3, 2]));
        assert_eq!(apply(&table(), &[sort("length", "up")]).faults.len(), 1);
    }

    #[test]
    fn calculated_columns_follow_the_kept_rows() {
        let running = Process {
            column: "length".into(),
            operator: "running_total".into(),
            ..step("calculate")
        };
        let outcome = apply(
            &table(),
            &[
                condition("drop_where", "species", "eq", "boreal"),
                running.clone(),
            ],
        );
        let view = outcome.table.unwrap();
        assert_eq!(
            view.names(),
            ["species", "length", "width", "length_running_total"]
        );
        assert_eq!(
            view.column("length_running_total").unwrap().numbers(),
            Some(&[4.8, 4.8 + 5.4, 4.8 + 5.4 + 7.0][..])
        );
        let whole = apply(&table(), std::slice::from_ref(&running));
        assert!(whole.origin.is_none());
        assert_eq!(whole.table.unwrap().shape(), (4, 4));
        let wrong = Process {
            column: "species".into(),
            ..running
        };
        assert_eq!(apply(&table(), &[wrong]).faults.len(), 1);
    }

    #[test]
    fn formula_columns_come_first_and_later_steps_use_them() {
        let formula = |name: &str, value: &str| Process {
            column: name.into(),
            value: value.into(),
            ..step("formula")
        };
        let sort = Process {
            column: "area".into(),
            value: "desc".into(),
            ..step("sort_rows")
        };
        let outcome = apply(
            &table(),
            &[
                condition("keep_where", "area", "gt", "15"),
                formula("area", "length * width"),
                formula("species", "upper(species)"),
                sort,
            ],
        );
        let view = outcome.table.unwrap();
        assert_eq!(view.names(), ["species", "length", "width", "area"]);
        assert_eq!(outcome.origin, Some(vec![3, 1]));
        assert_eq!(
            view.column("species").unwrap().cell(0),
            crate::store::Cell::Text("CIRRUS")
        );
        let whole = apply(&table(), &[formula("ratio", "length / width")]);
        assert!(whole.origin.is_none() && whole.faults.is_empty());
        assert_eq!(whole.table.unwrap().shape(), (4, 4));
        let broken = apply(
            &table(),
            &[
                formula("x", "length +"),
                formula("", "1"),
                formula("y", "nothing * 2"),
            ],
        );
        assert_eq!(
            broken.faults.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert!(broken.table.is_none());
        let named = apply(&table(), &[formula("area", "1"), formula("length", "2")]);
        assert_eq!(
            named.columns.unwrap(),
            ["species", "length", "width", "area"]
        );
    }

    #[test]
    fn broken_steps_are_reported_and_skipped() {
        let outcome = apply(
            &table(),
            &[
                condition("keep_where", "missing", "eq", "x"),
                step("teleport"),
                rows("hide_rows", &[1, 9]),
                rows("hide_rows", &[3]),
            ],
        );
        assert_eq!(
            outcome.faults.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert_eq!(outcome.origin, Some(vec![0, 1, 2]));
    }

    #[test]
    fn every_action_is_registered_once() {
        let ids: Vec<_> = actions().map(Action::id).collect();
        assert_eq!(ids.len(), 12);
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|x| *x == id).count() == 1));
    }
}
