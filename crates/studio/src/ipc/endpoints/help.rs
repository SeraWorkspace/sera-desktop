use serde_json::Value;

use crate::{
    crashes::browse,
    ipc::{Endpoint, Fault},
    Studio,
};

const DOCS: &str = "https://seraworkspace.github.io/Sera-workspace/introduction.html";

fn docs(_: &Studio, _: &Value) -> Result<Value, Fault> {
    browse(DOCS)?;
    Ok(Value::Null)
}

inventory::submit! { Endpoint("help.docs", docs) }
