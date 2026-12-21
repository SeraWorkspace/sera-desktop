use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::project::{reopen, write};
use crate::{
    ipc::{Endpoint, Fault},
    Studio,
};

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn state(studio: &Studio) -> Value {
    std::fs::read_to_string(studio.recovery.state(&studio.settings))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    if studio.recovery.pending() {
        return Ok(json!({ "skipped": true }));
    }
    if studio.session().datasets().is_empty() {
        studio.recovery.discard(&studio.settings);
        return Ok(json!({ "cleared": true }));
    }
    let saved = write(studio, &studio.recovery.snapshot(&studio.settings), args)?;
    let state = json!({
        "project": args.get("project").cloned().unwrap_or(Value::Null),
        "datasets": saved["datasets"],
        "saved": now(),
    });
    std::fs::write(studio.recovery.state(&studio.settings), state.to_string())?;
    Ok(state)
}

fn check(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let available =
        studio.recovery.pending() && studio.recovery.snapshot(&studio.settings).exists();
    let mut found = state(studio);
    found["available"] = json!(available);
    Ok(found)
}

fn restore(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut opened = reopen(studio, &studio.recovery.snapshot(&studio.settings))?;
    opened["project"] = state(studio)["project"].clone();
    studio.recovery.settle();
    Ok(opened)
}

fn discard(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    studio.recovery.discard(&studio.settings);
    Ok(json!(true))
}

inventory::submit! { Endpoint("recovery.save", save) }
inventory::submit! { Endpoint("recovery.check", check) }
inventory::submit! { Endpoint("recovery.restore", restore) }
inventory::submit! { Endpoint("recovery.discard", discard) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn launched(file: &std::path::Path) -> Studio {
        let studio = Studio::default();
        studio.settings.attach(file);
        studio.recovery.start(&studio.settings).unwrap();
        studio
    }

    #[test]
    fn restores_the_session_after_a_crash_only() {
        let file = std::env::temp_dir()
            .join(format!("sera-autosave-{}", std::process::id()))
            .join("settings.json");
        let first = launched(&file);
        assert_eq!(
            dispatch(&first, "recovery.save", &json!({})).unwrap()["cleared"],
            json!(true)
        );
        let sample = dispatch(&first, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let chart = json!({ "family": "bar", "title": "Revenue" });
        let saved = dispatch(
            &first,
            "recovery.save",
            &json!({ "active": sample["id"], "chart": chart, "project": "C:/work/q3.sera" }),
        )
        .unwrap();
        assert_eq!(saved["datasets"], json!(1));

        let crashed = launched(&file);
        let found = dispatch(&crashed, "recovery.check", &Value::Null).unwrap();
        assert_eq!(
            (found["available"].clone(), found["datasets"].clone()),
            (json!(true), json!(1))
        );
        assert_eq!(
            dispatch(&crashed, "recovery.save", &json!({})).unwrap()["skipped"],
            json!(true)
        );
        let restored = dispatch(&crashed, "recovery.restore", &Value::Null).unwrap();
        assert_eq!(restored["chart"], chart);
        assert_eq!(restored["project"], json!("C:/work/q3.sera"));
        assert_eq!(restored["datasets"].as_array().unwrap().len(), 1);
        crashed.recovery.finish(&crashed.settings);

        let clean = launched(&file);
        assert_eq!(
            dispatch(&clean, "recovery.check", &Value::Null).unwrap()["available"],
            json!(false)
        );
    }
}
