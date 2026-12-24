use super::{quoted, Cleaner, Fit, Step, Way};
use crate::store::Cell;

fn one(step: &Step, text: String) -> Result<Vec<(String, String)>, String> {
    Ok(vec![(step.column.to_owned(), text)])
}

fn parse_numbers(step: &Step) -> Result<Vec<(String, String)>, String> {
    let locale = step.text("locale", "auto");
    one(
        step,
        format!("parse_number({}, {})", step.reference(), quoted(&locale)),
    )
}

fn parse_dates(step: &Step) -> Result<Vec<(String, String)>, String> {
    let format = step.text("format", "auto");
    one(
        step,
        format!("parse_date({}, {})", step.reference(), quoted(&format)),
    )
}

fn replace_pattern(step: &Step) -> Result<Vec<(String, String)>, String> {
    let pattern = step.text("pattern", "");
    if pattern.is_empty() {
        return Err("write the pattern to replace".into());
    }
    one(
        step,
        format!(
            "regex_replace({}, {}, {})",
            step.reference(),
            quoted(&pattern),
            quoted(&step.text("with", ""))
        ),
    )
}

fn normalize_text(step: &Step) -> Result<Vec<(String, String)>, String> {
    let options = step.text("options", "spaces");
    one(
        step,
        format!("clean_text({}, {})", step.reference(), quoted(&options)),
    )
}

fn literal(text: &str) -> String {
    match Cell::parse(text) {
        Cell::Number(n) if crate::formula::Value::Number(n).text().as_deref() == Some(text) => {
            text.to_owned()
        }
        _ => quoted(text),
    }
}

fn map_values(step: &Step) -> Result<Vec<(String, String)>, String> {
    let pairs: Vec<(String, String)> = step
        .pairs("pairs")
        .into_iter()
        .filter(|(from, to)| from != to)
        .collect();
    if pairs.is_empty() {
        return Err("pair at least one value with what to write instead".into());
    }
    let body: Vec<String> = pairs
        .iter()
        .map(|(from, to)| format!("{}, {}", quoted(from), literal(to)))
        .collect();
    one(
        step,
        format!("recode({}, {})", step.reference(), body.join(", ")),
    )
}

fn names(step: &Step, parts: usize) -> Vec<String> {
    let given = step.list("names");
    (1..=parts)
        .map(|n| {
            given
                .get(n - 1)
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("{}_{n}", step.column))
        })
        .collect()
}

fn split(step: &Step) -> Result<Vec<(String, String)>, String> {
    let parts = step.number("parts", 2.0).clamp(1.0, 20.0) as usize;
    let reference = step.reference();
    let pieces = match step.text("mode", "delimiter").as_str() {
        "pattern" => {
            let pattern = step.text("pattern", "");
            if pattern.is_empty() {
                return Err("write a pattern with a bracketed group for each part".into());
            }
            (1..=parts)
                .map(|n| format!("regex_extract({reference}, {}, {n})", quoted(&pattern)))
                .collect::<Vec<_>>()
        }
        _ => {
            let separator = step.text("separator", ",");
            if separator.is_empty() {
                return Err("write the delimiter to split on".into());
            }
            (1..=parts)
                .map(|n| format!("split_part({reference}, {}, {n})", quoted(&separator)))
                .collect()
        }
    };
    Ok(names(step, parts).into_iter().zip(pieces).collect())
}

inventory::submit! { Cleaner("parse_numbers", "Parse numbers", Fit::Text, Way::Formula(parse_numbers)) }
inventory::submit! { Cleaner("parse_dates", "Parse dates", Fit::Text, Way::Formula(parse_dates)) }
inventory::submit! { Cleaner("split", "Split into columns", Fit::Text, Way::Formula(split)) }
inventory::submit! { Cleaner("replace_pattern", "Replace with a pattern", Fit::Text, Way::Formula(replace_pattern)) }
inventory::submit! { Cleaner("normalize_text", "Normalize text", Fit::Text, Way::Formula(normalize_text)) }
inventory::submit! { Cleaner("map_values", "Map values", Fit::Any, Way::Formula(map_values)) }
