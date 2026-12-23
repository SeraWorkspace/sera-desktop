use serde::Serialize;
use serde_json::Value;

use crate::store::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Flag,
    Integer,
    Number,
    Text,
    Color,
    Texts,
    Numbers,
    Integers,
    Colors,
    Matrix,
    Grid,
    Record,
    Any,
    Opaque,
}

const ANY: &[Kind] = &[Kind::Categorical, Kind::Date, Kind::Numeric];
const NUMERIC: &[Kind] = &[Kind::Numeric];

const FORMS: [(Form, &str, &[Kind]); 14] = [
    (Form::Flag, "bool", &[]),
    (Form::Integer, "int", &[]),
    (Form::Number, "float", &[]),
    (Form::Text, "str", &[]),
    (Form::Color, "color", &[]),
    (Form::Texts, "list[str]", ANY),
    (Form::Numbers, "list[float]", NUMERIC),
    (Form::Integers, "list[int]", NUMERIC),
    (Form::Colors, "list[color]", &[]),
    (Form::Matrix, "list[list[float]]", NUMERIC),
    (Form::Grid, "list[list[str]]", ANY),
    (Form::Record, "dict", &[]),
    (Form::Any, "any", &[]),
    (Form::Opaque, "object", &[]),
];

const TYPES: [(&str, Form); 5] = [
    ("ndarray", Form::Numbers),
    ("list", Form::Any),
    ("tuple", Form::Any),
    ("Any", Form::Any),
    ("object", Form::Any),
];

const OPEN: [&str; 2] = ["list[", "tuple["];

const HUES: [&str; 3] = ["color", "colour", "background"];

const PALETTES: [&str; 3] = ["colors", "colours", "palette"];

const HEX: [usize; 4] = [3, 4, 6, 8];

fn hex(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        HEX.contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_hexdigit())
    })
}

fn row(form: Form) -> &'static (Form, &'static str, &'static [Kind]) {
    FORMS
        .iter()
        .find(|(f, _, _)| *f == form)
        .unwrap_or(&FORMS[FORMS.len() - 1])
}

fn single(ty: &str) -> Form {
    FORMS
        .iter()
        .find(|(_, label, _)| *label == ty)
        .map(|(form, _, _)| *form)
        .or_else(|| {
            TYPES
                .iter()
                .find(|(label, _)| *label == ty)
                .map(|(_, form)| *form)
        })
        .or_else(|| {
            OPEN.iter()
                .any(|open| ty.starts_with(open) && !ty.contains(char::is_uppercase))
                .then_some(Form::Any)
        })
        .unwrap_or(Form::Opaque)
}

