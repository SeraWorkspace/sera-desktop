use serde::{Deserialize, Serialize};

use crate::store::{Cell, Column};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Rule {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tone: String,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    #[serde(rename = "scale")]
    Scale(f64),
    #[serde(rename = "bar")]
    Bar(f64, f64),
    #[serde(rename = "tone")]
    Tone(&'static str),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Domain {
    pub min: f64,
    pub max: f64,
    pub cut: f64,
}

pub type Prepare = fn(&Rule, &[f64]) -> Domain;
pub type Judge = fn(&Rule, &Domain, &Cell<'_>) -> Option<Paint>;

pub struct Painter(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub bool,
    pub Prepare,
    pub Judge,
);

inventory::collect!(Painter);

pub const TONES: [&str; 4] = ["ok", "warn", "bad", "accent"];

impl Painter {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn numeric(&self) -> bool {
        self.3
    }

    pub fn all() -> Vec<&'static Painter> {
        let mut all: Vec<_> = inventory::iter::<Painter>.into_iter().collect();
        all.sort_by_key(|p| p.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Painter> {
        inventory::iter::<Painter>
            .into_iter()
            .find(|p| p.id() == id)
    }
}

impl Rule {
    pub fn painter(&self) -> Option<&'static Painter> {
        Painter::find(&self.kind)
    }

    pub fn tone(&self) -> &'static str {
        TONES
            .iter()
            .find(|t| **t == self.tone)
            .copied()
            .unwrap_or(TONES[3])
    }

    pub fn valid(&self) -> Result<(), String> {
        let painter = self
            .painter()
            .ok_or_else(|| format!("no conditional format named {}", self.kind))?;
        let needs = |found: Option<f64>, what: &str| {
            found
                .filter(|v| v.is_finite())
                .map(|_| ())
                .ok_or_else(|| format!("{} needs {what}", painter.title()))
        };
        match painter.id() {
            "above" | "below" => needs(self.value, "a value"),
            "between" => needs(self.value, "a lower bound").and(needs(self.to, "an upper bound")),
            "top" | "bottom" => needs(self.value.filter(|n| *n >= 1.0), "a number of rows"),
            "equals" | "contains" if self.text.trim().is_empty() => {
                Err(format!("{} needs a text", painter.title()))
            }
            _ => Ok(()),
        }
    }
}

fn number(cell: &Cell<'_>) -> Option<f64> {
    match cell {
        Cell::Number(n) => Some(*n),
        Cell::Date(n, _) => Some(*n),
        _ => None,
    }
}

fn text(cell: &Cell<'_>) -> Option<String> {
    match cell {
        Cell::Text(t) => Some(t.to_lowercase()),
        Cell::Number(n) => Some(format!("{n}")),
        _ => None,
    }
}

fn range(_: &Rule, values: &[f64]) -> Domain {
    let (min, max) = values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(*v), hi.max(*v))
        });
    Domain { min, max, cut: 0.0 }
}

fn ranked(rule: &Rule, values: &[f64], top: bool) -> Domain {
    let n = rule.value.unwrap_or(10.0).max(1.0) as usize;
    let mut sorted = values.to_vec();
    if sorted.is_empty() {
        return Domain::default();
    }
    let at = n.min(sorted.len()) - 1;
    let pick = |a: &f64, b: &f64| match top {
        true => b.total_cmp(a),
        false => a.total_cmp(b),
    };
    let (_, cut, _) = sorted.select_nth_unstable_by(at, pick);
    Domain {
        cut: *cut,
        ..range(rule, values)
    }
}

fn none(_: &Rule, _: &[f64]) -> Domain {
    Domain::default()
}

fn scale(_: &Rule, domain: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    let value = number(cell)?;
    let span = domain.max - domain.min;
    Some(Paint::Scale(match span > 0.0 {
        true => (value - domain.min) / span,
        false => 0.5,
    }))
}

