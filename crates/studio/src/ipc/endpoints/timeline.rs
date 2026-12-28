use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde_json::{json, Value};

use sera_desktop_core::{
    code, session,
    timeline::{self as line, Data, Moment, Side, Timeline},
    Dataset, Fingerprint, Table,
};

use super::{
    diff,
    processes::decode,
    project::{compose, locate, reopen},
};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    project::{Entry, Origin, Project},
    timeline::{
        encode, now, recording, seal, switch, Store, BUDGET, LIMIT, RESTORE, RESTORED, STATE, TABLE,
    },
    Studio,
};

const GONE: &str = "this moment is no longer in the timeline";
const LOST: &str = "the data of this moment is no longer stored";

pub fn store(studio: &Studio, args: &Value) -> Store {
    let project: Option<PathBuf> = arg(args, "project").ok().flatten();

    Store::new(&studio.settings, project.as_deref())
}

fn state(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn moment(timeline: &Timeline, id: &str) -> Result<Moment, Fault> {
    timeline.find(id).cloned().ok_or_else(|| Fault::new(GONE))
}

fn label(timeline: &Timeline, moment: &Moment) -> String {
    if !moment.name.is_empty() {
        return moment.name.clone();
    }

    let number = timeline
        .moments
        .iter()
        .position(|m| m.id == moment.id)
        .map_or(0, |at| at + 1);

    format!("moment {number}")
}

fn shape(data: &Data) -> Value {
    json!({ "name": data.name, "rows": data.rows, "columns": data.columns })
}

fn shown(timeline: &Timeline, moment: &Moment) -> Value {
    json!({
        "id": moment.id,
        "at": moment.at,
        "parent": moment.parent,
        "branch": moment.branch,
        "name": moment.name,
        "changes": moment.changes,
        "data": moment.data.iter().map(shape).collect::<Vec<_>>(),
        "head": timeline.head.as_deref() == Some(moment.id.as_str()),
    })
}

fn listing(timeline: &Timeline) -> Value {
    let moments: Vec<Value> = timeline
        .moments
        .iter()
        .map(|m| shown(timeline, m))
        .collect();
    let line: Vec<&str> = timeline.line().iter().map(|m| m.id.as_str()).collect();

    json!({
        "moments": moments,
        "head": timeline.head,
        "branch": timeline.current(),
        "branches": timeline.branches(),
        "line": line,
    })
}

struct Opened {
    name: String,
    stamp: Fingerprint,
    state: Fingerprint,
    source: Arc<Table>,
    table: Arc<Table>,
}

impl Opened {
    fn of(dataset: &Dataset) -> Self {
        Self {
            name: dataset.name(),
            stamp: dataset.fingerprint,
            state: dataset.state,
            source: dataset.source.clone(),
            table: dataset.table.clone(),
        }
    }

    fn stored(&self, timeline: &mut Timeline, store: &Store) -> Result<Data, Fault> {
        let (rows, columns) = self.table.shape();
        let source = Keep(format!("source:{}", self.stamp), &self.source);
        let table = Keep(format!("table:{}", self.state), &self.table);

        Ok(Data {
            name: self.name.clone(),
            source: source.into(timeline, store)?,
            table: table.into(timeline, store)?,
            rows,
            columns,
        })
    }
}

struct Keep<'a>(String, &'a Table);

impl Keep<'_> {
    fn into(self, timeline: &mut Timeline, store: &Store) -> Result<String, Fault> {
        let Keep(key, table) = self;
        let cached = timeline
            .known
            .get(&key)
            .filter(|id| store.object(id, TABLE).exists());

        if let Some(id) = cached {
            return Ok(id.clone());
        }

        let id = store.put(&encode(table)?, TABLE)?;

        timeline.known.insert(key, id.clone());

        Ok(id)
    }
}

fn changes(store: &Store, timeline: &Timeline, text: &str, data: &[Data]) -> Vec<line::Change> {
    let Some(head) = timeline.head() else {
        return Vec::new();
    };

    let before = store
        .text(&head.state)
        .map(|t| state(&t))
        .unwrap_or(Value::Null);
    let after = state(text);

    line::changes(Side(&before, &head.data), Side(&after, data))
}

