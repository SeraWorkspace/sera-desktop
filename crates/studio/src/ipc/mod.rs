mod args;
pub(crate) mod endpoints;
mod fault;

use serde_json::Value;
use tauri::State;

use crate::{
    journal::{Actor, Trace},
    Studio,
};

pub use args::arg;
pub use fault::Fault;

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
    Trace::follow(studio, actor, endpoint, args, || found.handle(studio, args))
}

#[tauri::command]
pub async fn call(
    studio: State<'_, Studio>,
    endpoint: String,
    args: Value,
) -> Result<Value, Fault> {
    dispatch(&studio, &endpoint, &args)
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
