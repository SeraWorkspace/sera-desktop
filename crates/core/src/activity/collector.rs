use std::time::Instant;

use serde_json::{json, Value};

use super::probe;

pub struct Window {
    pub began: Instant,
    pub ended: Instant,
}

pub type Begin = fn() -> Value;
pub type End = fn(&Value, &Window) -> Vec<(&'static str, Value)>;

pub struct Collector(pub &'static str, pub &'static str, pub Begin, pub End);

impl Collector {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn begin(&self) -> Value {
        (self.2)()
    }

    pub fn end(&self, begun: &Value, window: &Window) -> Vec<(&'static str, Value)> {
        (self.3)(begun, window)
    }
}

inventory::collect!(Collector);

pub fn all() -> impl Iterator<Item = &'static Collector> {
    inventory::iter::<Collector>.into_iter()
}

fn memory_now() -> Value {
    json!(probe::resident())
}

fn memory(begun: &Value, window: &Window) -> Vec<(&'static str, Value)> {
    let (Some(before), Some(after)) = (begun.as_u64(), probe::resident()) else {
        return Vec::new();
    };
    let peak = probe::peak(window.began, window.ended)
        .unwrap_or(after)
        .max(before)
        .max(after);
    vec![
        ("memory", json!(after)),
        ("memory_peak", json!(peak)),
        ("memory_delta", json!(after as i64 - before as i64)),
    ]
}

fn cpu_now() -> Value {
    json!(probe::cpu().map(|spent| spent.as_micros() as u64))
}

fn cpu(begun: &Value, _: &Window) -> Vec<(&'static str, Value)> {
    let (Some(before), Some(after)) = (begun.as_u64(), probe::cpu()) else {
        return Vec::new();
    };
    let spent = (after.as_micros() as u64).saturating_sub(before);
    vec![("cpu_ms", json!(spent as f64 / 1000.0))]
}

inventory::submit! { Collector("memory", "Memory", memory_now, memory) }
inventory::submit! { Collector("cpu", "CPU time", cpu_now, cpu) }
