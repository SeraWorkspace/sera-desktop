mod shapes;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const GAP_X: f64 = 96.0;
const GAP_Y: f64 = 48.0;

pub struct Shape(pub &'static str, pub &'static str, pub u8, pub f64, pub f64);

inventory::collect!(Shape);

impl Shape {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn size(&self) -> (f64, f64) {
        (self.3, self.4)
    }

    pub fn all() -> Vec<&'static Shape> {
        let mut all: Vec<_> = inventory::iter::<Shape>.into_iter().collect();
        all.sort_by_key(|shape| shape.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Shape> {
        inventory::iter::<Shape>
            .into_iter()
            .find(|shape| shape.id() == id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link(pub String, pub String);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub k: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Canvas {
    #[serde(default)]
    pub cards: Vec<Card>,
    #[serde(default)]
    pub view: Option<View>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect(pub f64, pub f64, pub f64, pub f64);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub dataset: usize,
    pub name: String,
    pub rows: usize,
    pub columns: usize,
    pub steps: Vec<(String, bool)>,
    pub processes: Vec<(String, bool)>,
    pub producer: Option<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Lineage {
    pub cards: Vec<Card>,
    pub links: Vec<Link>,
}

impl Canvas {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.view.is_none()
    }
}

impl Card {
    pub fn placed(&self) -> bool {
        self.x.is_some() && self.y.is_some()
    }

    pub fn size(&self) -> (f64, f64) {
        let (w, h) = Shape::find(&self.kind).map_or((240.0, 160.0), Shape::size);
        (self.w.unwrap_or(w), self.h.unwrap_or(h))
    }

    pub fn rect(&self) -> Rect {
        let (w, h) = self.size();
        Rect(self.x.unwrap_or(0.0), self.y.unwrap_or(0.0), w, h)
    }
}

fn depths(cards: &[Card], links: &[Link]) -> HashMap<String, usize> {
    let mut depth: HashMap<String, usize> = cards.iter().map(|c| (c.id.clone(), 0)).collect();
    (0..cards.len()).for_each(|_| {
        links.iter().for_each(|Link(from, to)| {
            if let (Some(&d), true) = (depth.get(from), depth.contains_key(to)) {
                let next = depth[to].max(d + 1);
                depth.insert(to.clone(), next.min(cards.len()));
            }
        })
    });
    depth
}

impl Rect {
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.0 < other.0 + other.2
            && other.0 < self.0 + self.2
            && self.1 < other.1 + other.3
            && other.1 < self.1 + self.3
    }
}

fn free(placed: &[Rect], at: Rect) -> f64 {
    placed.iter().find(|r| r.overlaps(&at)).map_or(at.1, |r| {
        free(placed, Rect(at.0, r.1 + r.3 + GAP_Y, at.2, at.3))
    })
}

pub fn arrange(mut cards: Vec<Card>, links: &[Link]) -> Vec<Card> {
    let depth = depths(&cards, links);
    let placed: Vec<Rect> = cards
        .iter()
        .filter(|c| c.placed())
        .map(Card::rect)
        .collect();
    let mut columns: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    cards
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.placed())
        .for_each(|(at, c)| columns.entry(depth[&c.id]).or_default().push(at));
    let widths: BTreeMap<usize, f64> = columns
        .iter()
        .map(|(d, list)| {
            (
                *d,
                list.iter()
                    .map(|&at| cards[at].size().0)
                    .fold(0.0, f64::max),
            )
        })
        .collect();
    let mut x = 0.0;
    let mut starts = BTreeMap::new();
    (0..=widths.keys().copied().max().unwrap_or(0)).for_each(|d| {
        starts.insert(d, x);
        x += widths.get(&d).copied().unwrap_or(0.0) + GAP_X;
    });
    columns.into_iter().for_each(|(d, list)| {
        let mut y = 0.0;
        list.into_iter().for_each(|at| {
            let (w, h) = cards[at].size();
            y = free(&placed, Rect(starts[&d], y, w, h));
            cards[at].x = Some(starts[&d]);
            cards[at].y = Some(y);
            y += h + GAP_Y;
        });
    });
    cards
}

fn node(id: String, kind: &str, dataset: usize, fields: Value) -> Card {
    Card {
        id,
        kind: kind.into(),
        dataset: Some(dataset),
        rest: fields.as_object().cloned().unwrap_or_default(),
        ..Card::default()
    }
}

pub fn lineage(sources: &[Source]) -> Lineage {
    let mut cards = Vec::new();
    let mut links = Vec::new();
    sources.iter().for_each(|source| {
        let root = format!("dataset:{}", source.dataset);
        if let Some((notebook, variable)) = &source.producer {
            let cell = format!("cell:{}", source.dataset);
            cards.push(node(
                cell.clone(),
                "cell",
                source.dataset,
                serde_json::json!({ "title": variable, "notebook": notebook }),
            ));
            links.push(Link(cell, root.clone()));
        }
        cards.push(node(
            root.clone(),
            "dataset",
            source.dataset,
            serde_json::json!({ "title": source.name, "rows": source.rows, "columns": source.columns }),
        ));
        let mut last = root;
        let steps = source.steps.iter().map(|step| ("step", step));
        let processes = source.processes.iter().map(|step| ("process", step));
        steps
            .chain(processes)
            .enumerate()
            .for_each(|(at, (kind, (title, enabled)))| {
                let id = format!("{kind}:{}:{at}", source.dataset);
                cards.push(node(
                    id.clone(),
                    kind,
                    source.dataset,
                    serde_json::json!({ "title": title, "enabled": enabled }),
                ));
                links.push(Link(std::mem::replace(&mut last, id.clone()), id));
            });
    });
    Lineage { cards, links }
}

pub fn tail(lineage: &Lineage, dataset: usize) -> Option<&str> {
    lineage
        .cards
        .iter()
        .rev()
        .find(|card| card.dataset == Some(dataset) && card.kind != "cell")
        .map(|card| card.id.as_str())
}

fn renamed(id: &str, from: usize, to: usize) -> String {
    let mut parts: Vec<String> = id.split(':').map(str::to_owned).collect();
    if parts.get(1) == Some(&from.to_string()) {
        parts[1] = to.to_string();
    }
    parts.join(":")
}

pub fn remap(canvas: Canvas, to: impl Fn(usize) -> Option<usize>) -> Canvas {
    Canvas {
        cards: canvas
            .cards
            .into_iter()
            .filter_map(|card| match card.dataset {
                Some(index) => to(index).map(|dataset| Card {
                    id: renamed(&card.id, index, dataset),
                    dataset: Some(dataset),
                    ..card
                }),
                None => Some(card),
            })
            .collect(),
        ..canvas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, kind: &str) -> Card {
        Card {
            id: id.into(),
            kind: kind.into(),
            ..Card::default()
        }
    }

    fn at(id: &str, kind: &str, x: f64, y: f64) -> Card {
        Card {
            x: Some(x),
            y: Some(y),
            ..card(id, kind)
        }
    }

    #[test]
    fn shapes_are_registered_once_with_a_size() {
        let all = Shape::all();
        assert!(all.len() >= 6);
        assert!(all
            .iter()
            .all(|s| all.iter().filter(|o| o.id() == s.id()).count() == 1));
        assert!(all.iter().all(|s| s.size().0 > 0.0 && s.size().1 > 0.0));
        assert_eq!(
            card("a", "chart").size(),
            Shape::find("chart").unwrap().size()
        );
    }

    #[test]
    fn lineage_chains_steps_then_processes_after_their_dataset() {
        let sources = vec![
            Source {
                dataset: 3,
                name: "sales.csv".into(),
                rows: 6,
                columns: 3,
                steps: vec![("Tidy".into(), true)],
                processes: vec![("Keep north".into(), false)],
                producer: None,
            },
            Source {
                dataset: 5,
                name: "result".into(),
                producer: Some(("review.ipynb".into(), "result".into())),
                ..Source::default()
            },
        ];
        let found = lineage(&sources);
        let ids: Vec<&str> = found.cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "dataset:3",
                "step:3:0",
                "process:3:1",
                "cell:5",
                "dataset:5"
            ]
        );
        assert_eq!(
            found.links,
            [
                Link("dataset:3".into(), "step:3:0".into()),
                Link("step:3:0".into(), "process:3:1".into()),
                Link("cell:5".into(), "dataset:5".into()),
            ]
        );
        assert_eq!(found.cards[2].rest["enabled"], false);
        assert_eq!(tail(&found, 3), Some("process:3:1"));
        assert_eq!(tail(&found, 5), Some("dataset:5"));
        assert_eq!(tail(&found, 9), None);
    }

