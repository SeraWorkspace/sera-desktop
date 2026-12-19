use serde::de::DeserializeOwned;
use serde_json::Value;

use super::Fault;

pub fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, Fault> {
    let value = args.get(key).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value).map_err(|e| Fault::new(format!("argument {key}: {e}")))
}
