use std::cmp::Ordering;

use super::{
    code::{Arg, Code, Language, Render},
    value::{finite, owned, Type, Value},
};

pub type Binary = for<'a> fn(Value<'a>, Value<'a>) -> Value<'a>;

pub type Unary = for<'a> fn(Value<'a>) -> Value<'a>;

pub struct Infix(
    pub &'static str,
    pub &'static [&'static str],
    pub u8,
    pub bool,
    pub Type,
    pub Binary,
    pub Code,
);

pub struct Prefix(
    pub &'static str,
    pub &'static [&'static str],
    pub u8,
    pub Type,
    pub Unary,
    pub Code,
);

inventory::collect!(Infix);
inventory::collect!(Prefix);

impl Infix {
    pub fn symbol(&self) -> &'static str {
        self.0
    }

    pub fn precedence(&self) -> u8 {
        self.2
    }

    pub fn right(&self) -> bool {
        self.3
    }

    pub fn kind(&self) -> Type {
        self.4
    }

    pub fn eval<'a>(&self, left: Value<'a>, right: Value<'a>) -> Value<'a> {
        (self.5)(left, right)
    }

    pub fn code(&self) -> &Code {
        &self.6
    }
}

impl Prefix {
    pub fn symbol(&self) -> &'static str {
        self.0
    }

    pub fn precedence(&self) -> u8 {
        self.2
    }

    pub fn kind(&self) -> Type {
        self.3
    }

    pub fn eval<'a>(&self, value: Value<'a>) -> Value<'a> {
        (self.4)(value)
    }

    pub fn code(&self) -> &Code {
        &self.5
    }
}

pub fn infix(spelling: &str) -> Option<&'static Infix> {
    inventory::iter::<Infix>
        .into_iter()
        .find(|op| op.1.iter().any(|s| s.eq_ignore_ascii_case(spelling)))
}

pub fn prefix(spelling: &str) -> Option<&'static Prefix> {
    inventory::iter::<Prefix>
        .into_iter()
        .find(|op| op.1.iter().any(|s| s.eq_ignore_ascii_case(spelling)))
}

pub fn arithmetic<'a>(left: &Value<'a>, right: &Value<'a>, op: fn(f64, f64) -> f64) -> Value<'a> {
    match (left.number(), right.number()) {
        (Some(a), Some(b)) => finite(Some(op(a, b))),
        _ => Value::Null,
    }
}

pub fn compare(left: &Value, right: &Value) -> Option<Ordering> {
    if left.is_null() || right.is_null() {
        return None;
    }
    if let (Some(a), Some(b)) = (left.number(), right.number()) {
        return a.partial_cmp(&b);
    }
    if let (Some(a), Some(b)) = (left.date(), right.date()) {
        return a.partial_cmp(&b);
    }
    Some(left.text()?.as_ref().cmp(right.text()?.as_ref()))
}

fn ordered<'a>(left: &Value<'a>, right: &Value<'a>, test: fn(Ordering) -> bool) -> Value<'a> {
    compare(left, right).map_or(Value::Null, |order| Value::Bool(test(order)))
}

fn plus<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    arithmetic(&a, &b, |x, y| x + y)
}

fn minus<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    arithmetic(&a, &b, |x, y| x - y)
}

fn times<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    arithmetic(&a, &b, |x, y| x * y)
}

fn divided<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    arithmetic(&a, &b, |x, y| x / y)
}

fn modulo<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    arithmetic(&a, &b, |x, y| x.rem_euclid(y))
}

fn raised<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    arithmetic(&a, &b, f64::powf)
}

fn joined<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    let text = |v: &Value| v.text().map(|t| t.into_owned()).unwrap_or_default();
    owned(text(&a) + text(&b).as_str())
}

fn equal<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    ordered(&a, &b, Ordering::is_eq)
}

fn unequal<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    ordered(&a, &b, Ordering::is_ne)
}

fn less<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    ordered(&a, &b, Ordering::is_lt)
}

fn most<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    ordered(&a, &b, Ordering::is_le)
}

fn greater<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    ordered(&a, &b, Ordering::is_gt)
}

fn least<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    ordered(&a, &b, Ordering::is_ge)
}

