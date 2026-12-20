use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    Studio,
};

fn start(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let url: String = arg(args, "url")?;
    let path = studio
        .downloads
        .fetch(&id, &url, &studio.settings.directory())?;
    let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
    Ok(json!({ "path": path, "url": url, "bytes": bytes }))
}

fn progress(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    Ok(studio.downloads.get(&id).map_or(Value::Null, |transfer| {
        let (received, total) = transfer.progress();
        json!({ "received": received, "total": total })
    }))
}

fn cancel(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    Ok(json!(studio
        .downloads
        .get(&id)
        .map(|transfer| transfer.cancel())
        .is_some()))
}

inventory::submit! { Endpoint("downloads.start", start) }
inventory::submit! { Endpoint("downloads.progress", progress) }
inventory::submit! { Endpoint("downloads.cancel", cancel) }
inventory::submit! { Kind("dataset.download", "Downloaded a file") }
inventory::submit! { Trace("downloads.start", "dataset.download", Source::Result("/url")) }
