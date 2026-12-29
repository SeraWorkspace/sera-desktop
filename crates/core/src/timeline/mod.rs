mod areas;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Fingerprint;

pub const MAIN: &str = "main";
const ORIGIN: [&str; 3] = ["/file", "/sample", "/section"];
const CELLS: usize = 4_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Project,
    Origin,
    Dataset,
    Data,
}

pub struct Area(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub &'static str,
    pub Scope,
);

inventory::collect!(Area);

impl Area {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn all() -> Vec<&'static Area> {
        let mut all: Vec<_> = inventory::iter::<Area>.into_iter().collect();

        all.sort_by_key(|area| area.2);

        all
    }

    fn change(&self, dataset: Option<&str>) -> Change {
        Change {
            area: self.0.to_owned(),
            title: self.1.to_owned(),
            dataset: dataset.map(str::to_owned),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub name: String,
    pub source: String,
    pub table: String,
    pub rows: usize,
    pub columns: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub area: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub id: String,
    pub at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub branch: String,
    pub name: String,
    pub state: String,
    pub data: Vec<Data>,
    pub changes: Vec<Change>,
}

impl Moment {
    pub fn seal(&self) -> Fingerprint {
        Fingerprint::of(&(&self.state, &self.data))
    }

    pub fn objects(&self) -> impl Iterator<Item = &str> {
        let tables = self
            .data
            .iter()
            .flat_map(|d| [d.source.as_str(), d.table.as_str()]);

        std::iter::once(self.state.as_str()).chain(tables)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Branch {
    pub name: String,
    pub tip: String,
    pub moments: usize,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timeline {
    pub moments: Vec<Moment>,
    pub head: Option<String>,
    pub branch: String,
    pub known: BTreeMap<String, String>,
}

impl Timeline {
    pub fn find(&self, id: &str) -> Option<&Moment> {
        self.moments.iter().find(|m| m.id == id)
    }

    pub fn head(&self) -> Option<&Moment> {
        self.head.as_deref().and_then(|id| self.find(id))
    }

    pub fn current(&self) -> &str {
        match self.branch.as_str() {
            "" => MAIN,
            name => name,
        }
    }

    fn tip(&self, branch: &str) -> Option<&Moment> {
        self.moments.iter().rev().find(|m| m.branch == branch)
    }

    fn taken(&self, name: &str) -> bool {
        self.moments.iter().any(|m| m.branch == name)
    }

    fn fresh(&self, wanted: &str) -> String {
        let wanted = match wanted.trim() {
            "" => "branch",
            name => name,
        };

        if !self.taken(wanted) {
            return wanted.to_owned();
        }

        (2..)
            .map(|n| format!("{wanted} {n}"))
            .find(|name| !self.taken(name))
            .unwrap_or_default()
    }

    fn behind(&self, head: Option<&Moment>) -> bool {
        match (head, self.tip(self.current())) {
            (Some(head), Some(tip)) => head.id != tip.id,
            _ => false,
        }
    }

    pub fn record(
        &mut self,
        state: String,
        data: Vec<Data>,
        changes: Vec<Change>,
        at: u64,
    ) -> Option<&Moment> {
        let head = self.head().cloned();
        let seal = Fingerprint::of(&(&state, &data));

        if head.as_ref().is_some_and(|h| h.seal() == seal) {
            return None;
        }

        let branch = match self.behind(head.as_ref()) {
            true => self.fresh("branch"),
            false => self.current().to_owned(),
        };
        let parent = head.map(|h| h.id);
        let key = (seal, &parent, at, &branch, self.moments.len());
        let id = Fingerprint::of(&key).to_string();

        self.moments.push(Moment {
            id: id.clone(),
            at,
            parent,
            branch: branch.clone(),
            name: String::new(),
            state,
            data,
            changes,
        });
        self.head = Some(id);
        self.branch = branch;

        self.moments.last()
    }

    pub fn checkpoint(&mut self, id: &str, name: &str) -> Option<&Moment> {
        let moment = self.moments.iter_mut().find(|m| m.id == id)?;

        moment.name = name.trim().to_owned();

        Some(moment)
    }

    pub fn restore(&mut self, id: &str) -> Option<&Moment> {
        let branch = self.find(id)?.branch.clone();

        self.head = Some(id.to_owned());
        self.branch = branch;

        self.head()
    }

    pub fn branch(&mut self, id: &str, name: &str) -> Option<String> {
        self.find(id)?;

        let name = self.fresh(name);

        self.head = Some(id.to_owned());
        self.branch = name.clone();

        Some(name)
    }

    fn names(&self) -> Vec<String> {
        let mut order: Vec<String> = Vec::new();

        for moment in &self.moments {
            if !order.contains(&moment.branch) {
                order.push(moment.branch.clone());
            }
        }

        order
    }

    pub fn branches(&self) -> Vec<Branch> {
        let summary = |name: String| {
            let tip = self.tip(&name)?;
            let moments = self.moments.iter().filter(|m| m.branch == name).count();

            Some(Branch {
                tip: tip.id.clone(),
                at: tip.at,
                moments,
                name,
            })
        };

        self.names().into_iter().filter_map(summary).collect()
    }

    pub fn path(&self, id: &str) -> Vec<&Moment> {
        let by: HashMap<&str, &Moment> = self.moments.iter().map(|m| (m.id.as_str(), m)).collect();
        let mut path = Vec::new();
        let mut at = by.get(id).copied();

        while let Some(moment) = at {
            path.push(moment);

            at = moment
                .parent
                .as_deref()
                .and_then(|p| by.get(p).copied())
                .filter(|_| path.len() <= self.moments.len());
        }

        path.reverse();
        path
    }

    pub fn line(&self) -> Vec<&Moment> {
        self.tip(self.current())
            .or_else(|| self.head())
            .map_or_else(Vec::new, |tip| self.path(&tip.id))
    }

    fn keeps(&self, at: usize, moment: &Moment, limit: usize) -> bool {
        let named = !moment.name.is_empty();
        let recent = at + limit >= self.moments.len();
        let head = self.head.as_deref() == Some(moment.id.as_str());

        named || recent || head
    }

    pub fn trim(&mut self, limit: usize) -> BTreeSet<String> {
        let parents: HashMap<String, Option<String>> = self
            .moments
            .iter()
            .map(|m| (m.id.clone(), m.parent.clone()))
            .collect();
        let kept: Vec<Moment> = self
            .moments
            .iter()
            .enumerate()
            .filter(|(at, m)| self.keeps(*at, m, limit))
            .map(|(_, m)| m.clone())
            .collect();
        let ids: BTreeSet<String> = kept.iter().map(|m| m.id.clone()).collect();

        self.moments = kept
            .into_iter()
            .map(|moment| relink(moment, &parents, &ids))
            .collect();

        let used = self.objects();

        self.known.retain(|_, object| used.contains(object));

        used
    }

    pub fn objects(&self) -> BTreeSet<String> {
        self.moments
            .iter()
            .flat_map(Moment::objects)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

fn relink(
    mut moment: Moment,
    parents: &HashMap<String, Option<String>>,
    ids: &BTreeSet<String>,
) -> Moment {
    let mut parent = moment.parent.take();
    let mut hops = 0;

    while let Some(gone) = parent.clone().filter(|p| !ids.contains(p)) {
        parent = parents.get(&gone).cloned().flatten();
        hops += 1;

        if hops > parents.len() {
            parent = None;
        }
    }

    moment.parent = parent;
    moment
}

fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| match v {
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        Value::String(s) => !s.is_empty(),
        _ => true,
    })
}

fn entries(state: &Value) -> &[Value] {
    state["datasets"].as_array().map_or(&[], Vec::as_slice)
}

fn differs(a: &Value, b: &Value, pointer: &str) -> bool {
    present(a.pointer(pointer)) != present(b.pointer(pointer))
}

pub struct Side<'a>(pub &'a Value, pub &'a [Data]);

impl Side<'_> {
    fn entries(&self) -> &[Value] {
        entries(self.0)
    }
}

impl Area {
    fn moved(before: &Side, after: &Side) -> bool {
        let (from, to) = (before.entries(), after.entries());
        let shifted = |(a, b): (&Value, &Value)| ORIGIN.iter().any(|p| differs(a, b, p));

        from.len() != to.len() || from.iter().zip(to).any(shifted)
    }

    fn indexes(&self, before: &Side, after: &Side) -> Vec<usize> {
        let (from, to) = (before.entries(), after.entries());

        match self.4 {
            Scope::Dataset => from
                .iter()
                .zip(to)
                .enumerate()
                .filter(|(_, (a, b))| differs(a, b, self.3))
                .map(|(at, _)| at)
                .collect(),
            Scope::Data => before
                .1
                .iter()
                .zip(after.1)
                .enumerate()
                .filter(|(_, (a, b))| a.source != b.source)
                .map(|(at, _)| at)
                .collect(),
            _ => Vec::new(),
        }
    }

    fn found(&self, before: &Side, after: &Side) -> Vec<Change> {
        let named = |at: usize| {
            after
                .1
                .get(at)
                .or_else(|| before.1.get(at))
                .map(|d| d.name.as_str())
        };

        match self.4 {
            Scope::Project if differs(before.0, after.0, self.3) => vec![self.change(None)],
            Scope::Origin if Area::moved(before, after) => vec![self.change(None)],
            Scope::Dataset | Scope::Data => self
                .indexes(before, after)
                .into_iter()
                .map(|at| self.change(named(at)))
                .collect(),
            _ => Vec::new(),
        }
    }
}

pub fn changes(before: Side, after: Side) -> Vec<Change> {
    Area::all()
        .into_iter()
        .flat_map(|area| area.found(&before, &after))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    pub path: String,
    pub before: Value,
    pub after: Value,
}

fn walk(path: String, before: &Value, after: &Value, out: &mut Vec<Field>) {
    if before == after {
        return;
    }

    let null = &Value::Null;

    match (before, after) {
        (Value::Array(a), Value::Array(b)) => {
            for at in 0..a.len().max(b.len()) {
                let (x, y) = (a.get(at).unwrap_or(null), b.get(at).unwrap_or(null));

                walk(format!("{path}/{at}"), x, y, out);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();

            for key in keys {
                let (x, y) = (a.get(key.as_str()), b.get(key.as_str()));

                walk(
                    format!("{path}/{key}"),
                    x.unwrap_or(null),
                    y.unwrap_or(null),
                    out,
                );
            }
        }
        _ => out.push(Field {
            path,
            before: before.clone(),
            after: after.clone(),
        }),
    }
}

pub fn fields(before: &Value, after: &Value) -> Vec<Field> {
    let mut out = Vec::new();

    walk(String::new(), before, after, &mut out);

    out
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line(pub &'static str, pub String);

struct Common {
    width: usize,
    cells: Vec<u32>,
}

impl Common {
    fn of(a: &[&str], b: &[&str]) -> Self {
        let width = b.len() + 1;
        let mut cells = vec![0u32; (a.len() + 1) * width];

        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                let down = cells[(i + 1) * width + j];
                let right = cells[i * width + j + 1];

                cells[i * width + j] = match a[i] == b[j] {
                    true => cells[(i + 1) * width + j + 1] + 1,
                    false => down.max(right),
                };
            }
        }

        Self { width, cells }
    }

    fn at(&self, i: usize, j: usize) -> u32 {
        self.cells[i * self.width + j]
    }
}

fn line(kind: &'static str, text: &str) -> Line {
    Line(kind, text.to_owned())
}

pub fn lines(before: &str, after: &str) -> Vec<Line> {
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();

    if a.len().saturating_mul(b.len()) > CELLS {
        let removed = a.iter().map(|t| line("removed", t));
        let added = b.iter().map(|t| line("added", t));

        return removed.chain(added).collect();
    }

    let common = Common::of(&a, &b);
    let (mut i, mut j, mut out) = (0, 0, Vec::new());

    while i < a.len() || j < b.len() {
        let same = i < a.len() && j < b.len() && a[i] == b[j];
        let adds = j < b.len() && (i == a.len() || common.at(i, j + 1) >= common.at(i + 1, j));

        if same {
            out.push(line("same", a[i]));
            (i, j) = (i + 1, j + 1);
        } else if adds {
            out.push(line("added", b[j]));
            j += 1;
        } else {
            out.push(line("removed", a[i]));
            i += 1;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn data(name: &str, source: &str, table: &str) -> Data {
        Data {
            name: name.into(),
            source: source.into(),
            table: table.into(),
            rows: 3,
            columns: 2,
        }
    }

    fn record(timeline: &mut Timeline, state: &str, at: u64) -> Option<String> {
        let data = vec![data("a.csv", "s1", "t1")];

        timeline
            .record(state.into(), data, Vec::new(), at)
            .map(|m| m.id.clone())
    }

    fn ids<'a>(moments: impl IntoIterator<Item = &'a Moment>) -> Vec<&'a str> {
        moments.into_iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn areas_are_registered_once_and_ordered() {
        let all = Area::all();
        let once = |a: &&Area| all.iter().filter(|o| o.id() == a.id()).count() == 1;

        assert!(all.len() >= 10);
        assert!(all.iter().all(once));
        assert_eq!(all[0].id(), "datasets");
    }

    #[test]
    fn identical_moments_are_recorded_once() {
        let mut timeline = Timeline::default();

        let first = record(&mut timeline, "s-a", 1).unwrap();
        let again = record(&mut timeline, "s-a", 2);
        let second = record(&mut timeline, "s-b", 3).unwrap();

        assert_eq!(again, None);
        assert_eq!(timeline.moments.len(), 2);

        let parent = timeline.find(&second).unwrap().parent.as_deref();

        assert_eq!(parent, Some(first.as_str()));
        assert_eq!(timeline.current(), MAIN);
        assert_eq!(timeline.head.as_deref(), Some(second.as_str()));
    }

    #[test]
    fn changing_an_older_moment_starts_a_branch() {
        let mut timeline = Timeline::default();
        let first = record(&mut timeline, "a", 1).unwrap();
        let second = record(&mut timeline, "b", 2).unwrap();

        timeline.restore(&first).unwrap();

        assert_eq!(record(&mut timeline, "a", 3), None);

        let third = record(&mut timeline, "c", 4).unwrap();
        let moment = timeline.find(&third).unwrap();

        assert_eq!(moment.branch, "branch");
        assert_eq!(moment.parent.as_deref(), Some(first.as_str()));

        let named = timeline.branch(&second, "cleanup").unwrap();
        let fourth = record(&mut timeline, "d", 5).unwrap();

        assert_eq!(named, "cleanup");
        assert_eq!(timeline.find(&fourth).unwrap().branch, "cleanup");

        let again = timeline.branch(&first, "cleanup");

        assert_eq!(again.as_deref(), Some("cleanup 2"));

        let names: Vec<String> = timeline.branches().into_iter().map(|b| b.name).collect();

        assert_eq!(names, ["main", "branch", "cleanup"]);
        assert_eq!(ids(timeline.path(&fourth)), [first, second, fourth]);
    }

    #[test]
    fn trimming_keeps_checkpoints_the_head_and_the_newest() {
        let mut timeline = Timeline::default();
        let mut recorded = Vec::new();

        for at in 0..6 {
            let data = vec![data("a", &format!("o{at}"), "t")];
            let moment = timeline.record(format!("s{at}"), data, Vec::new(), at);

            recorded.push(moment.unwrap().id.clone());
        }

        timeline.checkpoint(&recorded[1], " kept ").unwrap();
        timeline.known.insert("stamp-0".into(), "o0".into());
        timeline.known.insert("stamp-5".into(), "o5".into());

        let used = timeline.trim(2);
        let kept = [&recorded[1], &recorded[4], &recorded[5]];

        assert_eq!(ids(&timeline.moments), kept);
        assert_eq!(timeline.moments[0].name, "kept");
        assert_eq!(timeline.moments[1].parent.as_ref(), Some(&recorded[1]));
        assert!(used.contains("o1") && used.contains("s4") && !used.contains("o0"));
        assert_eq!(timeline.known.keys().collect::<Vec<_>>(), ["stamp-5"]);
    }

    #[test]
    fn changes_name_the_areas_and_datasets_that_differ() {
        let before = json!({
            "chart": { "family": "bar" },
            "datasets": [{ "file": "a.csv", "processes": [] }],
            "board": []
        });
        let after = json!({
            "chart": { "family": "line" },
            "datasets": [{ "file": "a.csv", "processes": [{ "action": "keep" }] }]
        });
        let (old, new) = ([data("a.csv", "s1", "t1")], [data("a.csv", "s2", "t2")]);

        let found = changes(Side(&before, &old), Side(&after, &new));
        let areas: Vec<(&str, Option<&str>)> = found
            .iter()
            .map(|c| (c.area.as_str(), c.dataset.as_deref()))
            .collect();
        let wanted = [
            ("data", Some("a.csv")),
            ("processes", Some("a.csv")),
            ("chart", None),
        ];

        assert_eq!(areas, wanted);

        let grown = json!({ "datasets": [{ "file": "a.csv" }, { "sample": "retail" }] });
        let found = changes(Side(&before, &[]), Side(&grown, &[]));

        assert!(found.iter().any(|c| c.area == "datasets"));
    }

    #[test]
    fn fields_walk_objects_and_arrays() {
        let title = |text: &str| json!({ "name": "title", "args": { "text": text } });
        let before = json!({ "family": "bar", "methods": [title("A")] });
        let after = json!({ "family": "line", "methods": [title("B"), { "name": "grid" }] });

        let found = fields(&before, &after);
        let paths: Vec<&str> = found.iter().map(|f| f.path.as_str()).collect();

        assert_eq!(paths, ["/family", "/methods/0/args/text", "/methods/1"]);
        assert_eq!(found[2].before, Value::Null);
        assert!(fields(&before, &before).is_empty());
    }

    #[test]
    fn lines_keep_common_lines_and_mark_the_rest() {
        let found = lines("a\nb\nc", "a\nx\nc\nd");
        let shown: Vec<(&str, &str)> = found.iter().map(|l| (l.0, l.1.as_str())).collect();
        let wanted = [
            ("same", "a"),
            ("added", "x"),
            ("removed", "b"),
            ("same", "c"),
            ("added", "d"),
        ];

        assert_eq!(shown, wanted);
        assert!(lines("same", "same").iter().all(|l| l.0 == "same"));
    }
}
