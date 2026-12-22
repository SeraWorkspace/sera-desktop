mod probes;

use std::collections::HashMap;

use serde_json::Value;

pub use probes::all as probes;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    pub name: String,
    pub dtype: String,
    pub nulls: u64,
    pub infinite: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub name: String,
    pub rows: u64,
    pub bytes: u64,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub index: usize,
    pub title: String,
    pub key: String,
    pub elapsed: f64,
    pub peak: u64,
    pub reads: Vec<String>,
    pub frames: Vec<Shape>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub probe: &'static str,
    pub step: usize,
    pub frame: String,
    pub text: String,
    pub weight: f64,
}

pub struct Probe(
    pub &'static str,
    pub &'static str,
    pub u32,
    pub fn(&Trail) -> Vec<Finding>,
);

inventory::collect!(Probe);

impl Probe {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn run(&self, trail: &Trail) -> Vec<Finding> {
        (self.3)(trail)
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

fn count(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or_default()
}

impl Column {
    fn parse(value: &Value) -> Self {
        Self {
            name: text(value, "name"),
            dtype: text(value, "dtype"),
            nulls: count(value, "nulls"),
            infinite: count(value, "infinite"),
        }
    }
}

impl Shape {
    pub fn parse(value: &Value) -> Self {
        Self {
            name: text(value, "name"),
            rows: count(value, "rows"),
            bytes: count(value, "bytes"),
            columns: list(value, "columns", Column::parse),
        }
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }
}

fn list<T>(value: &Value, key: &str, parse: fn(&Value) -> T) -> Vec<T> {
    value[key]
        .as_array()
        .map(|items| items.iter().map(parse).collect())
        .unwrap_or_default()
}

impl Step {
    pub fn parse(value: &Value) -> Option<Self> {
        Some(Self {
            index: value["index"].as_u64()? as usize,
            title: text(value, "title"),
            key: text(value, "key"),
            elapsed: value["elapsed"].as_f64().unwrap_or_default(),
            peak: count(&value["memory"], "peak"),
            reads: list(value, "reads", |port| text(port, "name")),
            frames: list(value, "frames", Shape::parse),
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Trail {
    pub given: Vec<Shape>,
    pub steps: Vec<Step>,
    pub previous: Vec<Step>,
}

impl Trail {
    pub fn parse(lines: &[Value], previous: &[Value]) -> Self {
        let given = lines
            .iter()
            .find(|line| line.get("plan").is_some())
            .map(|plan| list(plan, "given", Shape::parse))
            .unwrap_or_default();
        Self {
            given,
            steps: lines.iter().filter_map(Step::parse).collect(),
            previous: previous.iter().filter_map(Step::parse).collect(),
        }
    }

    pub fn versions(&self) -> Vec<(&Step, &Shape, Option<&Shape>)> {
        let mut last: HashMap<&str, &Shape> =
            self.given.iter().map(|g| (g.name.as_str(), g)).collect();
        let mut found = Vec::new();
        for step in &self.steps {
            for shape in &step.frames {
                found.push((step, shape, last.get(shape.name.as_str()).copied()));
            }
            for shape in &step.frames {
                last.insert(&shape.name, shape);
            }
        }
        found
    }

    pub fn source<'a>(&'a self, step: &'a Step) -> Option<&'a Shape> {
        let mut last: HashMap<&str, &Shape> =
            self.given.iter().map(|g| (g.name.as_str(), g)).collect();
        for earlier in self.steps.iter().take_while(|s| s.index < step.index) {
            for shape in &earlier.frames {
                last.insert(&shape.name, shape);
            }
        }
        step.reads
            .iter()
            .find_map(|name| last.get(name.as_str()).copied())
    }

    pub fn findings(&self) -> Vec<(&'static Probe, Vec<Finding>)> {
        let mut all: Vec<_> = probes()
            .map(|probe| (probe, probe.run(self)))
            .filter(|(_, found)| !found.is_empty())
            .collect();
        all.sort_by_key(|(probe, _)| probe.2);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(name: &str, rows: u64, columns: &[(&str, &str, u64, u64)]) -> Value {
        json!({
            "name": name,
            "rows": rows,
            "bytes": rows * 64,
            "columns": columns.iter().map(|(n, d, nulls, inf)| json!({ "name": n, "dtype": d, "nulls": nulls, "infinite": inf })).collect::<Vec<_>>(),
        })
    }

    fn step(
        index: usize,
        title: &str,
        elapsed: f64,
        peak: u64,
        reads: &[&str],
        frames: Vec<Value>,
    ) -> Value {
        json!({
            "index": index,
            "title": title,
            "key": format!("k{index}"),
            "elapsed": elapsed,
            "memory": { "peak": peak, "delta": 0 },
            "reads": reads.iter().map(|n| json!({ "name": n, "type": "pandas.DataFrame" })).collect::<Vec<_>>(),
            "frames": frames,
        })
    }

    fn lines() -> Vec<Value> {
        let base = [("region", "object", 0, 0), ("sales", "float64", 1, 0)];
        vec![
            json!({ "plan": [], "given": [frame("df", 4, &base)] }),
            step(
                0,
                "Clean",
                0.01,
                1 << 20,
                &["df"],
                vec![frame(
                    "df",
                    3,
                    &[("region", "object", 0, 0), ("sales", "float64", 0, 0)],
                )],
            ),
            step(
                1,
                "Ratio",
                0.2,
                4 << 20,
                &["df"],
                vec![frame(
                    "df",
                    3,
                    &[
                        ("region", "object", 0, 0),
                        ("sales", "float64", 0, 0),
                        ("ratio", "float64", 0, 1),
                    ],
                )],
            ),
            step(
                2,
                "Big",
                0.01,
                2 << 20,
                &["df"],
                vec![frame(
                    "top",
                    2,
                    &[("region", "category", 0, 0), ("sales", "float64", 2, 0)],
                )],
            ),
        ]
    }

    fn texts(trail: &Trail, probe: &str) -> Vec<(usize, String)> {
        trail
            .findings()
            .into_iter()
            .filter(|(p, _)| p.id() == probe)
            .flat_map(|(_, found)| found)
            .map(|f| (f.step, f.text))
            .collect()
    }

    #[test]
    fn explains_row_drops_and_where_bad_values_appear() {
        let trail = Trail::parse(&lines(), &[]);
        assert_eq!(trail.steps.len(), 3);
        assert_eq!(
            texts(&trail, "rows"),
            vec![
                (0, "df lost 1 of 4 rows (25.0 %), 3 left".to_owned()),
                (
                    2,
                    "top keeps 2 of the 3 rows of df (33.3 % dropped)".to_owned()
                )
            ]
        );
        assert_eq!(
            texts(&trail, "infinite"),
            vec![(1, "df.ratio gets its first 1 infinite values".to_owned())]
        );
        assert_eq!(
            texts(&trail, "nulls"),
            vec![(2, "top.sales gets its first 2 missing values".to_owned())]
        );
        assert_eq!(
            texts(&trail, "columns"),
            vec![(1, "df: added ratio".to_owned())]
        );
        assert_eq!(texts(&trail, "memory")[0].0, 1);
        assert!(texts(&trail, "slowdown").is_empty());
    }

    #[test]
    fn compares_timings_with_the_previous_run() {
        let mut faster = lines();
        faster[2]["elapsed"] = json!(0.05);
        let trail = Trail::parse(&lines(), &faster);
        let slow = texts(&trail, "slowdown");
        assert_eq!(slow.len(), 1);
        assert_eq!(slow[0].0, 1);
        assert!(slow[0].1.contains("4.0× slower"));
        let ids: Vec<_> = probes().map(Probe::id).collect();
        assert!(
            ["rows", "nulls", "infinite", "columns", "memory", "slowdown"]
                .iter()
                .all(|id| ids.contains(id))
        );
    }
}