    #[test]
    fn new_cards_are_arranged_by_lineage_without_moving_placed_ones() {
        let cards = vec![
            at("note", "note", 40.0, 40.0),
            card("data", "dataset"),
            card("step", "step"),
            card("chart", "chart"),
        ];
        let links = vec![
            Link("data".into(), "step".into()),
            Link("step".into(), "chart".into()),
        ];
        let out = arrange(cards, &links);
        assert_eq!((out[0].x, out[0].y), (Some(40.0), Some(40.0)));
        assert!(out.iter().all(Card::placed));
        assert!(out[1].x < out[2].x && out[2].x < out[3].x);
        assert!(out[1].y.unwrap() >= 40.0 + out[0].size().1);
        assert_eq!(out[2].y, Some(0.0));
    }

    #[test]
    fn arranged_cards_never_cover_placed_ones() {
        let cards = vec![
            at("a", "note", 0.0, 0.0),
            at("b", "note", 0.0, 200.0),
            card("data", "dataset"),
            card("more", "dataset"),
        ];
        let out = arrange(cards, &[]);
        let placed = [out[0].rect(), out[1].rect()];
        assert!(out[2..]
            .iter()
            .all(|c| placed.iter().all(|p| !p.overlaps(&c.rect()))));
        assert!(!out[2].rect().overlaps(&out[3].rect()));
    }

    #[test]
    fn lineage_cycles_do_not_hang() {
        let out = arrange(
            vec![card("a", "step"), card("b", "step")],
            &[Link("a".into(), "b".into()), Link("b".into(), "a".into())],
        );
        assert!(out.iter().all(Card::placed));
    }

    #[test]
    fn cards_follow_their_dataset_and_lose_it_when_it_is_gone() {
        let canvas = Canvas {
            cards: vec![
                Card {
                    dataset: Some(0),
                    ..card("dataset:0", "dataset")
                },
                Card {
                    dataset: Some(1),
                    ..card("dataset:1", "dataset")
                },
                card("n", "note"),
            ],
            view: None,
        };
        let moved = remap(canvas, |i| (i == 1).then_some(7));
        assert_eq!(moved.cards.len(), 2);
        assert_eq!(moved.cards[0].dataset, Some(7));
        assert_eq!(moved.cards[0].id, "dataset:7");
        assert_eq!(moved.cards[1].id, "n");
    }
}
