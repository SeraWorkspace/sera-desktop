mod collector;
mod level;
pub mod probe;
pub mod sink;

use std::{
    cell::RefCell,
    sync::atomic::{AtomicU64, AtomicU8, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Map, Value};

pub use collector::{Collector, Window};
pub use level::{Level, LEVELS};
pub use sink::Sink;

pub const CACHE_HITS: &str = "cache_hits";
pub const CACHE_MISSES: &str = "cache_misses";

pub const METRICS: [(&str, &str, &str); 14] = [
    ("duration_ms", "Duration", "ms"),
    ("cpu_ms", "CPU time", "ms"),
    ("memory", "Memory", "bytes"),
    ("memory_peak", "Peak memory", "bytes"),
    ("memory_delta", "Memory change", "bytes"),
    ("rows_in", "Rows in", "rows"),
    ("rows_out", "Rows out", "rows"),
    ("columns_in", "Columns in", "columns"),
    ("columns_out", "Columns out", "columns"),
    ("bytes_read", "Read", "bytes"),
    ("bytes_written", "Written", "bytes"),
    (CACHE_HITS, "Cache hits", "lookups"),
    (CACHE_MISSES, "Cache misses", "lookups"),
    ("errors", "Errors", "errors"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub run: u64,
    pub parent: Option<u64>,
    pub source: String,
    pub action: String,
    pub detail: String,
    pub level: Level,
    pub start: u128,
    pub end: u128,
    pub metrics: Map<String, Value>,
    pub error: Option<String>,
    pub stack: Vec<String>,
    pub link: Value,
}

impl Entry {
    pub fn duration_ms(&self) -> f64 {
        self.metrics
            .get("duration_ms")
            .and_then(Value::as_f64)
            .unwrap_or_default()
    }

    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "run": self.run,
            "parent": self.parent,
            "source": self.source,
            "action": self.action,
            "detail": self.detail,
            "level": self.level.name(),
            "start": self.start,
            "end": self.end,
            "metrics": self.metrics,
            "error": self.error,
            "stack": self.stack,
            "link": self.link,
        })
    }
}

struct Open {
    id: u64,
    run: u64,
    action: String,
    counts: Map<String, Value>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);
static FLOOR: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
}

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
}

pub fn floor(level: Level) {
    FLOOR.store(level.rank(), Ordering::Relaxed);
}

pub fn count(key: &str) {
    OPEN.with(|open| {
        if let Some(innermost) = open.borrow_mut().last_mut() {
            let counted = innermost
                .counts
                .get(key)
                .and_then(Value::as_u64)
                .unwrap_or(0);
            innermost.counts.insert(key.to_owned(), json!(counted + 1));
        }
    });
}

pub fn current() -> Option<u64> {
    OPEN.with(|open| open.borrow().last().map(|innermost| innermost.run))
}

pub struct Span {
    id: u64,
    run: u64,
    parent: Option<u64>,
    source: String,
    action: String,
    detail: String,
    level: Level,
    began: Instant,
    start: u128,
    readings: Vec<(&'static Collector, Value)>,
    metrics: Map<String, Value>,
    link: Value,
    done: bool,
}

pub fn span(source: &str, action: &str) -> Span {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (run, parent) = OPEN.with(|open| {
        open.borrow()
            .last()
            .map_or((id, None), |outer| (outer.run, Some(outer.id)))
    });
    OPEN.with(|open| {
        open.borrow_mut().push(Open {
            id,
            run,
            action: action.to_owned(),
            counts: Map::new(),
        })
    });
    probe::watch();
    Span {
        id,
        run,
        parent,
        source: source.to_owned(),
        action: action.to_owned(),
        detail: String::new(),
        level: Level::Info,
        began: Instant::now(),
        start: now(),
        readings: collector::all().map(|c| (c, c.begin())).collect(),
        metrics: Map::new(),
        link: Value::Null,
        done: false,
    }
}

impl Span {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn run(&self) -> u64 {
        self.run
    }

    pub fn detail(&mut self, detail: impl Into<String>) -> &mut Self {
        self.detail = detail.into();
        self
    }

    pub fn level(&mut self, level: Level) -> &mut Self {
        self.level = level;
        self
    }

    pub fn note(&mut self, key: &str, value: impl Into<Value>) -> &mut Self {
        self.metrics.insert(key.to_owned(), value.into());
        self
    }

    pub fn link(&mut self, link: Value) -> &mut Self {
        self.link = link;
        self
    }

    pub fn finish(mut self, error: Option<String>) -> Entry {
        self.close(error)
    }

