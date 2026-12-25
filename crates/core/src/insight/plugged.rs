use std::sync::RwLock;

use rhai::{Array, Dynamic, Map};
use serde_json::Value;

use super::{Chart, Detect, Frame, Insight};
use crate::plugin::{self, Plugin};

const POINT: &str = "detectors";
const SCORE: f64 = 0.5;

struct Contributed {
    plugin: &'static Plugin,
    id: String,
    title: String,
    function: String,
}

impl Detect for Contributed {
    fn id(&self) -> &str {
        &self.id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn detect(&self, frame: &Frame) -> Vec<Insight> {
        self.plugin
            .inspect(&self.function, frame.table)
            .map(|found| findings(&self.id, found))
            .unwrap_or_default()
    }
}

fn text(map: &Map, key: &str) -> String {
    map.get(key)
        .and_then(|value| value.clone().into_string().ok())
        .unwrap_or_default()
}

fn number(value: &Dynamic) -> Option<f64> {
    value
        .as_float()
        .ok()
        .or_else(|| value.as_int().ok().map(|n| n as f64))
}

fn list(map: &Map, key: &str) -> Array {
    map.get(key)
        .and_then(|value| value.clone().try_cast::<Array>())
        .unwrap_or_default()
}

fn nested(map: &Map, key: &str) -> Map {
    map.get(key)
        .and_then(|value| value.clone().try_cast::<Map>())
        .unwrap_or_default()
}

fn chart(map: &Map) -> Option<Chart> {
    let spec = nested(map, "chart");
    let family = text(&spec, "family");

    let bindings: Vec<(String, String)> = nested(&spec, "bindings")
        .iter()
        .filter_map(|(role, column)| Some((role.to_string(), column.clone().into_string().ok()?)))
        .collect();

    let bound: Vec<(&str, &str)> = bindings
        .iter()
        .map(|(role, column)| (role.as_str(), column.as_str()))
        .collect();

    let variant = Some(text(&spec, "variant")).filter(|v| !v.is_empty());
    let aggregate = text(&spec, "aggregate");

    (!family.is_empty() && !bound.is_empty()).then(|| {
        let made = Chart::new(&family, variant.as_deref().unwrap_or("basic"), &bound);

        match aggregate.is_empty() {
            true => made,
            false => made.aggregate(&aggregate),
        }
    })
}

fn finding(id: &str, map: &Map) -> Option<Insight> {
    let statement = text(map, "statement");

    if statement.is_empty() {
        return None;
    }

    let columns: Vec<String> = list(map, "columns")
        .into_iter()
        .filter_map(|column| column.into_string().ok())
        .collect();

    let named: Vec<&str> = columns.iter().map(String::as_str).collect();

    let rows: Vec<u32> = list(map, "rows")
        .iter()
        .filter_map(|row| u32::try_from(row.as_int().ok()?).ok())
        .collect();

    let numbers: Vec<(String, f64)> = nested(map, "numbers")
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), number(value)?)))
        .collect();

    let measured: Vec<(&str, f64)> = numbers
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();

    let score = map.get("score").and_then(number).unwrap_or(SCORE);
    let cited = rows.len();

    let found = Insight::new(id, &statement, &named, score)
        .says(statement)
        .tested(&text(map, "test"), &measured)
        .cites(rows, cited);

    Some(match chart(map) {
        Some(chart) => found.charted(chart),
        None => found,
    })
}

fn findings(id: &str, found: Dynamic) -> Vec<Insight> {
    found
        .try_cast::<Array>()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| item.try_cast::<Map>())
        .filter_map(|map| finding(id, &map))
        .collect()
}

static PLUGGED: RwLock<Vec<(usize, &'static dyn Detect)>> = RwLock::new(Vec::new());

fn made(plugin: &'static Plugin, item: &Value) -> &'static dyn Detect {
    let function = item["function"].as_str().unwrap_or_default();

    Box::leak(Box::new(Contributed {
        plugin,
        id: format!("{}.{function}", plugin.slug()),
        title: item["title"].as_str().unwrap_or(function).into(),
        function: function.into(),
    }))
}

pub(super) fn plugged() -> Vec<&'static dyn Detect> {
    plugin::contributions(POINT)
        .into_iter()
        .map(|(plugin, _, item)| {
            let key = std::ptr::from_ref(item) as usize;

            let known = PLUGGED
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, detector)| *detector);

            known.unwrap_or_else(|| {
                let detector = made(plugin, item);

                PLUGGED
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((key, detector));

                detector
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::findings;

    use crate::{
        insight::{all, insights, tests::table},
        plugin::{install, uninstall, Plugin, CODE, MANIFEST},
    };

    const PLUGIN: &str = r#"{
        "id": "watch",
        "name": "Watch",
        "version": "1.0.0",
        "contributes": {
            "detectors": [{ "title": "Negative amounts", "function": "negatives" }]
        }
    }"#;

    const SCRIPT: &str = r#"
fn negatives(table) {
    if !table.columns.contains("amount") { return []; }

    let rows = [];
    let at = 0;

    for value in table.column("amount") {
        if type_of(value) != "()" && value < 0.0 { rows.push(at); }
        at += 1;
    }

    if rows.is_empty() { return []; }

    [#{
        statement: `${rows.len()} payments have a negative amount`,
        score: 0.9,
        columns: ["amount"],
        rows: rows,
        test: "Sign check",
        numbers: #{ negative: rows.len() },
        chart: #{ family: "histogram", bindings: #{ values: "amount" } }
    }]
}
"#;

    #[test]
    fn a_plugin_adds_a_detector_whose_findings_rank_with_the_rest() {
        let folder =
            std::env::temp_dir().join(format!("sera-insight-plugin-{}", std::process::id()));

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MANIFEST), PLUGIN).unwrap();
        std::fs::write(folder.join(CODE), SCRIPT).unwrap();
        let plugin = install(Plugin::load(&folder).unwrap());
        let id = format!("{}.negatives", plugin.slug());
        let listed = all().into_iter().find(|d| d.id() == id).expect("listed");
        assert_eq!(listed.title(), "Negative amounts");

        let data = table(
            &["amount"],
            ["4", "-2", "5", "-1"].iter().map(|v| vec![v.to_string()]),
        );

        let found: Vec<_> = insights(&data)
            .into_iter()
            .filter(|i| i.detector == id)
            .collect();

        assert_eq!(found.len(), 1);
        let negative = &found[0];
        assert_eq!((negative.score, negative.rows.clone()), (0.9, vec![1, 3]));
        assert_eq!(negative.statement, "2 payments have a negative amount");
        assert_eq!(negative.numbers[0].name, "negative");
        assert_eq!(negative.chart.as_ref().unwrap().family, "histogram");
        uninstall(&plugin.manifest.id);
        assert!(all().iter().all(|d| d.id() != id));
    }

    #[test]
    fn findings_need_a_statement_and_default_to_a_middle_score() {
        let returned = rhai::Engine::new()
            .eval::<rhai::Dynamic>(r#"[#{ score: 0.2 }, #{ statement: "kept", rows: [-1, 4] }, 7]"#)
            .unwrap();

        let found = findings("watch.kept", returned);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].score, found[0].rows.clone()), (0.5, vec![4]));
        assert!(findings("watch.none", rhai::Dynamic::UNIT).is_empty());
    }
}
