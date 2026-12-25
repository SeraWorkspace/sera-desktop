mod allowed;
mod expression;
mod fresh;
mod kind;
mod nulls;
mod range;
mod rows;
mod suggest;
mod unique;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    pool,
    store::{Column, Table},
};

pub use suggest::suggest;

pub const ROWS: usize = 1_000;
pub const FILE: &str = "contract.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Clause {
    pub rule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub params: Map<String, Value>,
}

impl Clause {
    pub fn new(rule: &str, column: Option<&str>, params: Value) -> Self {
        Self {
            rule: rule.into(),
            column: column.map(Into::into),
            params: match params {
                Value::Object(map) => map,
                _ => Map::new(),
            },
        }
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        self.params.get(name).and_then(Value::as_f64)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.params.get(name).and_then(Value::as_str)
    }

    pub fn column<'a>(&self, table: &'a Table) -> Result<&'a Column, String> {
        let name = self.column.as_deref().ok_or("this rule needs a column")?;
        table
            .column(name)
            .ok_or_else(|| format!("no column named {name}"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Contract {
    #[serde(default)]
    pub clauses: Vec<Clause>,
}

impl Contract {
    pub fn read(text: &str) -> Result<Self, String> {
        let contract: Contract = serde_json::from_str(text).map_err(|e| e.to_string())?;

        match contract.clauses.iter().find(|c| find(&c.rule).is_none()) {
            Some(unknown) => Err(format!("no rule named {}", unknown.rule)),
            None => Ok(contract),
        }
    }

    pub fn write(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Finding {
    pub failing: usize,
    pub rows: Vec<u32>,
    pub measured: Value,
    pub message: String,
}

impl Finding {
    pub fn rows(rows: impl Iterator<Item = usize>, message: impl FnOnce(usize) -> String) -> Self {
        let mut failing = 0;
        let mut kept = Vec::new();

        rows.for_each(|row| {
            failing += 1;
            if kept.len() < ROWS {
                kept.push(row as u32);
            }
        });

        Self {
            failing,
            message: message(failing),
            rows: kept,
            measured: Value::Null,
        }
    }

    pub fn measured(mut self, measured: Value) -> Self {
        self.measured = measured;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outcome {
    pub clause: Clause,
    pub title: String,
    pub passed: bool,
    pub failing: usize,
    pub rows: Vec<u32>,
    pub measured: Value,
    pub message: String,
}

pub struct Context {
    pub now: f64,
}

pub type Check = fn(&Table, &Clause, &Context) -> Result<Finding, String>;

pub struct Rule(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Check,
);

impl Rule {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn scope(&self) -> &'static str {
        self.2
    }

    pub fn check(
        &self,
        table: &Table,
        clause: &Clause,
        context: &Context,
    ) -> Result<Finding, String> {
        (self.3)(table, clause, context)
    }
}

inventory::collect!(Rule);

pub fn all() -> Vec<&'static Rule> {
    let mut all: Vec<_> = inventory::iter::<Rule>.into_iter().collect();
    all.sort_by_key(|rule| rule.id());
    all
}

pub fn find(id: &str) -> Option<&'static Rule> {
    inventory::iter::<Rule>
        .into_iter()
        .find(|rule| rule.id() == id)
}

pub fn check(table: &Table, contract: &Contract, context: &Context) -> Vec<Outcome> {
    pool::map(&contract.clauses, |clause| {
        let rule = find(&clause.rule);

        let found = rule
            .ok_or_else(|| format!("no rule named {}", clause.rule))
            .and_then(|rule| rule.check(table, clause, context));

        match found {
            Ok(finding) => Outcome {
                clause: clause.clone(),
                title: rule.map_or("", Rule::title).into(),
                passed: finding.failing == 0,
                failing: finding.failing,
                rows: finding.rows,
                measured: finding.measured,
                message: finding.message,
            },
            Err(message) => Outcome {
                clause: clause.clone(),
                title: rule.map_or("", Rule::title).into(),
                passed: false,
                failing: 0,
                rows: Vec::new(),
                measured: Value::Null,
                message,
            },
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;
    use serde_json::json;

    pub(super) fn table(names: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    pub(super) fn run(table: &Table, clause: Clause) -> Outcome {
        check(
            table,
            &Contract {
                clauses: vec![clause],
            },
            &Context { now: 0.0 },
        )
        .remove(0)
    }

    #[test]
    fn every_rule_is_listed_with_a_title_and_a_scope() {
        let ids: Vec<_> = all().iter().map(|r| r.id()).collect();

        assert_eq!(
            ids,
            [
                "allowed",
                "expression",
                "fresh",
                "kind",
                "nulls",
                "range",
                "rows",
                "unique"
            ]
        );

        assert!(all()
            .iter()
            .all(|r| !r.title().is_empty() && ["column", "table"].contains(&r.scope())));
    }

    #[test]
    fn reads_and_writes_readable_json_and_refuses_unknown_rules() {
        let contract = Contract {
            clauses: vec![Clause::new("range", Some("n"), json!({ "min": 0 }))],
        };

        let text = contract.write();
        assert!(text.contains("\"rule\": \"range\""));
        assert_eq!(Contract::read(&text).unwrap(), contract);

        assert!(Contract::read(r#"{"clauses":[{"rule":"nope"}]}"#)
            .unwrap_err()
            .contains("nope"));
    }

    #[test]
    fn reports_a_missing_column_as_a_failure() {
        let data = table(&["a"], &[&["1"]]);
        let outcome = run(&data, Clause::new("range", Some("b"), json!({ "min": 0 })));
        assert!(!outcome.passed);
        assert_eq!(outcome.message, "no column named b");
    }
}
