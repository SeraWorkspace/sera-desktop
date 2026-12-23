use rhai::{Dynamic, Engine, Map as Record};
use serde_json::{json, Map, Value};

use super::manifest::Doc;
use super::Problem;
use crate::script::{Shared, Verb};

pub type Check = fn(&Setting, &Value) -> Result<Value, String>;

pub struct Kind(pub &'static str, pub &'static str, pub Check);

impl Kind {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn description(&self) -> &'static str {
        self.1
    }

    pub fn check(&self, setting: &Setting, value: &Value) -> Result<Value, String> {
        (self.2)(setting, value)
    }
}

inventory::collect!(Kind);

pub fn kinds() -> impl Iterator<Item = &'static Kind> {
    inventory::iter::<Kind>.into_iter()
}

pub fn kind(name: &str) -> Option<&'static Kind> {
    kinds().find(|k| k.name() == name)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setting {
    pub key: String,
    pub title: String,
    pub description: String,
    pub kind: String,
    pub default: Value,
    pub options: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

fn number(setting: &Setting, value: &Value) -> Result<Value, String> {
    let given = match value {
        Value::Null => setting
            .min
            .unwrap_or_else(|| setting.max.map_or(0.0, |max| max.min(0.0))),
        value => value
            .as_f64()
            .ok_or_else(|| format!("{value} is not a number"))?,
    };
    match (setting.min, setting.max) {
        (Some(min), _) if given < min => Err(format!("{given} is below the minimum {min}")),
        (_, Some(max)) if given > max => Err(format!("{given} is above the maximum {max}")),
        _ => Ok(json!(given)),
    }
}

fn boolean(_: &Setting, value: &Value) -> Result<Value, String> {
    match value {
        Value::Null => Ok(json!(false)),
        Value::Bool(_) => Ok(value.clone()),
        other => Err(format!("{other} is not true or false")),
    }
}

fn text(_: &Setting, value: &Value) -> Result<Value, String> {
    match value {
        Value::Null => Ok(json!("")),
        Value::String(_) => Ok(value.clone()),
        other => Err(format!("{other} is not text")),
    }
}

fn choice(setting: &Setting, value: &Value) -> Result<Value, String> {
    if setting.options.is_empty() {
        return Err("an enum setting needs options".into());
    }
    match value {
        Value::Null => Ok(json!(setting.options[0])),
        Value::String(picked) if setting.options.contains(picked) => Ok(value.clone()),
        other => Err(format!(
            "{other} is not one of {}",
            setting.options.join(", ")
        )),
    }
}

fn color(_: &Setting, value: &Value) -> Result<Value, String> {
    let hex = |text: &str| {
        text.strip_prefix('#').is_some_and(|digits| {
            matches!(digits.len(), 3 | 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
        })
    };
    match value {
        Value::Null => Ok(json!("#000000")),
        Value::String(text) if hex(text) => Ok(json!(text.to_ascii_lowercase())),
        other => Err(format!("{other} is not a color like #3366ff")),
    }
}

inventory::submit! { Kind("number", "A number, with optional min and max", number) }
inventory::submit! { Kind("bool", "A switch, true or false", boolean) }
inventory::submit! { Kind("text", "A line of text", text) }
inventory::submit! { Kind("enum", "One of a list of options", choice) }
inventory::submit! { Kind("color", "A color written #rrggbb", color) }

impl Setting {
    pub(super) fn parse(doc: &Doc, pointer: &str) -> Result<Self, Problem> {
        let key = doc.text(&format!("{pointer}/key"));
        if key.is_empty() || !key.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(doc.problem(
                &format!("{pointer}/key"),
                format!("`{key}` is not a setting key, use letters, digits and _"),
            ));
        }
        let kind = doc.text(&format!("{pointer}/type"));
        if self::kind(&kind).is_none() {
            let mut known: Vec<_> = kinds().map(Kind::name).collect();
            known.sort();
            return Err(doc.problem(
                &format!("{pointer}/type"),
                format!("no setting type named `{kind}`, use {}", known.join(", ")),
            ));
        }
        let mut setting = Self {
            title: Some(doc.text(&format!("{pointer}/title")))
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| key.clone()),
            description: doc.text(&format!("{pointer}/description")),
            options: doc.texts(&format!("{pointer}/options")),
            min: doc.number(&format!("{pointer}/min")),
            max: doc.number(&format!("{pointer}/max")),
            default: Value::Null,
            key,
            kind,
        };
        let given = doc.value(&format!("{pointer}/default")).clone();
        setting.default = setting
            .check(&given)
            .map_err(|message| doc.problem(&format!("{pointer}/default"), message))?;
        Ok(setting)
    }

    pub fn check(&self, value: &Value) -> Result<Value, String> {
        kind(&self.kind).map_or_else(
            || Err(format!("no setting type named {}", self.kind)),
            |kind| kind.check(self, value),
        )
    }

    pub fn value(&self, given: Option<&Value>) -> Value {
        given
            .and_then(|value| self.check(value).ok())
            .unwrap_or_else(|| self.default.clone())
    }
}

