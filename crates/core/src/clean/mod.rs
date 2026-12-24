mod cluster;
mod fill;
mod formulas;
mod outliers;
mod reshape;

use serde_json::{Map, Value};

use crate::{
    formula::Language,
    store::{Column, Table},
};

pub use cluster::{clusters, fingerprint, Cluster};
pub use outliers::{bounds, quantile};

pub struct Step<'a> {
    pub column: &'a str,
    pub options: Map<String, Value>,
    pub targets: &'a [String],
}

pub enum Change {
    Columns(Vec<(String, Column)>),
    Table(Table),
}

pub type Express = fn(&Step) -> Result<Vec<(String, String)>, String>;

pub type Run = fn(&Table, &Step) -> Result<Change, String>;

pub type Write = fn(&Step, Language) -> Vec<String>;

pub enum Way {
    Formula(Express),
    Custom(Run, Write),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Any,
    Text,
    Numeric,
    Table,
}

pub struct Cleaner(pub &'static str, pub &'static str, pub Fit, pub Way);

inventory::collect!(Cleaner);

impl Fit {
    pub fn label(self) -> &'static str {
        match self {
            Fit::Any => "any",
            Fit::Text => "text",
            Fit::Numeric => "numeric",
            Fit::Table => "table",
        }
    }
}

impl Cleaner {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn fit(&self) -> Fit {
        self.2
    }

    pub fn expressions(&self, step: &Step) -> Option<Result<Vec<(String, String)>, String>> {
        match &self.3 {
            Way::Formula(express) => Some(express(step)),
            Way::Custom(..) => None,
        }
    }

    pub fn lines(&self, step: &Step, language: Language) -> Option<Vec<String>> {
        match &self.3 {
            Way::Formula(_) => None,
            Way::Custom(_, write) => Some(write(step, language)),
        }
    }

    pub fn run(&self, table: &Table, step: &Step) -> Result<Change, String> {
        match &self.3 {
            Way::Formula(express) => express(step)?
                .into_iter()
                .map(|(name, text)| {
                    let formula =
                        crate::formula::Formula::parse(&text).map_err(|f| f.to_string())?;
                    let column = formula.column(table).map_err(|f| f.to_string())?;
                    Ok((name, column))
                })
                .collect::<Result<Vec<_>, String>>()
                .map(Change::Columns),
            Way::Custom(run, _) => run(table, step),
        }
    }
}

pub fn all() -> impl Iterator<Item = &'static Cleaner> {
    inventory::iter::<Cleaner>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Cleaner> {
    all().find(|cleaner| cleaner.id() == id)
}

impl<'a> Step<'a> {
    pub fn read(column: &'a str, options: &str, targets: &'a [String]) -> Result<Self, String> {
        let options = match options.trim() {
            "" => Map::new(),
            text => serde_json::from_str::<Map<String, Value>>(text)
                .map_err(|_| "the options of this step cannot be read".to_owned())?,
        };
        Ok(Step {
            column,
            options,
            targets,
        })
    }

    pub fn text(&self, key: &str, fallback: &str) -> String {
        self.options
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or(fallback)
            .to_owned()
    }