fn bar(_: &Rule, domain: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    let value = number(cell)?;
    let low = domain.min.min(0.0);
    let high = domain.max.max(0.0);
    let span = high - low;
    if span <= 0.0 {
        return None;
    }
    let zero = -low / span;
    let at = (value - low) / span;
    Some(Paint::Bar(zero.min(at), (at - zero).abs()))
}

fn above(rule: &Rule, _: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    (number(cell)? > rule.value?).then(|| Paint::Tone(rule.tone()))
}

fn below(rule: &Rule, _: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    (number(cell)? < rule.value?).then(|| Paint::Tone(rule.tone()))
}

fn between(rule: &Rule, _: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    let value = number(cell)?;
    let (low, high) = (rule.value?, rule.to?);
    (value >= low.min(high) && value <= low.max(high)).then(|| Paint::Tone(rule.tone()))
}

fn top(rule: &Rule, domain: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    (number(cell)? >= domain.cut).then(|| Paint::Tone(rule.tone()))
}

fn bottom(rule: &Rule, domain: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    (number(cell)? <= domain.cut).then(|| Paint::Tone(rule.tone()))
}

fn equals(rule: &Rule, _: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    (text(cell)? == rule.text.trim().to_lowercase()).then(|| Paint::Tone(rule.tone()))
}

fn contains(rule: &Rule, _: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    text(cell)?
        .contains(&rule.text.trim().to_lowercase())
        .then(|| Paint::Tone(rule.tone()))
}

fn empty(rule: &Rule, _: &Domain, cell: &Cell<'_>) -> Option<Paint> {
    matches!(cell, Cell::Empty).then(|| Paint::Tone(rule.tone()))
}

inventory::submit! { Painter("scale", "Colour scale", 0, true, range, scale) }
inventory::submit! { Painter("bar", "Data bar", 1, true, range, bar) }
inventory::submit! { Painter("above", "Greater than", 2, true, none, above) }
inventory::submit! { Painter("below", "Less than", 3, true, none, below) }
inventory::submit! { Painter("between", "Between", 4, true, none, between) }
inventory::submit! { Painter("top", "Top rows", 5, true, |r, v| ranked(r, v, true), top) }
inventory::submit! { Painter("bottom", "Bottom rows", 6, true, |r, v| ranked(r, v, false), bottom) }
inventory::submit! { Painter("equals", "Equal to", 7, false, none, equals) }
inventory::submit! { Painter("contains", "Contains", 8, false, none, contains) }
inventory::submit! { Painter("empty", "Empty", 9, false, none, empty) }

pub struct Prepared<'a>(Vec<(&'a Rule, &'static Painter, Domain)>);

impl<'a> Prepared<'a> {
    pub fn of(rules: &'a [Rule], column: &Column) -> Self {
        let values: Vec<f64> = match rules
            .iter()
            .filter_map(Rule::painter)
            .any(|p| matches!(p.id(), "scale" | "bar" | "top" | "bottom"))
        {
            true => column
                .ordinals()
                .map(|numbers| {
                    let validity = column.validity();
                    numbers
                        .iter()
                        .enumerate()
                        .filter(|(row, v)| validity.get(*row) && v.is_finite())
                        .map(|(_, v)| *v)
                        .collect()
                })
                .unwrap_or_default(),
            false => Vec::new(),
        };
        Self(
            rules
                .iter()
                .filter_map(|rule| rule.painter().map(|p| (rule, p, (p.4)(rule, &values))))
                .collect(),
        )
    }