fn record(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = args["asked"].as_bool().unwrap_or_default();

    if !asked && !recording(&studio.settings) {
        return Ok(json!({ "recorded": false }));
    }

    let _held = studio.timelines.hold();
    let store = store(studio, args);
    let mut timeline = store.load()?;

    let text = compose(studio, store.folder(), args)?.text();
    let id = store.put(text.as_bytes(), STATE)?;

    let opened: Vec<Opened> = studio.session().datasets().iter().map(Opened::of).collect();
    let data = opened
        .iter()
        .map(|open| open.stored(&mut timeline, &store))
        .collect::<Result<Vec<_>, Fault>>()?;

    let changes = changes(&store, &timeline, &text, &data);
    let recorded = timeline.record(id, data, changes, now()).cloned();

    store.prune(&mut timeline, LIMIT, BUDGET);
    store.save(&timeline)?;

    Ok(json!({
        "recorded": recorded.is_some(),
        "moment": recorded.map(|m| shown(&timeline, &m)),
        "moments": timeline.moments.len(),
    }))
}

fn list(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let _held = studio.timelines.hold();
    let store = store(studio, args);
    let mut value = listing(&store.load()?);
    let (objects, bytes) = store.usage();

    value["stored"] = json!({ "objects": objects, "bytes": bytes });
    value["recording"] = json!(recording(&studio.settings));

    Ok(value)
}

fn toggle(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let on: bool = arg(args, "on")?;

    switch(&studio.settings, on)?;

    Ok(json!({ "recording": on, "name": if on { "on" } else { "off" } }))
}

fn erase(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let every = args["every"].as_bool().unwrap_or_default();
    let open: Vec<PathBuf> = studio
        .session()
        .datasets()
        .iter()
        .map(|dataset| dataset.path.clone())
        .collect();

    let _held = studio.timelines.hold();
    let (stores, name) = match every {
        true => (Store::every(&studio.settings), "every project"),
        false => (vec![store(studio, args)], "this project"),
    };
    let kept = stores
        .iter()
        .map(|store| store.erase(&open))
        .sum::<Result<usize, Fault>>()?;

    Ok(json!({ "kept": kept, "name": name }))
}

fn plain(text: &str) -> String {
    let stem = Path::new(text)
        .file_stem()
        .map_or_else(|| text.to_owned(), |s| s.to_string_lossy().into_owned());
    let safe = |c: char| match c.is_alphanumeric() || " -_".contains(c) {
        true => c,
        false => '-',
    };

    stem.chars().map(safe).collect::<String>().trim().to_owned()
}

struct Return<'a> {
    store: &'a Store,
    timeline: &'a Timeline,
    moment: &'a Moment,
}

impl Return<'_> {
    fn unchanged(&self, entry: &Entry, data: &Data) -> bool {
        let section = entry.section.as_deref();
        let stamp = locate(self.store.folder(), &entry.origin)
            .ok()
            .and_then(|path| session::fingerprint(&path, section).ok());
        let known = stamp.and_then(|stamp| self.timeline.known.get(&format!("source:{stamp}")));

        known == Some(&data.source)
    }

    fn copy(&self, entry: &mut Entry, data: &Data) -> Result<(), Fault> {
        let folder = self.store.folder().join(RESTORED);
        let short: String = self.moment.id.chars().take(8).collect();
        let target = folder.join(format!("{} {short}.{TABLE}", plain(&data.name)));

        std::fs::create_dir_all(&folder)?;
        std::fs::copy(self.store.object(&data.source, TABLE), &target)
            .map_err(|_| Fault::new(LOST))?;

        entry.origin = Origin::File(target.to_string_lossy().replace('\\', "/"));
        entry.section = None;

        Ok(())
    }

    fn project(&self) -> Result<Project, Fault> {
        let mut project = Project::parse(&self.store.text(&self.moment.state)?)?;

        for (entry, data) in project.datasets.iter_mut().zip(&self.moment.data) {
            if !self.unchanged(entry, data) {
                self.copy(entry, data)?;
            }
        }

        Ok(project)
    }

    fn exact(&self, studio: &Studio) -> bool {
        let session = studio.session();
        let datasets = session.datasets();
        let matches = |(open, data): (&Dataset, &Data)| {
            seal(&open.source).is_ok_and(|s| s == data.source)
                && seal(&open.table).is_ok_and(|s| s == data.table)
        };

        datasets.len() == self.moment.data.len()
            && datasets.iter().zip(&self.moment.data).all(matches)
    }

    fn apply(&self, studio: &Studio) -> Result<Value, Fault> {
        let file = self.store.folder().join(RESTORE);

        std::fs::write(&file, self.project()?.text())?;

        let mut opened = reopen(studio, &file)?;

        opened["exact"] = json!(self.exact(studio));
        opened.as_object_mut().map(|o| o.remove("path"));

        Ok(opened)
    }
}

