mod churn;
mod cohort;
mod funnel;
mod keys;
#[cfg(test)]
mod pandas;
mod pareto;
mod plugged;
mod rfm;
mod sheet;

use std::{collections::BTreeMap, str::FromStr, sync::RwLock};

use serde::Serialize;
use serde_json::{json, Value};

use crate::{
    insight::Number,
    store::{Column, Kind, Table},
};

pub use keys::{Customers, Moments};
pub use sheet::Sheet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Any,
    Number,
    Date,
}

impl Fit {
    pub fn accepts(self, kind: Kind) -> bool {
        match self {
            Fit::Any => true,
            Fit::Number => kind == Kind::Numeric,
            Fit::Date => kind == Kind::Date,
        }
    }

    pub fn needs(self) -> &'static str {
        match self {
            Fit::Any => "any column",
            Fit::Number => "a number column",
            Fit::Date => "a date column",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Number,
    Grain,
    Steps,
}

pub struct Role(pub &'static str, pub &'static str, pub Fit, pub bool);

impl Role {
    pub fn describe(&self) -> Value {
        json!({
            "id": self.0,
            "title": self.1,
            "fit": self.2,
            "optional": self.3,
        })
    }

    fn check(&self, ask: &Ask<'_>) -> Result<(), String> {
        let Role(id, title, fit, optional) = self;
        let title = title.to_lowercase();
        let named = ask.roles.get(*id).filter(|name| !name.is_empty());

        let Some(name) = named else {
            return match optional {
                true => Ok(()),
                false => Err(format!("choose {} for the {title}", fit.needs())),
            };
        };

        let column = ask.table.column(name).ok_or_else(|| {
            format!(
                "no column named `{name}` for the {title}: the columns are {}",
                ask.table.names().join(", ")
            )
        })?;

        match fit.accepts(column.kind()) {
            true => Ok(()),
            false => Err(format!(
                "`{name}` cannot be the {title} column: it is {}, choose {} or change its type",
                column.kind().label(),
                fit.needs()
            )),
        }
    }
}

pub struct Setting(
    pub &'static str,
    pub &'static str,
    pub Field,
    pub &'static str,
);

impl Setting {
    pub fn describe(&self) -> Value {
        json!({
            "id": self.0,
            "title": self.1,
            "field": self.2,
            "default": self.3,
        })
    }

    fn check(&self, ask: &Ask<'_>) -> Result<(), String> {
        let Setting(id, title, field, default) = self;
        let text = ask.text(id);
        let number = || text.parse::<f64>().is_ok_and(f64::is_finite);

        match *field != Field::Number || text.is_empty() || number() {
            true => Ok(()),
            false => Err(format!(
                "{title} must be a number, not `{text}`: {default} is the usual value"
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Picture {
    pub family: String,
    pub variant: String,
    pub title: String,
    pub kwargs: Value,
}

impl Picture {
    pub fn new(family: &str, variant: &str, title: &str, kwargs: Value) -> Self {
        Self {
            family: family.into(),
            variant: variant.into(),
            title: title.into(),
            kwargs,
        }
    }
}

pub struct Analysis {
    pub table: Table,
    pub picture: Picture,
    pub summary: String,
    pub note: String,
    pub numbers: Vec<Number>,
    pub code: String,
}

impl Analysis {
    pub fn new(table: Table, picture: Picture) -> Self {
        Self {
            table,
            picture,
            summary: String::new(),
            note: String::new(),
            numbers: Vec::new(),
            code: String::new(),
        }
    }

    pub fn says(mut self, summary: String) -> Self {
        self.summary = summary;
        self
    }

    pub fn notes(mut self, trimmed: bool, note: String) -> Self {
        self.note = match trimmed {
            true => note,
            false => String::new(),
        };

        self
    }

    pub fn counts(mut self, numbers: &[(&str, f64)]) -> Self {
        self.numbers = numbers
            .iter()
            .map(|(name, value)| Number {
                name: name.to_string(),
                value: *value,
            })
            .collect();

        self
    }

    pub fn coded(mut self, code: String) -> Self {
        self.code = code;
        self
    }
}

pub struct Ask<'a> {
    pub table: &'a Table,
    pub roles: &'a BTreeMap<String, String>,
    pub options: &'a BTreeMap<String, String>,
}

impl<'a> Ask<'a> {
    pub fn optional(&self, role: &str) -> Option<(&'a str, &'a Column)> {
        let name = self.roles.get(role).filter(|name| !name.is_empty())?;
        let column = self.table.column(name)?;
        let named = self.table.names().iter().find(|n| *n == name)?;

        Some((named.as_str(), column))
    }

    pub fn column(&self, role: &str) -> Result<(&'a str, &'a Column), String> {
        match self.roles.get(role).filter(|name| !name.is_empty()) {
            None => Err(format!("choose a column for {role}")),
            Some(name) => self
                .optional(role)
                .ok_or_else(|| format!("no column named {name}")),
        }
    }

    pub fn text(&self, id: &str) -> &'a str {
        self.options.get(id).map_or("", |value| value.trim())
    }

    pub fn option<T: FromStr>(&self, id: &str, fallback: T) -> T {
        self.text(id).parse().unwrap_or(fallback)
    }
}

pub type Run = fn(&Ask<'_>) -> Result<Analysis, String>;

pub trait Analyse: Sync + Send {
    fn id(&self) -> &str;
    fn title(&self) -> &str;
    fn description(&self) -> &str;
    fn order(&self) -> u8;
    fn roles(&self) -> &[Role];
    fn settings(&self) -> &[Setting];
    fn run(&self, ask: &Ask<'_>) -> Result<Analysis, String>;
}

pub struct Template(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub u8,
    pub &'static [Role],
    pub &'static [Setting],
    pub Run,
);

impl Analyse for Template {
    fn id(&self) -> &str {
        self.0
    }

    fn title(&self) -> &str {
        self.1
    }

    fn description(&self) -> &str {
        self.2
    }

    fn order(&self) -> u8 {
        self.3
    }

    fn roles(&self) -> &[Role] {
        self.4
    }

    fn settings(&self) -> &[Setting] {
        self.5
    }

    fn run(&self, ask: &Ask<'_>) -> Result<Analysis, String> {
        (self.6)(ask)
    }
}

inventory::collect!(Template);

static INSTALLED: RwLock<Vec<&'static dyn Analyse>> = RwLock::new(Vec::new());

pub fn install(template: Box<dyn Analyse>) {
    let leaked: &'static dyn Analyse = Box::leak(template);
    let mut installed = INSTALLED.write().unwrap_or_else(|e| e.into_inner());

    installed.retain(|t| t.id() != leaked.id());
    installed.push(leaked);
}

pub fn uninstall(id: &str) {
    INSTALLED
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|t| t.id() != id);
}

pub fn all() -> Vec<&'static dyn Analyse> {
    let mut all: Vec<&'static dyn Analyse> = inventory::iter::<Template>
        .into_iter()
        .map(|t| t as &'static dyn Analyse)
        .collect();

    all.sort_by_key(|t| t.order());
    all.extend(plugged::plugged());

    all.extend(
        INSTALLED
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );

    all
}

pub fn find(id: &str) -> Option<&'static dyn Analyse> {
    all().into_iter().find(|t| t.id() == id)
}

pub fn describe(template: &dyn Analyse) -> Value {
    json!({
        "id": template.id(),
        "title": template.title(),
        "description": template.description(),
        "roles": template.roles().iter().map(Role::describe).collect::<Vec<_>>(),
        "settings": template.settings().iter().map(Setting::describe).collect::<Vec<_>>(),
    })
}

pub fn run(template: &dyn Analyse, ask: &Ask<'_>) -> Result<Analysis, String> {
    template.roles().iter().try_for_each(|r| r.check(ask))?;
    template.settings().iter().try_for_each(|s| s.check(ask))?;

    template.run(ask)
}

pub fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::store::TableBuilder;

    pub fn table(names: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.iter().for_each(|row| builder.push_row(row.iter()));
        builder.finish()
    }

    pub fn ask<'a>(
        table: &'a Table,
        roles: &'a BTreeMap<String, String>,
        options: &'a BTreeMap<String, String>,
    ) -> Ask<'a> {
        Ask {
            table,
            roles,
            options,
        }
    }

