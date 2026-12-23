use std::{borrow::Cow, cmp::Ordering};

use super::period::{self, Window};
use crate::store::Cell;

pub struct Needle {
    folded: String,
    number: Option<f64>,
    list: Vec<(String, Option<f64>)>,
    window: Option<Window>,
}

fn number(text: &str) -> Option<f64> {
    match Cell::parse(text) {
        Cell::Number(n) => Some(n),
        _ => None,
    }
}

impl Needle {
    pub fn new(raw: &str) -> Self {
        Self::on(raw, period::today())
    }

    pub fn on(raw: &str, today: i64) -> Self {
        Self {
            window: Window::parse(raw, today),
            folded: raw.trim().to_lowercase(),
            number: number(raw),
            list: raw
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(|item| (item.to_lowercase(), number(item)))
                .collect(),
        }
    }
}

fn folded<'a>(cell: &Cell<'a>) -> Cow<'a, str> {
    match cell {
        Cell::Text(text) if !text.bytes().any(|b| b.is_ascii_uppercase()) && text.is_ascii() => {
            Cow::Borrowed(text)
        }
        cell => Cow::Owned(cell.to_string().to_lowercase()),
    }
}

fn value(cell: &Cell<'_>) -> Option<f64> {
    match cell {
        Cell::Number(n) => Some(*n),
        Cell::Text(text) => number(text),
        Cell::Date(..) | Cell::Empty => None,
    }
}

fn order(cell: &Cell<'_>, needle: &Needle) -> Option<Ordering> {
    match (cell, value(cell), needle.number) {
        (Cell::Empty, ..) => None,
        (_, Some(left), Some(right)) => left.partial_cmp(&right),
        _ => Some(folded(cell).as_ref().cmp(needle.folded.as_str())),
    }
}

pub type Test = fn(&Cell<'_>, &Needle) -> bool;

pub struct Operator(pub &'static str, pub &'static str, pub bool, pub Test);

impl Operator {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn label(&self) -> &'static str {
        self.1
    }

    pub fn takes_value(&self) -> bool {
        self.2
    }

    pub fn test(&self, cell: &Cell<'_>, needle: &Needle) -> bool {
        (self.3)(cell, needle)
    }
}

inventory::collect!(Operator);

pub fn all() -> impl Iterator<Item = &'static Operator> {
    inventory::iter::<Operator>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Operator> {
    all().find(|operator| operator.id() == id)
}

fn equal(cell: &Cell<'_>, needle: &Needle) -> bool {
    order(cell, needle) == Some(Ordering::Equal)
}

fn different(cell: &Cell<'_>, needle: &Needle) -> bool {
    !equal(cell, needle)
}

fn less(cell: &Cell<'_>, needle: &Needle) -> bool {
    order(cell, needle) == Some(Ordering::Less)
}

fn at_most(cell: &Cell<'_>, needle: &Needle) -> bool {
    matches!(order(cell, needle), Some(Ordering::Less | Ordering::Equal))
}

fn greater(cell: &Cell<'_>, needle: &Needle) -> bool {
    order(cell, needle) == Some(Ordering::Greater)
}

fn at_least(cell: &Cell<'_>, needle: &Needle) -> bool {
    matches!(
        order(cell, needle),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

fn contains(cell: &Cell<'_>, needle: &Needle) -> bool {
    *cell != Cell::Empty && folded(cell).contains(needle.folded.as_str())
}

fn starts(cell: &Cell<'_>, needle: &Needle) -> bool {
    *cell != Cell::Empty && folded(cell).starts_with(needle.folded.as_str())
}

fn one_of(cell: &Cell<'_>, needle: &Needle) -> bool {
    let (text, number) = (folded(cell), value(cell));
    *cell != Cell::Empty
        && needle.list.iter().any(|(item, n)| match (number, n) {
            (Some(left), Some(right)) => left == *right,
            _ => text == item.as_str(),
        })
}

fn within(cell: &Cell<'_>, needle: &Needle) -> bool {
    match (cell, needle.window) {
        (Cell::Date(moment, _), Some(window)) => window.holds(*moment),
        _ => false,
    }
}

fn empty(cell: &Cell<'_>, _: &Needle) -> bool {
    *cell == Cell::Empty
}

fn filled(cell: &Cell<'_>, _: &Needle) -> bool {
    *cell != Cell::Empty
}

inventory::submit! { Operator("eq", "=", true, equal) }
inventory::submit! { Operator("ne", "≠", true, different) }
inventory::submit! { Operator("lt", "<", true, less) }
inventory::submit! { Operator("le", "≤", true, at_most) }
inventory::submit! { Operator("gt", ">", true, greater) }
inventory::submit! { Operator("ge", "≥", true, at_least) }
inventory::submit! { Operator("contains", "contains", true, contains) }
inventory::submit! { Operator("starts", "starts with", true, starts) }
inventory::submit! { Operator("in", "is one of", true, one_of) }
inventory::submit! { Operator("period", "is in", true, within) }
inventory::submit! { Operator("empty", "is empty", false, empty) }
inventory::submit! { Operator("filled", "is not empty", false, filled) }

#[cfg(test)]
mod tests {
    use super::*;

    fn check(id: &str, cell: Cell<'_>, raw: &str) -> bool {
        find(id).unwrap().test(&cell, &Needle::new(raw))
    }

    #[test]
    fn compares_numbers_as_numbers_and_text_without_case() {
        assert!(check("gt", Cell::Number(10.0), "9"));
        assert!(check("lt", Cell::Text("9"), "10"));
        assert!(check("eq", Cell::Text("North"), "north"));
        assert!(check("ne", Cell::Empty, "north"));
        assert!(!check("ge", Cell::Empty, "0"));
        assert!(check("le", Cell::Number(3.0), "3"));
    }

    #[test]
    fn matches_substrings_lists_and_blanks() {
        assert!(check("contains", Cell::Text("Paris Nord"), "nord"));
        assert!(check("starts", Cell::Text("Aurora"), "au"));
        assert!(check("in", Cell::Text("Boreal"), "aurora, boreal"));
        assert!(check("in", Cell::Number(2.0), "1, 2.0"));
        assert!(!check("in", Cell::Empty, "a"));
        assert!(check("empty", Cell::Empty, ""));
        assert!(check("filled", Cell::Number(0.0), ""));
    }

    #[test]
    fn keeps_dates_inside_a_relative_period() {
        let today = crate::store::date::days_from_civil(2026, 12, 23);
        let moment =
            |d: u32| crate::store::date::days_from_civil(2026, 12, d) as f64 * 86_400_000.0;
        let within = |cell, raw| find("period").unwrap().test(&cell, &Needle::on(raw, today));
        let day = crate::store::Precision::Day;
        assert!(within(Cell::Date(moment(17), day), "last_days 7"));
        assert!(!within(Cell::Date(moment(16), day), "last_days 7"));
        assert!(within(Cell::Date(moment(1), day), "month_to_date"));
        assert!(!within(Cell::Number(5.0), "this_month"));
        assert!(!within(Cell::Date(moment(1), day), "not a period"));
    }

    #[test]
    fn operator_ids_are_unique() {
        let ids: Vec<_> = all().map(Operator::id).collect();
        assert!(ids.len() >= 11);
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|x| *x == id).count() == 1));
    }
}