pub fn values(settings: &[Setting], given: &Map<String, Value>) -> Map<String, Value> {
    settings
        .iter()
        .map(|setting| (setting.key.clone(), setting.value(given.get(&setting.key))))
        .collect()
}

pub fn dynamic(value: &Value) -> Dynamic {
    match value {
        Value::Null => Dynamic::UNIT,
        Value::Bool(b) => (*b).into(),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| n.as_f64().unwrap_or(0.0).into(), Dynamic::from),
        Value::String(s) => s.as_str().into(),
        Value::Array(items) => items.iter().map(dynamic).collect::<Vec<_>>().into(),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| (k.as_str().into(), dynamic(v)))
            .collect::<Record>()
            .into(),
    }
}

fn setting(key: &str) -> Dynamic {
    super::current()
        .and_then(|plugin| plugin.values.get(key).map(dynamic))
        .unwrap_or(Dynamic::UNIT)
}

fn register_setting(engine: &mut Engine, _: &Shared) {
    engine.register_fn("setting", setting);
}

inventory::submit! { Verb("setting", "setting(\"key\")", "The value of one of the plugin's settings, inside a plugin", register_setting) }

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(kind: &str) -> Setting {
        Setting {
            key: "k".into(),
            kind: kind.into(),
            options: vec!["a".into(), "b".into()],
            min: Some(1.0),
            max: Some(9.0),
            ..Setting::default()
        }
    }

    #[test]
    fn every_kind_checks_its_values_and_has_a_blank() {
        assert_eq!(setting("number").check(&json!(4)), Ok(json!(4.0)));
        assert!(setting("number").check(&json!(12)).is_err());
        assert_eq!(setting("number").check(&Value::Null), Ok(json!(1.0)));
        assert_eq!(setting("bool").check(&Value::Null), Ok(json!(false)));
        assert!(setting("bool").check(&json!("yes")).is_err());
        assert_eq!(setting("enum").check(&Value::Null), Ok(json!("a")));
        assert!(setting("enum").check(&json!("c")).is_err());
        assert_eq!(
            setting("color").check(&json!("#A0B0C0")),
            Ok(json!("#a0b0c0"))
        );
        assert!(setting("color").check(&json!("blue")).is_err());
        assert_eq!(setting("text").check(&Value::Null), Ok(json!("")));
    }

    #[test]
    fn values_fall_back_to_defaults() {
        let mut number = setting("number");
        number.default = json!(3.0);
        let given: Map<String, Value> = [("k".to_owned(), json!(100))].into_iter().collect();
        assert_eq!(values(&[number], &given)["k"], json!(3.0));
    }

    #[test]
    fn json_becomes_rhai_values() {
        assert_eq!(dynamic(&json!(2)).as_int(), Ok(2));
        assert_eq!(dynamic(&json!("x")).into_string().unwrap(), "x");
        assert!(dynamic(&json!({ "a": [1, true] })).is_map());
    }
}
