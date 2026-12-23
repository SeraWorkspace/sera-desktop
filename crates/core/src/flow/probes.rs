use std::collections::HashMap;

use super::{Column, Finding, Node, Probe, Shape, Trail};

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

fn found(probe: &'static str, node: &Node, text: String, weight: f64) -> Finding {
    Finding {
        probe,
        node: node.id.clone(),
        text,
        weight,
    }
}

fn checked<'a>(
    trail: &'a Trail,
    probe: &'static str,
) -> impl Iterator<Item = (&'a Node, &'a Shape, Option<&'a Shape>)> + 'a {
    trail
        .versions()
        .into_iter()
        .filter(move |(node, _, _)| node.via.is_none() && !node.kind.expects(probe))
}

fn rows(trail: &Trail) -> Vec<Finding> {
    checked(trail, "rows")
        .filter_map(|(node, shape, before)| {
            let from = before?.rows;
            let gone = from.checked_sub(shape.rows).filter(|gone| *gone > 0)?;
            let text = format!(
                "lost {gone} of {from} rows ({:.1} %), {} left",
                share(gone, from),
                shape.rows
            );
            Some(found("rows", node, text, share(gone, from)))
        })
        .collect()
}

fn had(
    trail: &Trail,
    node: &Node,
    before: Option<&Shape>,
    name: &str,
    count: fn(&Column) -> u64,
) -> u64 {
    before
        .and_then(|b| b.column(name))
        .map(count)
        .unwrap_or_else(|| {
            trail
                .tables(node)
                .filter_map(|table| match table.columns.as_slice() {
                    [only] => Some(count(only)),
                    _ => table.column(name).map(count),
                })
                .max()
                .unwrap_or_default()
        })
}

fn rise(
    probe: &'static str,
    noun: &'static str,
    trail: &Trail,
    count: fn(&Column) -> u64,
) -> Vec<Finding> {
    checked(trail, probe)
        .flat_map(|(node, shape, before)| {
            shape.columns.iter().filter_map(move |column| {
                let had = had(trail, node, before, &column.name, count);
                let now = count(column);
                (now > had).then(|| {
                    let name = &column.name;
                    let text = match (had, node.inputs.is_empty()) {
                        (0, true) => format!("{name} arrives with {now} {noun}"),
                        (0, false) => format!("{name} gets its first {now} {noun}"),
                        _ => format!("{name} goes from {had} to {now} {noun}"),
                    };
                    found(probe, node, text, share(now - had, shape.rows.max(1)))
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

fn duplicates(trail: &Trail) -> Vec<Finding> {
    checked(trail, "duplicates")
        .filter(|(_, shape, before)| {
            shape.columns.len() > 1
                && before.map_or(true, |b| shape.columns.len() >= b.columns.len())
        })
        .filter_map(|(node, shape, before)| {
            let now = shape.duplicates?;
            let had = before.and_then(|b| b.duplicates).unwrap_or_default();
            (now > had).then(|| {
                let text = match (had, before.is_none()) {
                    (0, true) => format!("arrives with {now} duplicate rows"),
                    (0, false) => format!("{now} duplicate rows appear"),
                    _ => format!("duplicate rows go from {had} to {now}"),
                };
                found(
                    "duplicates",
                    node,
                    text,
                    share(now - had, shape.rows.max(1)),
                )
            })
        })
        .collect()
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
    let total: u64 = trail.nodes.iter().map(|n| n.peak).sum();
    let mut heavy: Vec<&Node> = trail.nodes.iter().filter(|n| n.peak > 0).collect();
    heavy.sort_by_key(|node| std::cmp::Reverse(node.peak));
    heavy
        .into_iter()
        .take(HEAVIEST)
        .enumerate()
        .map(|(rank, node)| {
            let text = format!(
                "#{} by memory: {} at its peak, {:.0} % of all operations",
                rank + 1,
                size(node.peak),
                share(node.peak, total)
            );
            found("memory", node, text, share(node.peak, total))
        })
        .collect()
}

fn slowdown(trail: &Trail) -> Vec<Finding> {
    let before: HashMap<&str, f64> = trail
        .previous
        .iter()
        .map(|n| (n.id.as_str(), n.elapsed))
        .collect();
    trail
        .nodes
        .iter()
        .filter_map(|node| {
            let was = *before.get(node.id.as_str())?;
            (node.elapsed > was * SLOWER && node.elapsed - was > NOTICED).then(|| {
                let text = format!(
                    "took {:.3} s instead of {:.3} s last run ({:.1}× slower)",
                    node.elapsed,
                    was,
                    node.elapsed / was.max(f64::EPSILON)
                );
                found("slowdown", node, text, node.elapsed - was)
            })
        })
        .collect()
}

fn names(shape: &Shape) -> Vec<&str> {
    shape.columns.iter().map(|c| c.name.as_str()).collect()
}

fn columns(trail: &Trail) -> Vec<Finding> {
    checked(trail, "columns")
        .filter_map(|(node, shape, before)| {
            let (old, new) = (names(before?), names(shape));
            let added: Vec<_> = new.iter().filter(|n| !old.contains(n)).copied().collect();
            let removed: Vec<_> = old.iter().filter(|n| !new.contains(n)).copied().collect();
            let parts: Vec<String> = [("added", added.join(", ")), ("removed", removed.join(", "))]
                .into_iter()
                .filter(|(_, list)| !list.is_empty())
                .map(|(verb, list)| format!("{verb} {list}"))
                .collect();
            (!parts.is_empty()).then(|| {
                let weight = (added.len() + removed.len()) as f64;
                found("columns", node, parts.join("; "), weight)
            })
        })
        .collect()
}

fn types(trail: &Trail) -> Vec<Finding> {
    checked(trail, "types")
        .filter_map(|(node, shape, before)| {
            let before = before?;
            let retyped: Vec<String> = shape
                .columns
                .iter()
                .filter_map(|c| {
                    let was = before.column(&c.name)?;
                    (was.dtype != c.dtype)
                        .then(|| format!("{} {} → {}", c.name, was.dtype, c.dtype))
                })
                .collect();
            (!retyped.is_empty()).then(|| {
                let weight = retyped.len() as f64;
                found(
                    "types",
                    node,
                    format!("retyped {}", retyped.join(", ")),
                    weight,
                )
            })
        })
        .collect()
}

fn errors(trail: &Trail) -> Vec<Finding> {
    trail
        .nodes
        .iter()
        .filter_map(|node| Some(found("errors", node, node.error.clone()?, 100.0)))
        .collect()
}

inventory::submit! { Probe("errors", "Failed operations", 0, errors) }
inventory::submit! { Probe("rows", "Rows dropped", 1, rows) }
inventory::submit! { Probe("nulls", "Missing values introduced", 2, nulls) }
inventory::submit! { Probe("infinite", "Infinite values introduced", 3, infinite) }
inventory::submit! { Probe("duplicates", "Duplicate rows introduced", 4, duplicates) }
inventory::submit! { Probe("columns", "Columns added or removed", 5, columns) }
inventory::submit! { Probe("types", "Columns retyped", 6, types) }
inventory::submit! { Probe("memory", "Heaviest operations", 7, memory) }
inventory::submit! { Probe("slowdown", "Slower than the last run", 8, slowdown) }
