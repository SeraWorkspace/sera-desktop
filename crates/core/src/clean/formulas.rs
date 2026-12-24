use super::{quoted, Cleaner, Fit, Step, Way, Written};
use crate::{formula::Value, store::Cell};

fn call(function: &str, args: &[String]) -> String {
    format!("{function}({})", args.join(", "))
}

fn one(step: &Step, function: &str, options: &[String]) -> Written {
    let args = [vec![step.reference()], options.to_vec()].concat();

    Ok(vec![(step.column.to_owned(), call(function, &args))])
}

fn required(step: &Step, key: &str, fault: &str) -> Result<String, String> {
    let value = step.text(key, "");

    match value.is_empty() {
        true => Err(fault.to_owned()),
        false => Ok(value),
    }
}

fn parse_numbers(step: &Step) -> Written {
    let locale = step.text("locale", "auto");

    one(step, "parse_number", &[quoted(&locale)])
}

fn parse_dates(step: &Step) -> Written {
    let format = step.text("format", "auto");

    one(step, "parse_date", &[quoted(&format)])
}

fn replace_pattern(step: &Step) -> Written {
    let pattern = required(step, "pattern", "write the pattern to replace")?;
    let with = step.text("with", "");

    one(step, "regex_replace", &[quoted(&pattern), quoted(&with)])
}

fn normalize_text(step: &Step) -> Written {
    let options = step.text("options", "spaces");

    one(step, "clean_text", &[quoted(&options)])
}

fn literal(text: &str) -> String {
    let spelled = |n: f64| Value::Number(n).text().map(|t| t.into_owned());

    match Cell::parse(text) {
        Cell::Number(n) if spelled(n).as_deref() == Some(text) => text.to_owned(),
        _ => quoted(text),
    }
}

fn map_values(step: &Step) -> Written {
    let pairs: Vec<(String, String)> = step
        .pairs("pairs")
        .into_iter()
        .filter(|(from, to)| from != to)
        .collect();

    if pairs.is_empty() {
        return Err("pair at least one value with what to write instead".into());
    }

    let options: Vec<String> = pairs
        .iter()
        .flat_map(|(from, to)| [quoted(from), literal(to)])
        .collect();

    one(step, "recode", &options)
}

fn names(step: &Step, parts: usize) -> Vec<String> {
    let given = step.list("names");
    let fallback = |n: usize| format!("{}_{n}", step.column);

    (1..=parts)
        .map(|n| {
            given
                .get(n - 1)
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| fallback(n))
        })
        .collect()
}

fn pieces(step: &Step, parts: usize) -> Result<Vec<String>, String> {
    let reference = step.reference();
    let numbered = |function: &str, by: String| -> Vec<String> {
        (1..=parts)
            .map(|n| call(function, &[reference.clone(), by.clone(), n.to_string()]))
            .collect()
    };

    match step.text("mode", "delimiter").as_str() {
        "pattern" => {
            let fault = "write a pattern with a bracketed group for each part";
            let pattern = required(step, "pattern", fault)?;

            Ok(numbered("regex_extract", quoted(&pattern)))
        }

        _ => {
            let separator = step.text("separator", ",");

            if separator.is_empty() {
                return Err("write the delimiter to split on".into());
            }

            Ok(numbered("split_part", quoted(&separator)))
        }
    }
}

fn split(step: &Step) -> Written {
    let parts = step.number("parts", 2.0).clamp(1.0, 20.0) as usize;
    let pieces = pieces(step, parts)?;

    Ok(names(step, parts).into_iter().zip(pieces).collect())
}

inventory::submit! {
    Cleaner("parse_numbers", "Parse numbers", Fit::Text, Way::Formula(parse_numbers))
}

inventory::submit! {
    Cleaner("parse_dates", "Parse dates", Fit::Text, Way::Formula(parse_dates))
}

inventory::submit! {
    Cleaner("split", "Split into columns", Fit::Text, Way::Formula(split))
}

inventory::submit! {
    Cleaner(
        "replace_pattern",
        "Replace with a pattern",
        Fit::Text,
        Way::Formula(replace_pattern),
    )
}

inventory::submit! {
    Cleaner("normalize_text", "Normalize text", Fit::Text, Way::Formula(normalize_text))
}

inventory::submit! {
    Cleaner("map_values", "Map values", Fit::Any, Way::Formula(map_values))
}
