use std::borrow::Cow;

use crate::store::{date, Cell, Kind, Precision};

pub const DAY: f64 = 86_400_000.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Value<'a> {
    Null,
    Number(f64),
    Text(Cow<'a, str>),
    Bool(bool),
    Date(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Number,
    Text,
    Bool,
    Date,
    Any,
}

impl Type {
    pub fn label(self) -> &'static str {
        match self {
            Type::Number => "number",
            Type::Text => "text",
            Type::Bool => "true or false",
            Type::Date => "date",
            Type::Any => "any",
        }
    }

    pub fn of(kind: Kind) -> Type {
        match kind {
            Kind::Numeric => Type::Number,
            Kind::Categorical => Type::Text,
            Kind::Date => Type::Date,
            Kind::Empty => Type::Any,
        }
    }

    pub fn common(types: impl IntoIterator<Item = Type>) -> Type {
        let mut known = types.into_iter().filter(|t| *t != Type::Any);
        match known.next() {
            None => Type::Any,
            Some(first) => match known.all(|t| t == first) {
                true => first,
                false => Type::Text,
            },
        }
    }
}

pub fn precision(ms: f64) -> Precision {
    match ms {
        _ if ms.rem_euclid(DAY) == 0.0 => Precision::Day,
        _ if ms.rem_euclid(60_000.0) == 0.0 => Precision::Minute,
        _ if ms.rem_euclid(1000.0) == 0.0 => Precision::Second,
        _ => Precision::Milli,
    }
}

pub fn spell(n: f64) -> String {
    match n.fract() == 0.0 && n.abs() < 1e15 {
        true => format!("{}", n as i64),
        false => n.to_string(),
    }
}

pub fn finite<'a>(n: Option<f64>) -> Value<'a> {
    n.filter(|n| n.is_finite())
        .map_or(Value::Null, Value::Number)
}

pub fn owned<'a>(text: String) -> Value<'a> {
    Value::Text(Cow::Owned(text))
}

impl<'a> Value<'a> {
    pub fn from_cell(cell: Cell<'a>) -> Self {
        match cell {
            Cell::Number(n) => Value::Number(n),
            Cell::Text(text) => Value::Text(Cow::Borrowed(text)),
            Cell::Date(ms, _) => Value::Date(ms),
            Cell::Empty => Value::Null,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub fn kind(&self) -> Type {
        match self {
            Value::Null => Type::Any,
            Value::Number(_) => Type::Number,
            Value::Text(_) => Type::Text,
            Value::Bool(_) => Type::Bool,
            Value::Date(_) => Type::Date,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n).filter(|n| n.is_finite()),
            Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
            Value::Text(text) => match Cell::parse(text) {
                Cell::Number(n) => Some(n),
                _ => None,
            },
            Value::Null | Value::Date(_) => None,
        }
    }

    pub fn text(&self) -> Option<Cow<'_, str>> {
        match self {
            Value::Null => None,
            Value::Text(text) => Some(Cow::Borrowed(text.as_ref())),
            Value::Number(n) => Some(Cow::Owned(spell(*n))),
            Value::Bool(flag) => Some(Cow::Borrowed(if *flag { "true" } else { "false" })),
            Value::Date(ms) => Some(Cow::Owned(date::format(*ms, precision(*ms)))),
        }
    }

    pub fn truth(&self) -> Option<bool> {
        match self {
            Value::Bool(flag) => Some(*flag),
            Value::Number(n) => Some(*n != 0.0),
            Value::Text(text) => match text.trim().to_ascii_lowercase().as_str() {
                "true" | "yes" => Some(true),
                "false" | "no" => Some(false),
                _ => None,
            },
            Value::Null | Value::Date(_) => None,
        }
    }

    pub fn date(&self) -> Option<f64> {
        match self {
            Value::Date(ms) => Some(*ms),
            Value::Text(text) => date::iso(text).map(|(ms, _)| ms),
            _ => None,
        }
    }

    pub fn cell(&self) -> Cell<'_> {
        match self {
            Value::Null => Cell::Empty,
            Value::Number(n) if n.is_finite() => Cell::Number(*n),
            Value::Number(_) => Cell::Empty,
            Value::Text(text) => Cell::Text(text),
            Value::Bool(flag) => Cell::Text(if *flag { "true" } else { "false" }),
            Value::Date(ms) => Cell::Date(*ms, precision(*ms)),
        }
    }

    pub fn into_owned(self) -> Value<'static> {
        match self {
            Value::Null => Value::Null,
            Value::Number(n) => Value::Number(n),
            Value::Text(text) => Value::Text(Cow::Owned(text.into_owned())),
            Value::Bool(flag) => Value::Bool(flag),
            Value::Date(ms) => Value::Date(ms),
        }
    }
}
