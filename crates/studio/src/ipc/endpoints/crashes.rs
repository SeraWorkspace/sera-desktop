use serde_json::{json, Value};

use crate::{
    crashes::{browse, Report},
    ipc::{arg, Endpoint, Fault},
    Studio,
};

const ASK: &str = "crashReports";
const KINDS: [&str; 2] = ["ui", "panic"];

fn asking(studio: &Studio) -> bool {
    studio
        .settings
        .get(ASK)
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let reports: Vec<_> = studio
        .crashes
        .pending()
        .into_iter()
        .map(|report| json!({ "id": report.id, "at": report.at, "kind": report.kind, "message": report.message, "text": report.text() }))
        .collect();
    Ok(json!({ "ask": asking(studio), "reports": reports }))
}

fn record(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let kind: String = arg(args, "kind")?;
    let kind = KINDS.iter().find(|k| **k == kind).copied().unwrap_or("ui");
    let text = |key: &str| {
        args.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let report = Report::new(kind, &text("message"), &text("location"), &text("trace"));
    studio.crashes.record(&report)?;
    Ok(json!({ "id": report.id }))
}

fn send(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let report = studio
        .crashes
        .find(&id)
        .ok_or_else(|| Fault::new(format!("no crash report {id}")))?;
    browse(&report.issue())?;
    studio.crashes.forget(&id);
    Ok(Value::Null)
}

fn discard(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ids: Vec<String> = arg(args, "ids")?;
    ids.iter().for_each(|id| studio.crashes.forget(id));
    Ok(Value::Null)
}

fn ask(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ask: bool = arg(args, "ask")?;
    studio.settings.set(ASK, json!(ask))?;
    Ok(json!({ "ask": ask }))
}

inventory::submit! { Endpoint("crashes.list", list) }
inventory::submit! { Endpoint("crashes.record", record) }
inventory::submit! { Endpoint("crashes.send", send) }
inventory::submit! { Endpoint("crashes.discard", discard) }
inventory::submit! { Endpoint("crashes.ask", ask) }
