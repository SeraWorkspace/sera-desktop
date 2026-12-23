mod kinds;
mod probes;

use std::collections::HashMap;

use serde_json::Value;

pub use kinds::{all as kinds, classify, Kind, GENERIC};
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
    pub rows: u64,
    pub bytes: u64,
    pub duplicates: Option<u64>,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub kind: &'static Kind,
    pub elapsed: f64,
    pub peak: u64,
    pub inputs: Vec<String>,
    pub output: Option<Shape>,
    pub error: Option<String>,
    pub via: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub probe: &'static str,
    pub node: String,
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

fn list<T>(value: &Value, key: &str, parse: fn(&Value) -> T) -> Vec<T> {
    value[key]
        .as_array()
        .map(|items| items.iter().map(parse).collect())
        .unwrap_or_default()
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
    pub fn parse(value: &Value) -> Option<Self> {
        value.get("columns")?;
        Some(Self {
            rows: count(value, "rows"),
            bytes: count(value, "bytes"),
            duplicates: value["duplicates"].as_u64(),
            columns: list(value, "columns", Column::parse),
        })
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }
}

impl Node {
    pub fn parse(value: &Value) -> Option<Self> {
        let id = value["node"].as_str()?.to_owned();
        let label = Some(text(value, "label"))
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| id.clone());
        let error = value["error"]["message"].as_str().map(|message| {
            let name = value["error"]["name"].as_str().unwrap_or("Error");
            format!("{name}: {message}")
        });
        Some(Self {
            label,
            kind: classify(value["role"].as_str()?, &text(value, "name")),
            elapsed: value["elapsed"].as_f64().unwrap_or_default(),
            peak: count(value, "peak"),
            inputs: value["inputs"]
                .as_array()
                .map(|ids| {
                    ids.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            output: Shape::parse(&value["output"]),
            error,
            via: value["via"].as_str().map(str::to_owned),
            id,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Trail {
    pub nodes: Vec<Node>,
    pub previous: Vec<Node>,
    at: HashMap<String, usize>,
}

impl Trail {
    pub fn parse(nodes: &[Value], previous: &[Value]) -> Self {
        let nodes: Vec<Node> = nodes.iter().filter_map(Node::parse).collect();
        let at = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.clone(), index))
            .collect();
        Self {
            nodes,
            previous: previous.iter().filter_map(Node::parse).collect(),
            at,
        }
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.at.get(id).map(|&index| &self.nodes[index])
    }

    pub fn tables<'a>(&'a self, node: &'a Node) -> impl Iterator<Item = &'a Shape> + 'a {
        node.inputs
            .iter()
            .filter_map(|id| self.node(id)?.output.as_ref())
    }

    pub fn before<'a>(&'a self, node: &'a Node) -> Option<&'a Shape> {
        self.tables(node).next()
    }

    pub fn versions(&self) -> Vec<(&Node, &Shape, Option<&Shape>)> {
        self.nodes
            .iter()
            .filter_map(|node| Some((node, node.output.as_ref()?, self.before(node))))
            .collect()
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

    fn table(rows: u64, duplicates: u64, columns: &[(&str, &str, u64, u64)]) -> Value {
        json!({
            "rows": rows,
            "bytes": rows * 64,
            "duplicates": duplicates,
            "columns": columns.iter().map(|(n, d, nulls, inf)| json!({ "name": n, "dtype": d, "nulls": nulls, "infinite": inf })).collect::<Vec<_>>(),
        })
    }

    fn node(
        id: &str,
        role: &str,
        name: &str,
        inputs: &[&str],
        output: Value,
        cost: (f64, u64),
    ) -> Value {
        json!({ "node": id, "role": role, "name": name, "label": id, "inputs": inputs, "output": output, "elapsed": cost.0, "peak": cost.1 })
    }

    fn nodes() -> Vec<Value> {
        let base = [("region", "object", 0, 0), ("sales", "float64", 1, 0)];
        let clean = [("region", "object", 0, 0), ("sales", "float64", 0, 0)];
        let ratio = [
            ("region", "object", 0, 0),
            ("sales", "float64", 0, 0),
            ("ratio", "float64", 0, 1),
        ];
        let merged = [
            ("region", "category", 0, 0),
            ("sales", "float64", 2, 0),
            ("ratio", "float64", 0, 1),
        ];
        vec![
            node("in:df", "source", "df", &[], table(4, 0, &base), (0.0, 0)),
            node(
                "a.0",
                "call",
                "dropna",
                &["in:df"],
                table(3, 0, &clean),
                (0.01, 1 << 20),
            ),
            node(
                "a.1",
                "operator",
                "truediv",
                &["a.0"],
                table(3, 0, &[("ratio", "float64", 0, 1)]),
                (0.002, 1 << 10),
            ),
            node(
                "a.2",
                "store",
                "=",
                &["a.0", "a.1"],
                table(3, 0, &ratio),
                (0.2, 4 << 20),
            ),
            node(
                "b.0",
                "call",
                "merge",
                &["a.2"],
                table(5, 2, &merged),
                (0.01, 2 << 20),
            ),
            node(
                "b.1",
                "call",
                "head",
                &["b.0"],
                table(2, 0, &merged),
                (0.001, 0),
            ),
            json!({ "node": "c.0", "role": "call", "name": "boom", "inputs": ["b.1"], "error": { "name": "ValueError", "message": "bad" } }),
        ]
    }

    fn texts(trail: &Trail, probe: &str) -> Vec<(String, String)> {
        trail
            .findings()
            .into_iter()
            .filter(|(p, _)| p.id() == probe)
            .flat_map(|(_, found)| found)
            .map(|f| (f.node, f.text))
            .collect()
    }

    fn pair(node: &str, text: &str) -> (String, String) {
        (node.to_owned(), text.to_owned())
    }

    #[test]
    fn points_at_the_operation_that_changed_the_data() {
        let trail = Trail::parse(&nodes(), &[]);
        assert_eq!(trail.nodes.len(), 7);
        assert_eq!(trail.node("a.2").unwrap().kind.id(), "derive");
        assert_eq!(
            texts(&trail, "rows"),
            vec![pair("a.0", "lost 1 of 4 rows (25.0 %), 3 left")]
        );
        assert_eq!(
            texts(&trail, "infinite"),
            vec![pair("a.1", "ratio gets its first 1 infinite values")]
        );
        assert_eq!(
            texts(&trail, "nulls"),
            vec![
                pair("in:df", "sales arrives with 1 missing values"),
                pair("b.0", "sales gets its first 2 missing values")
            ]
        );
        assert_eq!(
            texts(&trail, "duplicates"),
            vec![pair("b.0", "2 duplicate rows appear")]
        );
        assert_eq!(
            texts(&trail, "types"),
            vec![pair("b.0", "retyped region object → category")]
        );
        assert!(texts(&trail, "columns").is_empty());
        assert_eq!(texts(&trail, "memory")[0].0, "a.2");
        assert_eq!(
            texts(&trail, "errors"),
            vec![pair("c.0", "ValueError: bad")]
        );
        assert!(texts(&trail, "slowdown").is_empty());
    }

    #[test]
    fn compares_timings_with_the_previous_run() {
        let mut faster = nodes();
        faster[3]["elapsed"] = json!(0.05);
        let trail = Trail::parse(&nodes(), &faster);
        let slow = texts(&trail, "slowdown");
        assert_eq!(slow.len(), 1);
        assert_eq!(slow[0].0, "a.2");
        assert!(slow[0].1.contains("4.0× slower"));
        let ids: Vec<_> = probes().map(Probe::id).collect();
        let expected = [
            "rows",
            "nulls",
            "infinite",
            "duplicates",
            "columns",
            "types",
            "memory",
            "slowdown",
            "errors",
        ];
        assert!(expected.iter().all(|id| ids.contains(id)));
    }
}
