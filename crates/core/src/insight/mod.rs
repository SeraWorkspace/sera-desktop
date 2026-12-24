mod change;
mod concentration;
mod correlation;
mod duplicate;
mod frame;
mod missing;
mod outlier;
mod plugged;
mod season;
mod segment;
mod shape;
mod shift;
mod trend;
mod words;

use std::{collections::BTreeMap, sync::RwLock};

use serde::Serialize;

use crate::{cache::Fingerprint, pool, store::Table};

pub use frame::{Frame, Labels, Lane, Series, Timeline};
pub use words::{number, percent};

pub const ROWS: usize = 1_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Number {
    pub name: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chart {
    pub family: String,
    pub variant: String,
    pub bindings: BTreeMap<String, String>,
    pub aggregate: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grain: Option<String>,
}

impl Chart {
    pub fn new(family: &str, variant: &str, bindings: &[(&str, &str)]) -> Self {
        Self {
            family: family.into(),
            variant: variant.into(),
            bindings: bindings
                .iter()
                .map(|(role, column)| (role.to_string(), column.to_string()))
                .collect(),
            aggregate: "sum".into(),
            grain: None,
        }
    }

    pub fn aggregate(mut self, aggregate: &str) -> Self {
        self.aggregate = aggregate.into();
        self
    }

    pub fn grain(mut self, grain: &str) -> Self {
        self.grain = Some(grain.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Figure {
    pub family: String,
    pub labels: Vec<String>,
    pub values: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Insight {
    pub detector: String,
    pub key: String,
    pub score: f64,
    pub statement: String,
    pub test: String,
    pub numbers: Vec<Number>,
    pub columns: Vec<String>,
    pub rows: Vec<u32>,
    pub cited: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart: Option<Chart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure: Option<Figure>,
}

impl Insight {
    pub fn new(detector: &str, topic: &str, columns: &[&str], score: f64) -> Self {
        Self {
            detector: detector.into(),
            key: Fingerprint::of(&(detector, topic, columns)).to_string(),
            score: score.clamp(0.0, 1.0),
            statement: String::new(),
            test: String::new(),
            numbers: Vec::new(),
            columns: columns.iter().map(|c| c.to_string()).collect(),
            rows: Vec::new(),
            cited: 0,
            chart: None,
            figure: None,
        }
    }

    pub fn says(mut self, statement: String) -> Self {
        self.statement = statement;
        self
    }

    pub fn tested(mut self, test: &str, numbers: &[(&str, f64)]) -> Self {
        self.test = test.into();

        self.numbers = numbers
            .iter()
            .map(|(name, value)| Number {
                name: name.to_string(),
                value: *value,
            })
            .collect();

        self
    }

    pub fn cites(mut self, mut rows: Vec<u32>, cited: usize) -> Self {
        rows.truncate(ROWS);
        self.rows = rows;
        self.cited = cited;
        self
    }

    pub fn charted(mut self, chart: Chart) -> Self {
        self.chart = Some(chart);
        self
    }

    pub fn drawn(mut self, family: &str, labels: Vec<String>, values: Vec<f64>) -> Self {
        self.figure = Some(Figure {
            family: family.into(),
            labels,
            values,
        });

        self
    }
}

pub trait Detect: Sync + Send {
    fn id(&self) -> &str;
    fn title(&self) -> &str;
    fn detect(&self, frame: &Frame) -> Vec<Insight>;
}

pub struct Detector(
    pub &'static str,
    pub &'static str,
    pub fn(&Frame) -> Vec<Insight>,
);

impl Detect for Detector {
    fn id(&self) -> &str {
        self.0
    }

    fn title(&self) -> &str {
        self.1
    }

    fn detect(&self, frame: &Frame) -> Vec<Insight> {
        (self.2)(frame)
    }
}

inventory::collect!(Detector);

static INSTALLED: RwLock<Vec<&'static dyn Detect>> = RwLock::new(Vec::new());

pub fn install(detector: Box<dyn Detect>) {
    let leaked: &'static dyn Detect = Box::leak(detector);
    let mut installed = INSTALLED.write().unwrap_or_else(|e| e.into_inner());
    installed.retain(|d| d.id() != leaked.id());
    installed.push(leaked);
}

pub fn uninstall(id: &str) {
    INSTALLED
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|d| d.id() != id);
}

pub fn all() -> Vec<&'static dyn Detect> {
    let mut all: Vec<&'static dyn Detect> = inventory::iter::<Detector>
        .into_iter()
        .map(|d| d as &'static dyn Detect)
        .collect();

    all.sort_by(|a, b| a.id().cmp(b.id()));
    all.extend(plugged::plugged());

    all.extend(
        INSTALLED
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );

    all
}

pub fn find(id: &str) -> Option<&'static dyn Detect> {
    all().into_iter().find(|d| d.id() == id)
}

pub fn rank(mut found: Vec<Insight>) -> Vec<Insight> {
    found.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.key.cmp(&b.key)));
    found.dedup_by(|a, b| a.key == b.key);
    found
}

pub fn run(detector: &dyn Detect, frame: &Frame) -> Vec<Insight> {
    rank(detector.detect(frame))
}

pub fn insights(table: &Table) -> Vec<Insight> {
    let frame = Frame::new(table);
    let detectors = all();
    rank(pool::map(&detectors, |d| d.detect(&frame)).concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    pub(super) fn table(names: &[&str], rows: impl Iterator<Item = Vec<String>>) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.for_each(|row| builder.push_row(row));
        builder.finish()
    }

    struct Planted;

    impl Detect for Planted {
        fn id(&self) -> &str {
            "planted"
        }

        fn title(&self) -> &str {
            "Planted"
        }

        fn detect(&self, frame: &Frame) -> Vec<Insight> {
            vec![Insight::new("planted", "rows", &[], 0.01).says(format!("{} rows", frame.rows))]
        }
    }

    #[test]
    fn every_detector_is_listed_once_with_a_title() {
        let ids: Vec<_> = inventory::iter::<Detector>
            .into_iter()
            .map(|d| d.id())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();

        assert_eq!(
            ids,
            [
                "change",
                "concentration",
                "correlation",
                "duplicate",
                "missing",
                "outlier",
                "season",
                "segment",
                "shape",
                "shift",
                "trend"
            ]
        );

        assert!(all().iter().all(|d| !d.title().is_empty()));
    }

    #[test]
    fn installed_detectors_join_the_registry_and_leave_it() {
        install(Box::new(Planted));
        let data = table(&["a"], (0..3).map(|i| vec![i.to_string()]));
        let found = run(find("planted").unwrap(), &Frame::new(&data));
        assert_eq!(found[0].statement, "3 rows");
        uninstall("planted");
        assert!(find("planted").is_none());
    }

    #[test]
    fn ranks_by_score_then_key_and_keeps_keys_stable() {
        let a = Insight::new("x", "a", &["c"], 0.5);
        let b = Insight::new("x", "b", &["c"], 0.9);
        let c = Insight::new("x", "a", &["c"], 0.5);
        assert_eq!(a.key, c.key);
        assert_ne!(a.key, b.key);
        let ranked = rank(vec![a.clone(), b.clone(), c]);
        assert_eq!(ranked, vec![b, a]);
        assert_eq!(Insight::new("x", "y", &[], 7.0).score, 1.0);
    }

    #[test]
    fn finds_planted_facts_and_gives_the_same_answer_twice() {
        let data = table(
            &["day", "region", "revenue", "cost", "latency"],
            (0..720).map(|i| {
                let month = 1 + (i / 30) % 12;
                let year = 2022 + i / 360;
                let region = ["north", "south", "east", "west", "central"][i % 5];
                let base = 100.0 + i as f64 * 0.5 + if region == "west" { 400.0 } else { 0.0 };
                let revenue = base;

                vec![
                    format!("{year}-{month:02}-{:02}", 1 + i % 28),
                    region.into(),
                    revenue.to_string(),
                    (revenue * 0.6 + 3.0).to_string(),
                    if i == 333 {
                        "90000".into()
                    } else {
                        ((i * 31) % 17).to_string()
                    },
                ]
            }),
        );

        let found = insights(&data);
        let detectors: Vec<_> = found.iter().map(|i| i.detector.as_str()).collect();

        ["outlier", "correlation", "segment"]
            .iter()
            .for_each(|d| assert!(detectors.contains(d), "{d} missing from {detectors:?}"));

        assert!(found.windows(2).all(|w| w[0].score >= w[1].score));

        assert!(found
            .iter()
            .all(|i| !i.statement.is_empty() && !i.test.is_empty()));

        assert_eq!(found, insights(&data));
    }
}