    pub fn number(&self, key: &str, fallback: f64) -> f64 {
        self.options
            .get(key)
            .and_then(Value::as_f64)
            .unwrap_or(fallback)
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        self.options
            .get(key)
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn pairs(&self, key: &str) -> Vec<(String, String)> {
        self.options
            .get(key)
            .and_then(Value::as_array)
            .map(|pairs| {
                pairs
                    .iter()
                    .filter_map(|pair| {
                        let pair = pair.as_array()?;
                        let text = |v: &Value| match v {
                            Value::String(s) => Some(s.clone()),
                            Value::Number(n) => Some(n.to_string()),
                            _ => None,
                        };
                        Some((text(pair.first()?)?, text(pair.get(1)?)?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn reference(&self) -> String {
        reference(self.column)
    }

    pub fn source<'t>(&self, table: &'t Table) -> Result<&'t Column, String> {
        table
            .column(self.column)
            .ok_or_else(|| format!("no column named {}", self.column))
    }
}

pub fn reference(name: &str) -> String {
    let safe = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !["and", "or", "not", "true", "false", "null"]
            .contains(&name.to_ascii_lowercase().as_str());
    match safe {
        true => name.to_owned(),
        false => format!("[{name}]"),
    }
}

pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        process::{self, Process},
        store::{Cell, Kind, TableBuilder},
    };

    fn messy() -> Table {
        let mut builder = TableBuilder::new(["region", "city", "amount", "day", "jan", "feb"]);
        [
            ["North", "Paris", "1 234,56 €", "31/01/2025", "10", "12"],
            ["", "paris ", "12,5 %", "01/02/2025", "11", "900"],
            ["", "PARIS", "(1 200,00)", "15/02/2025", "9", "13"],
            ["South", "Lyon - 69002", "", "", "12", "14"],
            ["", "Lyon", "7", "28/02/2025", "10", "15"],
        ]
        .iter()
        .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn step(operator: &str, column: &str, options: &str, targets: &[&str]) -> Process {
        Process {
            action: "clean".into(),
            enabled: true,
            column: column.into(),
            operator: operator.into(),
            value: options.into(),
            targets: targets.iter().map(|t| t.to_string()).collect(),
            ..Process::default()
        }
    }

    fn cleaned(steps: &[Process]) -> process::Derived {
        process::derive(&messy(), steps)
    }

    #[test]
    fn row_cleaners_rewrite_a_column_and_count_what_changed() {
        let derived = cleaned(&[
            step("parse_numbers", "amount", r#"{"locale":"fr"}"#, &[]),
            step("parse_dates", "day", r#"{"format":"%d/%m/%Y"}"#, &[]),
            step(
                "normalize_text",
                "city",
                r#"{"options":"spaces title"}"#,
                &[],
            ),
        ]);
        assert!(derived.faults.is_empty(), "{:?}", derived.faults);
        let table = derived.table.unwrap();
        let amount = table.column("amount").unwrap();
        assert_eq!(amount.kind(), Kind::Numeric);
        assert_eq!(amount.numbers().unwrap()[..3], [1234.56, 0.125, -1200.0]);
        assert_eq!(table.column("day").unwrap().kind(), Kind::Date);
        assert_eq!(table.column("city").unwrap().cell(2), Cell::Text("Paris"));
        assert_eq!(derived.effects[0].cells, 4);
        assert_eq!(
            derived.effects[0].examples[0],
            ("1 234,56 €".into(), "1234.56".into())
        );
        assert_eq!(derived.effects[2].cells, 2);
    }

    #[test]
    fn fill_split_map_and_patterns() {
        let derived = cleaned(&[
            step("fill_down", "region", "", &[]),
            step(
                "split",
                "city",
                r#"{"separator":"-","parts":2,"names":["town","code"]}"#,
                &[],
            ),
            step(
                "map_values",
                "town",
                r#"{"pairs":[["paris","Paris"],["PARIS","Paris"],["Lyon","Lyon"]]}"#,
                &[],
            ),
            step(
                "replace_pattern",
                "city",
                r#"{"pattern":"\\s*-\\s*\\d+","with":""}"#,
                &[],
            ),
        ]);
        assert!(derived.faults.is_empty(), "{:?}", derived.faults);
        let table = derived.table.unwrap();
        let text = |column: &str, row: usize| table.column(column).unwrap().cell(row).to_string();
        assert_eq!(
            (0..5).map(|r| text("region", r)).collect::<Vec<_>>(),
            ["North", "North", "North", "South", "South"]
        );
        assert_eq!(
            (text("town", 3), text("code", 3)),
            ("Lyon".into(), "69002".into())
        );
        assert_eq!(text("town", 2), "Paris");
        assert_eq!(text("city", 3), "Lyon");
        assert_eq!(derived.effects[0].cells, 3);
        assert_eq!(derived.effects[2].cells, 2);
    }

    #[test]
    fn outliers_are_capped_or_removed_and_wide_columns_become_rows() {
        let capped = cleaned(&[step("cap_outliers", "feb", r#"{"method":"iqr"}"#, &[])]);
        let feb = capped.table.unwrap();
        assert_eq!(feb.column("feb").unwrap().numbers().unwrap()[1], 18.0);
        let removed = cleaned(&[step(
            "remove_outliers",
            "feb",
            r#"{"method":"percentile","low":0,"high":80}"#,
            &[],
        )]);
        assert_eq!(removed.effects[0].rows, (5, 4));
        let long = cleaned(&[step(
            "unpivot",
            "",
            r#"{"name":"month","value":"sales"}"#,
            &["jan", "feb"],
        )]);
        let table = long.table.unwrap();
        assert_eq!(table.shape(), (10, 6));
        assert_eq!(table.names()[4..], ["month", "sales"]);
        assert_eq!(table.column("month").unwrap().cell(5), Cell::Text("feb"));
        assert_eq!(table.column("sales").unwrap().cell(6), Cell::Number(900.0));
        let broken = cleaned(&[
            step("unpivot", "", "", &[]),
            step("teleport", "city", "", &[]),
            step("cap_outliers", "city", "", &[]),
            step("parse_numbers", "amount", "{not json", &[]),
        ]);
        assert_eq!(
            broken.faults.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
    }

    #[test]
    fn similar_spellings_cluster_around_the_most_common_one() {
        let table = messy();
        let found = clusters(table.column("city").unwrap());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "paris");
        assert_eq!(found[0].members.len(), 3);
        assert_eq!(fingerprint(" Évry-Courcouronnes "), "courcouronnes evry");
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.25), Some(1.75));
    }

    #[test]
    fn every_cleaner_is_registered_once() {
        let ids: Vec<&str> = all().map(Cleaner::id).collect();
        assert_eq!(ids.len(), 11);
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
    }
}