fn travel(studio: &Studio, args: &Value, name: Option<&str>) -> Result<Value, Fault> {
    let _held = studio.timelines.hold();
    let store = store(studio, args);
    let mut timeline = store.load()?;
    let id: String = arg(args, "moment")?;
    let target = moment(&timeline, &id)?;

    let back = Return {
        store: &store,
        timeline: &timeline,
        moment: &target,
    };
    let mut value = back.apply(studio)?;

    let branch = match name {
        Some(name) => timeline.branch(&id, name),
        None => timeline.restore(&id).map(|m| m.branch.clone()),
    };

    store.save(&timeline)?;

    value["branch"] = json!(branch);
    value["moment"] = shown(&timeline, &target);
    value["label"] = json!(label(&timeline, &target));

    Ok(value)
}

fn restore(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    travel(studio, args, None)
}

fn branch(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg::<Option<String>>(args, "name")?.unwrap_or_default();

    travel(studio, args, Some(&name))
}

fn checkpoint(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let _held = studio.timelines.hold();
    let store = store(studio, args);
    let mut timeline = store.load()?;
    let wanted: Option<String> = arg(args, "moment").ok().flatten();
    let name: String = arg(args, "name")?;

    let id = wanted
        .or_else(|| timeline.head.clone())
        .ok_or_else(|| Fault::new("nothing is recorded yet"))?;
    let named = timeline
        .checkpoint(&id, &name)
        .map(|m| m.name.clone())
        .ok_or_else(|| Fault::new(GONE))?;

    store.save(&timeline)?;

    let mut value = listing(&timeline);

    value["name"] = json!(named);

    Ok(value)
}

struct Recipe<'a> {
    store: &'a Store,
    project: &'a Project,
    moment: &'a Moment,
}