    pub fn paint(&self, cell: &Cell<'_>) -> Vec<Paint> {
        let mut found: Vec<Paint> = Vec::new();
        for (rule, painter, domain) in &self.0 {
            if let Some(paint) = (painter.5)(rule, domain, cell) {
                let kind = std::mem::discriminant(&paint);
                if !found.iter().any(|p| std::mem::discriminant(p) == kind) {
                    found.push(paint);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn rule(kind: &str, value: Option<f64>, to: Option<f64>, text: &str, tone: &str) -> Rule {
        Rule {
            kind: kind.into(),
            value,
            to,
            text: text.into(),
            tone: tone.into(),
        }
    }

    fn sales() -> crate::store::Table {
        let mut builder = TableBuilder::new(["region", "sales"]);
        [
            ("North", "-20"),
            ("South", "0"),
            ("East", "40"),
            ("West", ""),
            ("north", "80"),
        ]
        .iter()
        .for_each(|(r, s)| builder.push_row([r.to_string(), s.to_string()]));
        builder.finish()
    }

    fn painted(rules: &[Rule], column: &str) -> Vec<Vec<Paint>> {
        let table = sales();
        let column = table.column(column).unwrap();
        let prepared = Prepared::of(rules, column);
        (0..column.len())
            .map(|row| prepared.paint(&column.cell(row)))
            .collect()
    }

    #[test]
    fn scales_and_bars_span_the_column_with_zero_as_the_bar_origin() {
        let cells = painted(
            &[
                rule("scale", None, None, "", ""),
                rule("bar", None, None, "", ""),
            ],
            "sales",
        );
        assert_eq!(cells[0][0], Paint::Scale(0.0));
        assert_eq!(cells[4][0], Paint::Scale(1.0));
        assert_eq!(cells[2][0], Paint::Scale(0.6));
        assert_eq!(cells[0][1], Paint::Bar(0.0, 0.2));
        let Paint::Bar(start, width) = cells[2][1] else {
            panic!()
        };
        assert!((start - 0.2).abs() < 1e-12 && (width - 0.4).abs() < 1e-12);
        assert!(cells[3].is_empty());
    }

    #[test]
    fn thresholds_top_rows_and_text_rules_pick_their_cells() {
        let tones = |rules: &[Rule], column: &str| -> Vec<bool> {
            painted(rules, column)
                .iter()
                .map(|c| !c.is_empty())
                .collect()
        };
        assert_eq!(
            tones(&[rule("above", Some(10.0), None, "", "ok")], "sales"),
            [false, false, true, false, true]
        );
        assert_eq!(
            tones(&[rule("between", Some(0.0), Some(40.0), "", "")], "sales"),
            [false, true, true, false, false]
        );
        assert_eq!(
            tones(&[rule("top", Some(2.0), None, "", "")], "sales"),
            [false, false, true, false, true]
        );
        assert_eq!(
            tones(&[rule("bottom", Some(1.0), None, "", "")], "sales"),
            [true, false, false, false, false]
        );
        assert_eq!(
            tones(&[rule("equals", None, None, " NORTH ", "")], "region"),
            [true, false, false, false, true]
        );
        assert_eq!(
            tones(&[rule("empty", None, None, "", "bad")], "sales"),
            [false, false, false, true, false]
        );
        assert_eq!(
            painted(&[rule("below", Some(0.0), None, "", "bad")], "sales")[0],
            vec![Paint::Tone("bad")]
        );
    }

    #[test]
    fn rules_are_checked_and_the_first_tone_wins() {
        assert!(rule("above", None, None, "", "").valid().is_err());
        assert!(rule("between", Some(1.0), None, "", "").valid().is_err());
        assert!(rule("contains", None, None, " ", "").valid().is_err());
        assert!(rule("sparkle", None, None, "", "").valid().is_err());
        assert!(rule("scale", None, None, "", "").valid().is_ok());
        assert_eq!(rule("above", Some(1.0), None, "", "neon").tone(), "accent");
        let cells = painted(
            &[
                rule("above", Some(10.0), None, "", "ok"),
                rule("above", Some(0.0), None, "", "bad"),
            ],
            "sales",
        );
        assert_eq!(cells[4], vec![Paint::Tone("ok")]);
        assert_eq!(Painter::all().len(), 10);
    }
}
