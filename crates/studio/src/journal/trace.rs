use serde_json::Value;

use crate::{ipc::Fault, Studio};

use super::Actor;

pub enum Source {
    Result(&'static str),
    Dataset(&'static str),
}

pub struct Trace(pub &'static str, pub &'static str, pub Source);

inventory::collect!(Trace);

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

impl Trace {
    pub fn find(endpoint: &str) -> Option<&'static Trace> {
        inventory::iter::<Trace>
            .into_iter()
            .find(|t| t.0 == endpoint)
    }

    pub fn kind(&self) -> &'static str {
        self.1
    }

    pub fn before(&self, studio: &Studio, args: &Value) -> Option<String> {
        let Source::Dataset(pointer) = self.2 else {
            return None;
        };
        let id = args.pointer(pointer)?.as_u64()?;
        let session = studio.session();
        crate::studio::dataset(&session, id as usize)
            .ok()
            .map(|d| d.name().to_owned())
    }

    pub fn detail(&self, result: &Value, before: Option<String>) -> Option<String> {
        match self.2 {
            Source::Result(pointer) => result.pointer(pointer).map(|value| text(Some(value))),
            Source::Dataset(_) => Some(before.unwrap_or_default()),
        }
    }

    pub fn follow<F>(
        studio: &Studio,
        actor: &Actor,
        endpoint: &str,
        args: &Value,
        run: F,
    ) -> Result<Value, Fault>
    where
        F: FnOnce() -> Result<Value, Fault>,
    {
        let Some(trace) = Self::find(endpoint) else {
            return run();
        };
        let before = trace.before(studio, args);
        let result = run()?;
        if let Some(detail) = trace.detail(&result, before) {
            studio.journal.record(actor, trace.kind(), &detail)?;
        }
        Ok(result)
    }
}
