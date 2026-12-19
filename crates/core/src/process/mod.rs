mod action;
mod condition;
mod operator;
mod selection;

use crate::store::Table;

pub use action::{all as actions, find as action, Action, Form};
pub use operator::{all as operators, find as operator, Needle, Operator};
pub use selection::Selection;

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
}

pub fn apply(table: &Table, processes: &[Process]) -> Outcome {
    let mut selection = Selection::all(table);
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
    let origin = selection.kept_rows();
    Outcome {
        table: Some(
            table
                .select(origin.as_deref(), &selection.kept_columns())
                .cast(&selection.casts()),
        ),
        origin,
        faults,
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
        assert_eq!(ids.len(), 8);
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|x| *x == id).count() == 1));
    }
}
