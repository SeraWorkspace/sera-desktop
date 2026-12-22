use std::collections::HashMap;

use super::{Finding, Probe, Shape, Step, Trail};

const SLOWER: f64 = 1.5;
const NOTICED: f64 = 0.02;
const HEAVIEST: usize = 3;

pub fn all() -> impl Iterator<Item = &'static Probe> {
    inventory::iter::<Probe>.into_iter()
}

fn share(part: u64, whole: u64) -> f64 {
    match whole {
        0 => 0.0,
        _ => part as f64 * 100.0 / whole as f64,
    }
}

fn found(probe: &'static str, step: &Step, frame: &str, text: String, weight: f64) -> Finding {
    Finding {
        probe,
        step: step.index,
        frame: frame.to_owned(),
        text,
        weight,
    }
}

fn rows(trail: &Trail) -> Vec<Finding> {
    trail
        .versions()
        .into_iter()
        .filter_map(|(step, shape, before)| {
            let (origin, from) = match before {
                Some(before) => (before.name.as_str(), before.rows),
                None => trail
                    .source(step)
                    .map(|source| (source.name.as_str(), source.rows))?,
            };
            let gone = from.checked_sub(shape.rows).filter(|gone| *gone > 0)?;
            let text = match origin == shape.name {
                true => format!(
                    "{} lost {gone} of {from} rows ({:.1} %), {} left",
                    shape.name,
                    share(gone, from),
                    shape.rows
                ),
                false => format!(
                    "{} keeps {} of the {from} rows of {origin} ({:.1} % dropped)",
                    shape.name,
                    shape.rows,
                    share(gone, from)
                ),
            };
            Some(found("rows", step, &shape.name, text, share(gone, from)))
        })
        .collect()
}

fn rise(
    probe: &'static str,
    noun: &'static str,
    trail: &Trail,
    count: fn(&super::Column) -> u64,
) -> Vec<Finding> {
    trail
        .versions()
        .into_iter()
        .flat_map(|(step, shape, before)| {
            let before = before.or_else(|| trail.source(step));
            shape.columns.iter().filter_map(move |column| {
                let had = before.and_then(|b| b.column(&column.name)).map_or(0, count);
                let now = count(column);
                (now > had).then(|| {
                    let text = match had {
                        0 => format!("{}.{} gets its first {now} {noun}", shape.name, column.name),
                        _ => format!(
                            "{}.{} goes from {had} to {now} {noun}",
                            shape.name, column.name
                        ),
                    };
                    found(
                        probe,
                        step,
                        &shape.name,
                        text,
                        share(now - had, shape.rows.max(1)),
                    )
                })
            })
        })
        .collect()
}

fn nulls(trail: &Trail) -> Vec<Finding> {
    rise("nulls", "missing values", trail, |c| c.nulls)
}

fn infinite(trail: &Trail) -> Vec<Finding> {
    rise("infinite", "infinite values", trail, |c| c.infinite)
}

fn size(bytes: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB"];
    let (value, unit) =
        units
            .iter()
            .skip(1)
            .fold((bytes as f64, units[0]), |(value, unit), next| {
                match value >= 1024.0 {
                    true => (value / 1024.0, *next),
                    false => (value, unit),
                }
            });
    match unit {
        "B" => format!("{bytes} B"),
        _ => format!("{value:.1} {unit}"),
    }
}

fn memory(trail: &Trail) -> Vec<Finding> {
    let total: u64 = trail.steps.iter().map(|s| s.peak).sum();
    let mut heavy: Vec<&Step> = trail.steps.iter().filter(|s| s.peak > 0).collect();
    heavy.sort_by_key(|step| std::cmp::Reverse(step.peak));
    heavy
        .into_iter()
        .take(HEAVIEST)
        .enumerate()
        .map(|(rank, step)| {
            let text = format!(
                "#{} by memory: {} at its peak, {:.0} % of all steps",
                rank + 1,
                size(step.peak),
                share(step.peak, total)
            );
            found("memory", step, "", text, share(step.peak, total))
        })
        .collect()
}

fn slowdown(trail: &Trail) -> Vec<Finding> {
    let before: HashMap<&str, f64> = trail
        .previous
        .iter()
        .map(|s| (s.title.as_str(), s.elapsed))
        .collect();
    trail
        .steps
        .iter()
        .filter_map(|step| {
            let was = *before.get(step.title.as_str())?;
            (step.elapsed > was * SLOWER && step.elapsed - was > NOTICED).then(|| {
                let text = format!(
                    "took {:.3} s instead of {:.3} s last run ({:.1}× slower)",
                    step.elapsed,
                    was,
                    step.elapsed / was.max(f64::EPSILON)
                );
                found("slowdown", step, "", text, step.elapsed - was)
            })
        })
        .collect()
}

fn names(shape: &Shape) -> Vec<&str> {
    shape.columns.iter().map(|c| c.name.as_str()).collect()
}

fn columns(trail: &Trail) -> Vec<Finding> {
    trail
        .versions()
        .into_iter()
        .filter_map(|(step, shape, before)| {
            let before = before?;
            let (old, new) = (names(before), names(shape));
            let added: Vec<_> = new.iter().filter(|n| !old.contains(n)).copied().collect();
            let removed: Vec<_> = old.iter().filter(|n| !new.contains(n)).copied().collect();
            let retyped: Vec<_> = shape
                .columns
                .iter()
                .filter_map(|c| {
                    let was = before.column(&c.name)?;
                    (was.dtype != c.dtype)
                        .then(|| format!("{} {} → {}", c.name, was.dtype, c.dtype))
                })
                .collect();
            let parts: Vec<String> = [
                ("added", added.join(", ")),
                ("removed", removed.join(", ")),
                ("retyped", retyped.join(", ")),
            ]
            .into_iter()
            .filter(|(_, list)| !list.is_empty())
            .map(|(verb, list)| format!("{verb} {list}"))
            .collect();
            (!parts.is_empty()).then(|| {
                let weight = (added.len() + removed.len() + retyped.len()) as f64;
                found(
                    "columns",
                    step,
                    &shape.name,
                    format!("{}: {}", shape.name, parts.join("; ")),
                    weight,
                )
            })
        })
        .collect()
}

inventory::submit! { Probe("rows", "Rows dropped", 1, rows) }
inventory::submit! { Probe("nulls", "Missing values introduced", 2, nulls) }
inventory::submit! { Probe("infinite", "Infinite values introduced", 3, infinite) }
inventory::submit! { Probe("columns", "Columns changed", 4, columns) }
inventory::submit! { Probe("memory", "Heaviest blocks", 5, memory) }
inventory::submit! { Probe("slowdown", "Slower than the last run", 6, slowdown) }