    fn close(&mut self, error: Option<String>) -> Entry {
        self.done = true;
        let window = Window {
            began: self.began,
            ended: Instant::now(),
        };
        let measured: Vec<_> = self
            .readings
            .iter()
            .flat_map(|(collector, begun)| collector.end(begun, &window))
            .collect();
        let (stack, counts) = OPEN.with(|open| {
            let mut open = open.borrow_mut();
            let stack: Vec<String> = open.iter().map(|o| o.action.clone()).collect();
            let at = open.iter().rposition(|o| o.id == self.id);
            let counts = at.map(|at| open.remove(at).counts).unwrap_or_default();
            (stack, counts)
        });
        let mut metrics = Map::new();
        metrics.insert(
            "duration_ms".into(),
            json!(window.ended.duration_since(window.began).as_secs_f64() * 1000.0),
        );
        measured
            .into_iter()
            .for_each(|(key, value)| drop(metrics.insert(key.into(), value)));
        metrics.extend(counts);
        metrics.extend(std::mem::take(&mut self.metrics));
        let entry = Entry {
            id: self.id,
            run: self.run,
            parent: self.parent,
            source: std::mem::take(&mut self.source),
            action: std::mem::take(&mut self.action),
            detail: std::mem::take(&mut self.detail),
            level: match error {
                Some(_) => Level::Error,
                None => self.level,
            },
            start: self.start,
            end: now(),
            metrics,
            stack: match error {
                Some(_) => stack,
                None => Vec::new(),
            },
            error,
            link: std::mem::take(&mut self.link),
        };
        emit(&entry);
        entry
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        if !self.done {
            self.close(Some("stopped before it finished".into()));
        }
    }
}

pub fn emit(entry: &Entry) {
    if entry.level.rank() < FLOOR.load(Ordering::Relaxed) {
        return;
    }
    sink::all().for_each(|sink| sink.write(entry));
}

pub fn measure<T, E: ToString>(
    source: &str,
    action: &str,
    run: impl FnOnce(&mut Span) -> Result<T, E>,
) -> Result<T, E> {
    let mut span = span(source, action);
    let result = run(&mut span);
    span.finish(result.as_ref().err().map(ToString::to_string));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    static SERIAL: Mutex<()> = Mutex::new(());

    fn serial() -> MutexGuard<'static, ()> {
        SERIAL
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn mine(run: u64) -> Vec<Entry> {
        sink::recent()
            .into_iter()
            .filter(|e| e.run == run)
            .collect()
    }

    #[test]
    fn nested_spans_share_their_run_and_count_cache_lookups() {
        let _serial = serial();
        let mut outer = span("script", "scripts.run");
        outer.detail("sales.csv").note("rows_in", 3);
        let run = outer.run();
        let inner: Result<(), String> = measure("chart", "charts.shape", |span| {
            count(CACHE_HITS);
            count(CACHE_HITS);
            count(CACHE_MISSES);
            span.note("rows_out", 2);
            Ok(())
        });
        assert!(inner.is_ok());
        assert_eq!(current(), Some(run));
        let entry = outer.finish(None);
        assert_eq!(current(), None);
        let logged = mine(run);
        assert_eq!(logged.len(), 2);
        let (chart, script) = (&logged[0], &logged[1]);
        assert_eq!((chart.parent, chart.run), (Some(entry.id), run));
        assert_eq!(chart.metrics[CACHE_HITS], json!(2));
        assert_eq!(chart.metrics[CACHE_MISSES], json!(1));
        assert!(!script.metrics.contains_key(CACHE_HITS));
        assert_eq!(script.metrics["rows_in"], json!(3));
        [
            "duration_ms",
            "cpu_ms",
            "memory",
            "memory_peak",
            "memory_delta",
        ]
        .iter()
        .for_each(|key| assert!(script.metrics.contains_key(*key), "{key}"));
        assert_eq!(script.json()["level"], json!("info"));
    }

    #[test]
    fn failures_carry_their_message_and_the_chain_of_actions() {
        let _serial = serial();
        let mut outer = span("cell", "notebooks.run");
        let run = outer.run();
        let failed: Result<(), String> =
            measure("import", "datasets.open", |_| Err("no such file".into()));
        assert!(failed.is_err());
        outer.link(json!({ "cell": 2 }));
        drop(outer);
        let logged = mine(run);
        assert_eq!(logged[0].level, Level::Error);
        assert_eq!(logged[0].error.as_deref(), Some("no such file"));
        assert_eq!(logged[0].stack, ["notebooks.run", "datasets.open"]);
        assert_eq!(
            logged[1].error.as_deref(),
            Some("stopped before it finished")
        );
        assert_eq!(logged[1].link, json!({ "cell": 2 }));
    }

    #[test]
    fn the_file_sink_rotates_by_size() {
        let _serial = serial();
        let dir = std::env::temp_dir().join(format!("sera-activity-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("runs.jsonl");
        sink::write_to(&path, 300);
        let mut written = span("export", "export.text");
        written.detail("x".repeat(400));
        let run = written.run();
        written.finish(None);
        let mut second = span("export", "export.text");
        second.detail("second");
        second.finish(None);
        let first = std::fs::read_to_string(sink::rotated(&path, 1)).unwrap();
        assert!(first.contains(&format!("\"run\":{run}")));
        assert!(std::fs::read_to_string(&path).unwrap().contains("second"));
        assert_eq!(sink::file(), Some(path));
    }
}