    pub fn pairs(items: &[(&str, &str)]) -> BTreeMap<String, String> {
        items
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    pub fn numbers(table: &Table, name: &str) -> Vec<f64> {
        let column = table.column(name).unwrap();

        (0..column.len())
            .map(|row| column.cell(row).to_string().parse().unwrap_or(f64::NAN))
            .collect()
    }

    pub fn texts(table: &Table, name: &str) -> Vec<String> {
        let column = table.column(name).unwrap();

        (0..column.len())
            .map(|row| column.cell(row).to_string())
            .collect()
    }

    #[test]
    fn every_template_is_listed_once_in_order() {
        let ids: Vec<_> = all().iter().map(|t| t.id().to_owned()).collect();

        assert_eq!(ids, ["funnel", "cohort", "rfm", "pareto", "churn"]);

        assert!(all()
            .iter()
            .all(|t| !t.title().is_empty() && !t.description().is_empty()));

        assert!(all().iter().all(|t| !t.roles().is_empty()));
    }

    #[test]
    fn refuses_a_column_of_the_wrong_kind() {
        let data = table(&["who", "when"], &[&["a", "x"], &["b", "y"]]);
        let roles = pairs(&[("customer", "who"), ("date", "when"), ("amount", "who")]);
        let options = BTreeMap::new();
        let found = run(find("rfm").unwrap(), &ask(&data, &roles, &options));

        assert_eq!(
            found.err().unwrap(),
            "`when` cannot be the order date column: it is categorical, \
             choose a date column or change its type"
        );
    }

    #[test]
    fn names_what_is_missing_or_unreadable() {
        let data = table(&["sku", "sales"], &[&["a", "5"], &["b", "3"]]);

        let refused = |roles: &[(&str, &str)], options: &[(&str, &str)]| {
            let (roles, options) = (pairs(roles), pairs(options));

            run(find("pareto").unwrap(), &ask(&data, &roles, &options))
                .err()
                .unwrap()
        };

        assert_eq!(
            refused(&[("item", "sku")], &[]),
            "choose a number column for the value"
        );

        assert_eq!(
            refused(&[("item", "sku"), ("value", "gone")], &[]),
            "no column named `gone` for the value: the columns are sku, sales"
        );

        assert_eq!(
            refused(&[("item", "sku"), ("value", "sales")], &[("a", "most")]),
            "Class A up to (%) must be a number, not `most`: 80 is the usual value"
        );
    }
}