impl Recipe<'_> {
    fn file(&self, entry: &Entry, data: &Data) -> PathBuf {
        locate(self.store.folder(), &entry.origin)
            .ok()
            .and_then(|path| path.file_name().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from(&data.name))
    }

    fn body(&self, dialect: &code::Dialect, entry: &Entry, data: &Data) -> Vec<String> {
        let processes = serde_json::to_value(&entry.processes)
            .ok()
            .and_then(|value| decode(value).ok())
            .unwrap_or_default();

        self.store
            .table(&data.source)
            .map(|table| dialect.grammar().processes(&table, &processes))
            .unwrap_or_default()
    }

    fn dataset(&self, dialect: &code::Dialect, entry: &Entry, data: &Data) -> String {
        let file = self.file(entry, data);
        let body = self.body(dialect, entry, data);
        let script = code::script(dialect, &file, entry.section.as_deref(), body);

        let steps = entry
            .pipeline
            .scripts()
            .into_iter()
            .filter(|step| step.enabled)
            .map(|step| format!("// {}\n{}", step.name, step.code.trim_end()));

        std::iter::once(script.trim_end().to_owned())
            .chain(steps)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn text(&self) -> String {
        let Some(dialect) = code::find("pandas") else {
            return String::new();
        };

        self.project
            .datasets
            .iter()
            .zip(&self.moment.data)
            .map(|(entry, data)| self.dataset(dialect, entry, data))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

struct Loaded {
    moment: Moment,
    state: Value,
    project: Project,
}

impl Loaded {
    fn of(store: &Store, timeline: &Timeline, id: &str) -> Result<Self, Fault> {
        let moment = moment(timeline, id)?;
        let text = store.text(&moment.state)?;

        Ok(Self {
            state: state(&text),
            project: Project::parse(&text)?,
            moment,
        })
    }

    fn side(&self) -> Side<'_> {
        Side(&self.state, &self.moment.data)
    }

    fn code(&self, store: &Store) -> String {
        let recipe = Recipe {
            store,
            project: &self.project,
            moment: &self.moment,
        };

        recipe.text()
    }
}

fn shapes(before: &Moment, after: &Moment) -> Vec<Value> {
    let count = before.data.len().max(after.data.len());
    let size = |data: Option<&Data>| data.map(|d| [d.rows, d.columns]);

    (0..count)
        .map(|at| {
            let (a, b) = (before.data.get(at), after.data.get(at));

            json!({
                "index": at,
                "name": b.or(a).map(|d| d.name.as_str()),
                "before": size(a),
                "after": size(b),
                "same": a.map(|d| &d.table) == b.map(|d| &d.table),
            })
        })
        .collect()
}

fn compare(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let _held = studio.timelines.hold();
    let store = store(studio, args);
    let timeline = store.load()?;
    let before = Loaded::of(&store, &timeline, &arg::<String>(args, "before")?)?;
    let after = Loaded::of(&store, &timeline, &arg::<String>(args, "after")?)?;

    let labels = [
        label(&timeline, &before.moment),
        label(&timeline, &after.moment),
    ];
    let code = line::lines(&before.code(&store), &after.code(&store));

    Ok(json!({
        "before": shown(&timeline, &before.moment),
        "after": shown(&timeline, &after.moment),
        "labels": labels,
        "changes": line::changes(before.side(), after.side()),
        "chart": line::fields(&before.state["chart"], &after.state["chart"]),
        "code": code,
        "data": shapes(&before.moment, &after.moment),
    }))
}

fn side(studio: &Studio, side: &Value) -> Result<(String, Arc<Table>), Fault> {
    if side.get("moment").is_none() {
        return diff::side(studio, side);
    }

    let _held = studio.timelines.hold();
    let store = store(studio, side);
    let timeline = store.load()?;
    let found = moment(&timeline, side["moment"].as_str().unwrap_or_default())?;
    let index = side["index"].as_u64().unwrap_or(0) as usize;

    let data = found
        .data
        .get(index)
        .ok_or_else(|| Fault::new("this dataset is not in that moment"))?;
    let name = format!("{} · {}", data.name, label(&timeline, &found));

    Ok((name, Arc::new(store.table(&data.table)?)))
}

fn differ(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    diff::compared(studio, args, side)
}

inventory::submit! { Endpoint("timeline.record", record) }
inventory::submit! { Endpoint("timeline.list", list) }
inventory::submit! { Endpoint("timeline.restore", restore) }
inventory::submit! { Endpoint("timeline.branch", branch) }
inventory::submit! { Endpoint("timeline.checkpoint", checkpoint) }
inventory::submit! { Endpoint("timeline.compare", compare) }
inventory::submit! { Endpoint("timeline.diff", differ) }
inventory::submit! { Endpoint("timeline.recording", toggle) }
inventory::submit! { Endpoint("timeline.erase", erase) }

inventory::submit! { Kind("time.restore", "Restored a moment of the timeline") }
inventory::submit! { Kind("time.branch", "Started a branch of the timeline") }
inventory::submit! { Kind("time.checkpoint", "Saved a checkpoint") }
inventory::submit! { Kind("time.recording", "Switched the recording of the timeline") }
inventory::submit! { Kind("time.erase", "Erased the timeline") }

inventory::submit! { Trace("timeline.restore", "time.restore", Source::Result("/label")) }
inventory::submit! { Trace("timeline.branch", "time.branch", Source::Result("/branch")) }
inventory::submit! { Trace("timeline.checkpoint", "time.checkpoint", Source::Result("/name")) }
inventory::submit! { Trace("timeline.recording", "time.recording", Source::Result("/name")) }
inventory::submit! { Trace("timeline.erase", "time.erase", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ipc::dispatch,
        live::{Grant, Live},
    };

    fn sales(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("sera-timeline-{name}-{}", std::process::id()));
        let csv = dir.join("sales.csv");

        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&csv, "region,revenue\nNorth,10\nSouth,20\n").unwrap();

        (dir, csv)
    }

    fn window(dir: &Path) -> &'static Studio {
        let studio: &'static Studio = Box::leak(Box::new(attached(dir)));

        studio.live.bind(Arc::new(move |run| run(studio)));

        studio
    }

    #[test]
    fn guests_reach_no_timeline_whatever_their_role() {
        let (dir, csv) = sales("guests");
        let (host, guest) = (window(&dir), window(&dir.join("guest")));
        let opened = call(host, "datasets.open", json!({ "path": csv }));
        let kept = call(host, "timeline.record", chart(&opened["id"], "bar"));
        let id = kept["moment"]["id"].clone();
        let past = json!({ "project": null, "moment": id, "index": 0 });
        let present = json!({ "dataset": opened["id"] });

        let asks = [
            ("timeline.list", json!({ "project": null })),
            ("timeline.list", json!({ "project": "C:/Other/plan.sera" })),
            (
                "timeline.compare",
                json!({ "project": null, "before": id, "after": id }),
            ),
            ("timeline.diff", json!({ "before": past, "after": past })),
            ("timeline.record", chart(&opened["id"], "line")),
            ("timeline.restore", past.clone()),
            ("timeline.branch", past.clone()),
            (
                "timeline.checkpoint",
                json!({ "project": null, "moment": id, "name": "mine" }),
            ),
            ("timeline.recording", json!({ "on": false })),
            ("timeline.erase", json!({ "every": true })),
        ];

        for role in ["viewer", "editor"] {
            let hosted = call(
                host,
                "live.host",
                json!({ "name": "Ada", "role": role, "scope": "local" }),
            );
            let code = json!({ "code": hosted["code"], "name": "Bob" });

            call(guest, "live.join", code);

            let link = guest.live.link().unwrap();

            for (endpoint, args) in &asks {
                let refused = link.call(endpoint, args).unwrap_err().to_string();

                assert!(
                    refused.contains("not shared"),
                    "{role} {endpoint}: {refused}"
                );
                assert!(Grant::find(endpoint).is_none(), "{endpoint}");
            }

            let mixed = json!({ "before": past, "after": present });
            let shared = json!({ "before": present, "after": present });

            assert!(link.call("diff.compare", &mixed).is_err());
            assert!(link.call("diff.compare", &shared).is_ok());

            for endpoint in ["timeline.restore", "timeline.branch"] {
                let refused = Live::route(guest, endpoint, &past).unwrap_err();

                assert!(refused.to_string().contains("leave"), "{refused}");
            }

            call(guest, "live.stop", Value::Null);
            call(host, "live.stop", Value::Null);
        }

        let listed = call(host, "timeline.list", json!({ "project": null }));

        assert_eq!(listed["moments"].as_array().unwrap().len(), 1);
        assert_eq!(listed["moments"][0]["name"], json!(""));
        assert_eq!(listed["recording"], json!(true));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn records_and_checkpoints_in_parallel_lose_nothing() {
        const WORKERS: usize = 6;
        const ROUNDS: usize = 8;

        let (dir, csv) = sales("parallel");
        let studio = attached(&dir);
        let opened = call(&studio, "datasets.open", json!({ "path": csv }));
        let id = opened["id"].clone();

        let work = |worker: usize| {
            let kept = |round: usize| {
                let name = format!("{worker}-{round}");
                let made = call(&studio, "timeline.record", chart(&id, &name));
                let moment = made["moment"]["id"].as_str()?.to_owned();
                let ask = json!({ "project": null, "moment": moment, "name": name });

                call(&studio, "timeline.checkpoint", ask);

                Some((moment, name))
            };

            (0..ROUNDS).filter_map(kept).collect::<Vec<_>>()
        };

        let named: Vec<(String, String)> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..WORKERS).map(|w| scope.spawn(move || work(w))).collect();

            workers
                .into_iter()
                .flat_map(|worker| worker.join().unwrap())
                .collect()
        });

        let store = Store::new(&studio.settings, None);
        let timeline = store.load().unwrap();

        assert_eq!(named.len(), WORKERS * ROUNDS);
        assert_eq!(timeline.moments.len(), WORKERS * ROUNDS);

        for (moment, name) in named {
            assert_eq!(timeline.find(&moment).unwrap().name, name);
        }

        for object in timeline.objects() {
            let stored = [STATE, TABLE].map(|kind| store.object(&object, kind).exists());

            assert!(stored.contains(&true), "{object} is gone");
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recording_can_stop_and_the_stored_copies_can_be_erased() {
        let (dir, csv) = sales("off");
        let studio = attached(&dir);
        let opened = call(&studio, "datasets.open", json!({ "path": csv }));
        let id = opened["id"].clone();
        let list = || call(&studio, "timeline.list", json!({ "project": null }));

        call(&studio, "timeline.record", chart(&id, "bar"));
        call(&studio, "timeline.recording", json!({ "on": false }));

        let skipped = call(&studio, "timeline.record", chart(&id, "line"));

        assert_eq!(skipped["recorded"], json!(false));
        assert_eq!(list()["moments"].as_array().unwrap().len(), 1);
        assert_eq!(list()["recording"], json!(false));

        let mut asked = chart(&id, "pie");

        asked["asked"] = json!(true);

        assert_eq!(
            call(&studio, "timeline.record", asked)["recorded"],
            json!(true)
        );

        let mut other = chart(&id, "bar");

        other["project"] = json!(dir.join("other.sera"));
        other["asked"] = json!(true);
        call(&studio, "timeline.record", other.clone());
        call(&studio, "timeline.erase", json!({ "project": null }));

        assert_eq!(list()["stored"]["objects"], json!(0));
        assert!(list()["moments"].as_array().unwrap().is_empty());

        let there = |ask: &Value| call(&studio, "timeline.list", ask.clone())["stored"].clone();

        assert_ne!(there(&other)["objects"], json!(0));

        call(&studio, "timeline.erase", json!({ "every": true }));

        assert_eq!(there(&other)["objects"], json!(0));

        call(&studio, "timeline.recording", json!({ "on": true }));

        assert_eq!(list()["recording"], json!(true));

        let _ = std::fs::remove_dir_all(dir);
    }

    fn attached(dir: &Path) -> Studio {
        let studio = Studio::default();

        studio.settings.attach(&dir.join("settings.json"));

        studio
    }

    fn call(studio: &Studio, endpoint: &str, args: Value) -> Value {
        dispatch(studio, endpoint, &args).unwrap()
    }

    fn chart(id: &Value, family: &str) -> Value {
        json!({
            "project": null,
            "active": id,
            "chart": { "family": family, "methods": [] },
        })
    }

    fn named<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
        list.as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item[key].as_str())
            .collect()
    }

    #[test]
    fn records_restores_exactly_and_compares_moments() {
        let dir = std::env::temp_dir().join(format!("sera-timeline-{}", std::process::id()));
        let csv = dir.join("sales.csv");

        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&csv, "region,revenue\nNorth,10\nSouth,20\nWest,30\n").unwrap();

        let studio = attached(&dir);
        let opened = call(&studio, "datasets.open", json!({ "path": csv }));
        let id = opened["id"].clone();

        let first = call(&studio, "timeline.record", chart(&id, "bar"));
        let again = call(&studio, "timeline.record", chart(&id, "bar"));

        assert_eq!(first["recorded"], json!(true));
        assert_eq!(again["recorded"], json!(false));

        let keep = json!({
            "action": "keep_where",
            "enabled": true,
            "column": "region",
            "operator": "ne",
            "value": "West",
            "targets": [],
            "rows": [],
        });

        call(
            &studio,
            "processes.set",
            json!({ "id": id, "processes": [keep] }),
        );

        let second = call(&studio, "timeline.record", chart(&id, "line"));
        let areas = named(&second["moment"]["changes"], "area");

        assert_eq!(areas, ["processes", "chart"]);
        assert_eq!(second["moment"]["data"][0]["rows"], json!(2));
        assert_eq!(Store::new(&studio.settings, None).usage().0, 4);

        let start = first["moment"]["id"].as_str().unwrap().to_owned();
        let latest = second["moment"]["id"].as_str().unwrap().to_owned();

        let name = json!({ "project": null, "moment": start, "name": "before cleanup" });
        let saved = call(&studio, "timeline.checkpoint", name);

        assert_eq!(saved["name"], json!("before cleanup"));

        let pair = json!({ "project": null, "before": start, "after": latest });
        let compared = call(&studio, "timeline.compare", pair);
        let added = compared["code"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l[0] == "added" && l[1].as_str().is_some_and(|t| t.contains("west")));

        assert_eq!(compared["labels"][0], json!("before cleanup"));
        assert_eq!(compared["chart"][0]["path"], json!("/family"));
        assert_eq!(compared["data"][0]["same"], json!(false));
        assert!(added);

        let earlier = json!({ "project": null, "moment": start, "index": 0 });
        let (_, table) = side(&studio, &earlier).unwrap();

        assert_eq!(table.shape().0, 3);

        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&csv, "region,revenue\nEast,99\n").unwrap();

        let back = json!({ "project": null, "moment": start });
        let restored = call(&studio, "timeline.restore", back);

        assert_eq!(restored["exact"], json!(true));
        assert_eq!(restored["datasets"][0]["rows"], json!(3));
        assert_eq!(restored["chart"]["family"], json!("bar"));
        assert!(restored.get("path").is_none());

        let reloaded = attached(&dir);
        let listed = call(&reloaded, "timeline.list", json!({ "project": null }));

        assert_eq!(listed["head"], json!(start));
        assert_eq!(listed["moments"].as_array().unwrap().len(), 2);

        call(
            &studio,
            "timeline.record",
            chart(&restored["active"], "pie"),
        );

        let listed = call(&studio, "timeline.list", json!({ "project": null }));

        assert_eq!(named(&listed["branches"], "name"), ["main", "branch"]);
        assert_eq!(listed["line"].as_array().unwrap().len(), 2);

        let fork = json!({ "project": null, "moment": latest, "name": "cleanup" });
        let branched = call(&studio, "timeline.branch", fork);

        assert_eq!(branched["branch"], json!("cleanup"));
        assert_eq!(branched["datasets"][0]["rows"], json!(2));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_of_the_dashboard_filters_is_a_moment_that_comes_back() {
        let dir =
            std::env::temp_dir().join(format!("sera-timeline-filters-{}", std::process::id()));
        let csv = dir.join("sales.csv");

        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&csv, "region,revenue\nNorth,10\nSouth,20\n").unwrap();

        let studio = attached(&dir);
        let opened = call(&studio, "datasets.open", json!({ "path": csv }));
        let id = opened["id"].clone();

        let filtered = |values: &[&str]| {
            json!({
                "project": null,
                "active": id,
                "filters": [{ "column": "region", "values": values }],
            })
        };

        let north = call(&studio, "timeline.record", filtered(&["North"]));
        let south = call(&studio, "timeline.record", filtered(&["South"]));

        assert_eq!(named(&south["moment"]["changes"], "area"), ["filters"]);

        let back = json!({ "project": null, "moment": north["moment"]["id"] });
        let restored = call(&studio, "timeline.restore", back);

        assert_eq!(restored["filters"][0]["values"], json!(["North"]));

        let _ = std::fs::remove_dir_all(dir);
    }
}