fn both<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    match (a.truth(), b.truth()) {
        (Some(false), _) | (_, Some(false)) => Value::Bool(false),
        (Some(true), Some(true)) => Value::Bool(true),
        _ => Value::Null,
    }
}

fn either<'a>(a: Value<'a>, b: Value<'a>) -> Value<'a> {
    match (a.truth(), b.truth()) {
        (Some(true), _) | (_, Some(true)) => Value::Bool(true),
        (Some(false), Some(false)) => Value::Bool(false),
        _ => Value::Null,
    }
}

fn negated<'a>(a: Value<'a>) -> Value<'a> {
    finite(a.number().map(|n| -n))
}

fn inverted<'a>(a: Value<'a>) -> Value<'a> {
    a.truth().map_or(Value::Null, |flag| Value::Bool(!flag))
}

fn text_of(language: Language, arg: &Arg) -> String {
    match (language, arg.raw()) {
        (_, Some(text)) => crate::code::literal(text),
        _ => format!("{}.astype(str)", arg.code),
    }
}

fn concatenated(language: Language, args: &[Arg]) -> String {
    format!(
        "({})",
        args.iter()
            .map(|arg| text_of(language, arg))
            .collect::<Vec<_>>()
            .join(" + ")
    )
}

const fn same(template: &'static str) -> Code {
    Code(
        Render::Template(template),
        Render::Template(template),
        Render::Template(template),
    )
}

inventory::submit! { Infix("or", &["or", "||"], 1, false, Type::Bool, either, Code(Render::Template("({0} | {1})"), Render::Template("({0} | {1})"), Render::Template("({0} OR {1})"))) }
inventory::submit! { Infix("and", &["and", "&&"], 2, false, Type::Bool, both, Code(Render::Template("({0} & {1})"), Render::Template("({0} & {1})"), Render::Template("({0} AND {1})"))) }
inventory::submit! { Infix("=", &["=", "=="], 4, false, Type::Bool, equal, Code(Render::Template("({0} == {1})"), Render::Template("({0} == {1})"), Render::Template("({0} = {1})"))) }
inventory::submit! { Infix("<>", &["<>", "!="], 4, false, Type::Bool, unequal, Code(Render::Template("({0} != {1})"), Render::Template("({0} != {1})"), Render::Template("({0} <> {1})"))) }
inventory::submit! { Infix("<", &["<"], 4, false, Type::Bool, less, same("({0} < {1})")) }
inventory::submit! { Infix("<=", &["<="], 4, false, Type::Bool, most, same("({0} <= {1})")) }
inventory::submit! { Infix(">", &[">"], 4, false, Type::Bool, greater, same("({0} > {1})")) }
inventory::submit! { Infix(">=", &[">="], 4, false, Type::Bool, least, same("({0} >= {1})")) }
inventory::submit! { Infix("&", &["&"], 5, false, Type::Text, joined, Code(Render::Custom(concatenated), Render::Template("pl.concat_str([{0}, {1}])"), Render::Template("({0} || {1})"))) }
inventory::submit! { Infix("+", &["+"], 6, false, Type::Number, plus, same("({0} + {1})")) }
inventory::submit! { Infix("-", &["-"], 6, false, Type::Number, minus, same("({0} - {1})")) }
inventory::submit! { Infix("*", &["*"], 7, false, Type::Number, times, same("({0} * {1})")) }
inventory::submit! { Infix("/", &["/"], 7, false, Type::Number, divided, same("({0} / {1})")) }
inventory::submit! { Infix("%", &["%"], 7, false, Type::Number, modulo, same("({0} % {1})")) }
inventory::submit! { Infix("^", &["^"], 8, true, Type::Number, raised, Code(Render::Template("({0} ** {1})"), Render::Template("({0} ** {1})"), Render::Template("POWER({0}, {1})"))) }
inventory::submit! { Prefix("not", &["not", "!"], 3, Type::Bool, inverted, Code(Render::Template("~({0})"), Render::Template("~({0})"), Render::Template("(NOT {0})"))) }
inventory::submit! { Prefix("-", &["-"], 9, Type::Number, negated, same("(-{0})")) }
