use super::{Change, Cleaner, Fit, Step, Way};
use crate::{
    code::{literal, number},
    formula::Language,
    store::{Column, Table, Validity},
};

pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    let last = sorted.len().checked_sub(1)?;
    let position = q.clamp(0.0, 1.0) * last as f64;
    let (low, high) = (position.floor() as usize, position.ceil() as usize);
    Some(sorted[low] + (sorted[high] - sorted[low]) * (position - low as f64))
}

pub fn bounds(column: &Column, step: &Step) -> Option<(f64, f64)> {
    let values = column.numbers()?;
    let validity = column.validity();
    let mut present: Vec<f64> = values
        .iter()
        .enumerate()
        .filter(|(row, _)| validity.get(*row))
        .map(|(_, v)| *v)
        .collect();
    present.sort_by(f64::total_cmp);
    match step.text("method", "iqr").as_str() {
        "percentile" => Some((
            quantile(&present, step.number("low", 1.0) / 100.0)?,
            quantile(&present, step.number("high", 99.0) / 100.0)?,
        )),
        _ => {
            let (q1, q3) = (quantile(&present, 0.25)?, quantile(&present, 0.75)?);
            let factor = step.number("factor", 1.5);
            Some((q1 - factor * (q3 - q1), q3 + factor * (q3 - q1)))
        }
    }
}

fn measured<'t>(table: &'t Table, step: &Step) -> Result<(&'t Column, (f64, f64)), String> {
    let column = step.source(table)?;
    if column.numbers().is_none() {
        return Err(format!("{} is not a numeric column", step.column));
    }
    let limits = bounds(column, step).ok_or_else(|| format!("{} has no numbers", step.column))?;
    Ok((column, limits))
}

fn cap(table: &Table, step: &Step) -> Result<Change, String> {
    let (column, (low, high)) = measured(table, step)?;
    let values = column.numbers().unwrap_or_default();
    let capped = Column::Numeric(
        values.iter().map(|v| v.clamp(low, high)).collect(),
        column.validity().clone(),
    );
    Ok(Change::Columns(vec![(step.column.to_owned(), capped)]))
}

fn remove(table: &Table, step: &Step) -> Result<Change, String> {
    let (column, (low, high)) = measured(table, step)?;
    let values = column.numbers().unwrap_or_default();
    let validity: &Validity = column.validity();
    let kept: Vec<u32> = (0..column.len())
        .filter(|row| !validity.get(*row) || (low..=high).contains(&values[*row]))
        .map(|row| row as u32)
        .collect();
    let every: Vec<usize> = (0..table.shape().1).collect();
    Ok(Change::Table(table.select(Some(&kept), &every)))
}

fn limits(step: &Step, language: Language) -> Vec<String> {
    let name = literal(step.column);
    let series = match language {
        Language::Pandas => format!("df[{name}]"),
        _ => format!("df.get_column({name})"),
    };
    let quantiles = |a: f64, b: f64| match language {
        Language::Pandas => format!(
            "low, high = {series}.quantile([{}, {}])",
            number(a),
            number(b)
        ),
        _ => format!(
            "low, high = {series}.quantile({}, \"linear\"), {series}.quantile({}, \"linear\")",
            number(a),
            number(b)
        ),
    };
    match step.text("method", "iqr").as_str() {
        "percentile" => vec![quantiles(
            step.number("low", 1.0) / 100.0,
            step.number("high", 99.0) / 100.0,
        )],
        _ => {
            let factor = number(step.number("factor", 1.5));
            vec![
                quantiles(0.25, 0.75),
                format!(
                    "low, high = low - {factor} * (high - low), high + {factor} * (high - low)"
                ),
            ]
        }
    }
}

fn write_cap(step: &Step, language: Language) -> Vec<String> {
    let name = literal(step.column);
    let mut lines = limits(step, language);
    lines.push(match language {
        Language::Pandas => format!("df[{name}] = df[{name}].clip(low, high)"),
        _ => format!("df = df.with_columns(pl.col({name}).clip(low, high))"),
    });
    lines
}

fn write_remove(step: &Step, language: Language) -> Vec<String> {
    let name = literal(step.column);
    let mut lines = limits(step, language);
    lines.push(match language {
        Language::Pandas => format!("df = df[df[{name}].between(low, high) | df[{name}].isna()]"),
        _ => format!(
            "df = df.filter(pl.col({name}).is_between(low, high) | pl.col({name}).is_null())"
        ),
    });
    lines
}

inventory::submit! { Cleaner("cap_outliers", "Cap outliers", Fit::Numeric, Way::Custom(cap, write_cap)) }
inventory::submit! { Cleaner("remove_outliers", "Remove outliers", Fit::Numeric, Way::Custom(remove, write_remove)) }
