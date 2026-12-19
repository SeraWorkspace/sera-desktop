use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn get(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(studio.settings.all())
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let key: String = arg(args, "key")?;
    studio.settings.set(&key, arg(args, "value")?)?;
    Ok(json!(true))
}

inventory::submit! { Endpoint("settings.get", get) }
inventory::submit! { Endpoint("settings.set", set) }