impl Form {
    pub fn label(self) -> &'static str {
        row(self).1
    }

    pub fn kinds(self) -> &'static [Kind] {
        row(self).2
    }

    pub fn data(self) -> bool {
        !self.kinds().is_empty()
    }

    pub fn multiple(self) -> bool {
        matches!(self, Form::Matrix | Form::Grid)
    }

    pub fn of(value: &Value) -> Form {
        match value {
            Value::Bool(_) => Form::Flag,
            Value::Number(n) if n.is_i64() || n.is_u64() => Form::Integer,
            Value::Number(_) => Form::Number,
            Value::String(text) if hex(text) => Form::Color,
            Value::String(_) => Form::Text,
            Value::Object(_) => Form::Record,
            Value::Null => Form::Any,
            Value::Array(items) => Form::list(items),
        }
    }

    fn join(self, other: Form) -> Option<Form> {
        (self.widened() == other.widened()).then(|| match self == other {
            true => self,
            false => self.widened(),
        })
    }

    fn list(items: &[Value]) -> Form {
        let mut forms = items.iter().map(Form::of).filter(|f| *f != Form::Any);
        let inner = forms
            .next()
            .and_then(|first| forms.try_fold(first, Form::join));
        match inner {
            Some(Form::Integer) => Form::Integers,
            Some(Form::Number) => Form::Numbers,
            Some(Form::Text | Form::Color) => Form::Texts,
            Some(Form::Numbers | Form::Integers) => Form::Matrix,
            Some(Form::Texts) => Form::Grid,
            _ => Form::Any,
        }
    }

    pub fn parse(ty: &str) -> Form {
        let clean = ty.replace("| None", "").replace(' ', "");
        let mut forms = clean
            .split('|')
            .filter(|part| !part.is_empty())
            .map(single)
            .filter(|form| *form != Form::Any || clean == "any");
        let first = forms.next().unwrap_or(Form::Any);
        match forms.all(|form| form == first) {
            true => first,
            false => Form::Any,
        }
    }

    pub fn refine(self, name: &str, default: Option<&Value>) -> Form {
        let painted = default.is_some_and(|value| Form::of(value) == Form::Color);
        let named = |words: &[&str]| {
            name.split('_')
                .any(|token| words.contains(&token.to_ascii_lowercase().as_str()))
        };
        match (self, painted, named(&HUES)) {
            (Form::Text | Form::Any, true, _) | (Form::Text, _, true) => Form::Color,
            (Form::Integers, _, _) if named(&PALETTES) => Form::Colors,
            (form, _, _) => form,
        }
    }

    pub fn widened(self) -> Form {
        match self {
            Form::Integers | Form::Colors => Form::Numbers,
            Form::Integer => Form::Number,
            Form::Color => Form::Text,
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn infers_forms_from_example_values() {
        let cases = [
            (json!(true), Form::Flag),
            (json!(3), Form::Integer),
            (json!(0.5), Form::Number),
            (json!("north"), Form::Text),
            (json!("#10b981"), Form::Color),
            (json!(["#fff", "#000"]), Form::Texts),
            (json!(["a", "b"]), Form::Texts),
            (json!([1, 2.5]), Form::Numbers),
            (json!([0, 1]), Form::Integers),
            (json!([[1, 2], [3.5]]), Form::Matrix),
            (json!([["a"], ["b"]]), Form::Grid),
            (json!(["a", 1]), Form::Any),
            (json!({ "a": 1 }), Form::Record),
        ];
        cases
            .iter()
            .for_each(|(value, form)| assert_eq!(Form::of(value), *form, "{value}"));
    }

    #[test]
    fn reads_documented_python_types() {
        let cases = [
            ("list[float] | None", Form::Numbers),
            ("list[float] | ndarray | None", Form::Numbers),
            ("list[str | None] | None", Form::Texts),
            ("int | str", Form::Any),
            ("bool", Form::Flag),
            ("tuple[int, int, int]", Form::Any),
            ("Callable[[int, float, float], None]", Form::Opaque),
            ("list[Chart]", Form::Opaque),
            ("any", Form::Any),
        ];
        cases
            .iter()
            .for_each(|(ty, form)| assert_eq!(Form::parse(ty), *form, "{ty}"));
    }

    #[test]
    fn colors_come_from_hex_defaults_and_hue_names() {
        assert_eq!(Form::Text.refine("color", None), Form::Color);
        assert_eq!(Form::Text.refine("line_colour", None), Form::Color);
        assert_eq!(
            Form::Any.refine("fill", Some(&json!("#ff0000"))),
            Form::Color
        );
        assert_eq!(Form::Text.refine("label", None), Form::Text);
        assert_eq!(Form::Integer.refine("color_hex", None), Form::Integer);
        assert_eq!(Form::Integers.refine("colors", None), Form::Colors);
        assert_eq!(Form::Integers.refine("bar_palette", None), Form::Colors);
        assert_eq!(Form::Integers.refine("counts", None), Form::Integers);
        assert_eq!(Form::Colors.widened(), Form::Numbers);
        assert_eq!(Form::Color.widened(), Form::Text);
    }

    #[test]
    fn data_forms_carry_columns() {
        assert!(Form::Texts.data() && Form::Matrix.multiple());
        assert!(!Form::Number.data() && !Form::Texts.multiple());
        assert_eq!(Form::Numbers.kinds(), &[Kind::Numeric]);
        assert_eq!(Form::Integers.widened(), Form::Numbers);
    }
}
