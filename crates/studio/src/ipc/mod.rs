mod args;
pub(crate) mod endpoints;
mod fault;
pub mod logged;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::{
    journal::{Actor, Trace},
    live::Live,
    Studio,
};

pub use args::arg;
pub use fault::Fault;
pub use logged::Logged;

pub type Handler = fn(&Studio, &Value) -> Result<Value, Fault>;

pub struct Endpoint(pub &'static str, pub Handler);

impl Endpoint {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn handle(&self, studio: &Studio, args: &Value) -> Result<Value, Fault> {
        (self.1)(studio, args)
    }
}

inventory::collect!(Endpoint);

pub fn all() -> impl Iterator<Item = &'static Endpoint> {
    inventory::iter::<Endpoint>.into_iter()
}

pub fn find(name: &str) -> Option<&'static Endpoint> {
    all().find(|e| e.name() == name)
}

pub fn dispatch(studio: &Studio, endpoint: &str, args: &Value) -> Result<Value, Fault> {
    dispatch_as(studio, &studio.actor(), endpoint, args)
}

pub fn dispatch_as(
    studio: &Studio,
    actor: &Actor,
    endpoint: &str,
    args: &Value,
) -> Result<Value, Fault> {
    let found =
        find(endpoint).ok_or_else(|| Fault::new(format!("no endpoint named {endpoint}")))?;
    let handle = || match Logged::find(endpoint) {
        Some(logged) => logged.follow(studio, args, || found.handle(studio, args)),
        None => found.handle(studio, args),
    };
    let result = actor.acting(|| Trace::follow(studio, actor, endpoint, args, handle))?;
    if let Some(trace) = Trace::find(endpoint) {
        studio.live.changed(actor, trace.kind());
    }
    Ok(result)
}

#[tauri::command]
pub async fn call(app: AppHandle, endpoint: String, args: Value) -> Result<Value, Fault> {
    tauri::async_runtime::spawn_blocking(move || {
        Live::route(&app.state::<Studio>(), &endpoint, &args)
    })
    .await
    .map_err(|e| Fault::new(e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_names_are_unique_and_namespaced() {
        let names: Vec<_> = all().map(Endpoint::name).collect();
        assert!(names
            .iter()
            .all(|n| names.iter().filter(|o| *o == n).count() == 1));
        assert!(names.iter().all(|n| n.split_once('.').is_some()));
    }

    #[test]
    fn unknown_endpoints_fail_with_their_name() {
        let error = dispatch(&Studio::default(), "nope.nothing", &Value::Null).unwrap_err();
        assert!(error.to_string().contains("nope.nothing"));
    }
}
