use std::collections::BTreeMap;

use serde_json::{json, Value};

pub const REPEATS: usize = 3;
pub const GROWTH: i64 = 1 << 20;
pub const OBJECTS: i64 = 100;
pub const CHANGES: usize = 3;
pub const FLOOR: i64 = 64 << 10;

pub struct Detector(pub &'static str, pub fn(&[Value]) -> Vec<Value>);

inventory::collect!(Detector);

impl Detector {
    pub fn find(&self, steps: &[Value]) -> Vec<Value> {
        (self.1)(steps)
            .into_iter()
            .map(|mut leak| {
                leak["detector"] = json!(self.0);
                leak
            })
            .collect()
    }
}

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or_default()
}

fn groups(steps: &[Value]) -> Vec<Vec<&Value>> {
    steps
        .iter()
        .filter(|step| step["ok"] == true)
        .fold(BTreeMap::<&str, Vec<&Value>>::new(), |mut found, step| {
            found
                .entry(step["digest"].as_str().unwrap_or_default())
                .or_default()
                .push(step);
            found
        })
        .into_values()
        .filter(|runs| runs.len() >= REPEATS)
        .collect()
}

fn cell(runs: &[&Value], grown: i64) -> Value {
    let last = runs[runs.len() - 1];
    json!({
        "cell": last["label"],
        "count": last["count"],
        "runs": runs.len(),
        "grown": grown,
    })
}

fn cells(steps: &[Value]) -> Vec<Value> {
    groups(steps)
        .into_iter()
        .filter(|runs| {
            runs[1..]
                .iter()
                .all(|step| number(&step["delta"]) >= GROWTH)
        })
        .map(|runs| {
            let grown = runs[1..].iter().map(|step| number(&step["delta"])).sum();
            cell(&runs, grown)
        })
        .collect()
}

fn types(steps: &[Value]) -> Vec<Value> {
    groups(steps)
        .into_iter()
        .flat_map(|runs| {
            let again = &runs[1..];
            let named = again[0]["types"]
                .as_object()
                .map(|types| types.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            named
                .into_iter()
                .filter(|name| {
                    again
                        .iter()
                        .all(|step| number(&step["types"][name]) >= OBJECTS)
                })
                .map(|name| {
                    let grown = again.iter().map(|step| number(&step["types"][&name])).sum();
                    let mut leak = cell(&runs, grown);
                    leak["subject"] = json!(name);
                    leak
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn sizes<'a>(steps: &'a [Value]) -> BTreeMap<&'a str, Vec<i64>> {
    steps
        .iter()
        .filter_map(|step| step["objects"].as_object())
        .flat_map(|objects| objects.iter())
        .fold(
            BTreeMap::<&str, Vec<i64>>::new(),
            |mut found, (name, size)| {
                let seen = found.entry(name.as_str()).or_default();
                let size = number(size);
                if seen.last() != Some(&size) {
                    seen.push(size);
                }
                found
            },
        )
}

fn objects(steps: &[Value]) -> Vec<Value> {
    sizes(steps)
        .into_iter()
        .filter(|(_, seen)| seen.len() > CHANGES)
        .filter_map(|(name, seen)| {
            let tail = &seen[seen.len() - CHANGES - 1..];
            let growing = tail.windows(2).all(|pair| pair[1] > pair[0]);
            let grown = tail[CHANGES] - tail[0];
            (growing && grown >= FLOOR).then(|| {
                json!({ "subject": name, "from": tail[0], "to": tail[CHANGES], "grown": grown, "runs": CHANGES })
            })
        })
        .collect()
}

inventory::submit! { Detector("cell", cells) }
inventory::submit! { Detector("type", types) }
inventory::submit! { Detector("object", objects) }

pub fn detectors() -> impl Iterator<Item = &'static Detector> {
    inventory::iter::<Detector>.into_iter()
}

pub fn leaks(steps: &[Value]) -> Vec<Value> {
    let mut found: Vec<Value> = detectors()
        .flat_map(|detector| detector.find(steps))
        .collect();
    found.sort_by_key(|leak| std::cmp::Reverse(number(&leak["grown"])));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(count: u64, digest: &str, delta: i64, size: i64, made: i64) -> Value {
        json!({
            "count": count,
            "digest": digest,
            "label": format!("cell {digest}"),
            "delta": delta,
            "ok": true,
            "objects": { "rows": size, "steady": 10 },
            "types": { "Row": made, "dict": 2 },
        })
    }

    #[test]
    fn finds_cells_types_and_objects_that_keep_growing() {
        let steps = vec![
            step(1, "load", 40 << 20, 1 << 20, 5000),
            step(2, "load", 8 << 20, 2 << 20, 5000),
            step(3, "load", 8 << 20, 3 << 20, 5000),
            step(4, "plot", 1 << 10, 4 << 20, 3),
        ];
        let found = leaks(&steps);
        let detectors: Vec<_> = found
            .iter()
            .map(|leak| leak["detector"].as_str().unwrap())
            .collect();
        assert_eq!(detectors, ["cell", "object", "type"]);
        assert_eq!(found[0]["grown"], 16 << 20);
        assert_eq!(found[0]["runs"], 3);
        assert_eq!(found[1]["subject"], "rows");
        assert_eq!(found[1]["grown"], 3 << 20);
        assert_eq!(
            (found[2]["subject"].as_str(), found[2]["grown"].as_i64()),
            (Some("Row"), Some(10000))
        );
    }

    #[test]
    fn steady_reruns_and_failed_runs_are_not_leaks() {
        let mut steps = vec![
            step(1, "load", 40 << 20, 1 << 20, 5000),
            step(2, "load", 0, 1 << 20, 0),
            step(3, "load", 2 << 20, 1 << 20, 0),
        ];
        assert!(leaks(&steps).is_empty());
        steps.extend([
            step(4, "grow", 2 << 20, 0, 900),
            step(5, "grow", 2 << 20, 0, 900),
        ]);
        steps.push(json!({ "count": 6, "digest": "grow", "delta": 9 << 20, "ok": false }));
        assert!(leaks(&steps).is_empty());
        assert_eq!(detectors().count(), 3);
    }
}
