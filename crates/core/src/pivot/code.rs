use std::collections::BTreeMap;

use super::{Field, Spec};
use crate::code::literal;

const AGGREGATES: [(&str, &str); 12] = [
    ("sum", "\"sum\""),
    ("mean", "\"mean\""),
    ("median", "\"median\""),
    ("min", "\"min\""),
    ("max", "\"max\""),
    ("count", "\"size\""),
    ("nonempty", "\"count\""),
    ("distinct", "\"nunique\""),
    ("first", "\"first\""),
    ("last", "\"last\""),
    ("std", "\"std\""),
    ("var", "\"var\""),
];

const PERIODS: [(&str, &str); 5] = [
    ("day", "D"),
    ("week", "W"),
    ("month", "M"),
    ("quarter", "Q"),
    ("year", "Y"),
];

const PARTS: [(&str, &str); 3] = [
    ("hour", ".dt.hour"),
    ("weekday", ".dt.day_name().str[:3]"),
    ("month_of_year", ".dt.month_name().str[:3]"),
];

fn function(aggregate: &str) -> String {
    let named = AGGREGATES.iter().find(|(id, _)| *id == aggregate);

    if let Some((_, code)) = named {
        return (*code).to_owned();
    }

    let share = aggregate
        .strip_prefix('p')
        .and_then(|q| q.parse::<f64>().ok())
        .map(|q| q / 100.0);

    match share {
        Some(q) => format!("lambda s: s.quantile({q})"),
        None => "\"sum\"".to_owned(),
    }
}

fn keyed(field: &Field) -> String {
    match field.grain.as_str() {
        "" => field.column.clone(),
        grain => format!("{} ({grain})", field.column),
    }
}

fn derived(field: &Field) -> Option<String> {
    let column = literal(&field.column);
    let name = literal(&keyed(field));

    let period = PERIODS.iter().find(|(id, _)| *id == field.grain);
    let part = PARTS.iter().find(|(id, _)| *id == field.grain);

    let expression = match (period, part) {
        (Some((_, freq)), _) => format!("df[{column}].dt.to_period(\"{freq}\").astype(str)"),
        (_, Some((_, accessor))) => format!("df[{column}]{accessor}"),
        _ => return None,
    };

    Some(format!("df[{name}] = {expression}"))
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    let quoted: Vec<String> = items.into_iter().map(|item| literal(&item)).collect();

    format!("[{}]", quoted.join(", "))
}

fn filters(spec: &Spec) -> impl Iterator<Item = String> + '_ {
    spec.filters
        .iter()
        .filter(|filter| !filter.values.is_empty())
        .map(|filter| {
            let column = literal(&filter.column);
            let values = list(filter.values.iter().cloned());

            format!("df = df[df[{column}].astype(str).isin({values})]")
        })
}

fn functions(spec: &Spec) -> String {
    let mut grouped: BTreeMap<&str, Vec<String>> = BTreeMap::new();

    for value in &spec.values {
        grouped
            .entry(value.column.as_str())
            .or_default()
            .push(function(&value.aggregate));
    }

    let entries: Vec<String> = grouped
        .iter()
        .map(|(column, functions)| format!("{}: [{}]", literal(column), functions.join(", ")))
        .collect();

    format!("{{{}}}", entries.join(", "))
}

pub fn pandas(spec: &Spec) -> String {
    let fields = spec.rows.iter().chain(&spec.columns);
    let derivations: Vec<String> = fields.filter_map(derived).collect();

    let values: Vec<String> = spec.values.iter().map(|value| value.column.clone()).fold(
        Vec::new(),
        |mut seen, column| {
            if !seen.contains(&column) {
                seen.push(column);
            }

            seen
        },
    );

    let margins = if spec.totals { "True" } else { "False" };

    let call = [
        "pivot = pd.pivot_table(".to_owned(),
        "    df,".to_owned(),
        format!("    index={},", list(spec.rows.iter().map(keyed))),
        format!("    columns={},", list(spec.columns.iter().map(keyed))),
        format!("    values={},", list(values)),
        format!("    aggfunc={},", functions(spec)),
        format!("    margins={margins},"),
        "    margins_name=\"Total\",".to_owned(),
        ")".to_owned(),
    ];

    filters(spec)
        .chain(derivations)
        .chain(call)
        .collect::<Vec<_>>()
        .join("\n")
}
