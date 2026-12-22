use std::path::PathBuf;

use sera_desktop_core::DatasetId;
use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    streams::{self, Feed, Stream},
    Studio,
};

use super::scripts;

fn summary(stream: &Stream) -> Value {
    json!({
        "id": stream.id,
        "feed": stream.feed.id(),
        "target": stream.target,
        "path": stream.path,
        "lines": stream.flow.lines(),
        "running": stream.flow.running(),
        "error": stream.flow.error(),
    })
}

fn found(studio: &Studio, args: &Value) -> Result<std::sync::Arc<Stream>, Fault> {
    let id: usize = arg(args, "id")?;
    studio
        .streams
        .get(id)
        .ok_or_else(|| Fault::new(format!("stream {id} is not open")))
}

fn feeds(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(streams::all()
        .iter()
        .map(|feed| json!({ "id": feed.id(), "title": feed.title(), "hint": feed.hint() }))
        .collect())
}

fn start(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let feed: String = arg(args, "feed")?;
    let target: String = arg(args, "target")?;
    let name: Option<String> = arg(args, "name")?;
    let feed = Feed::find(&feed).ok_or_else(|| Fault::new(format!("no {feed} feed")))?;
    let folder = studio.settings.directory().join(streams::FOLDER);
    let stream = studio.streams.start(
        feed,
        target.trim(),
        name.as_deref().unwrap_or(feed.id()),
        &folder,
    )?;
    Ok(summary(&stream))
}

fn state(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let stream = found(studio, args)?;
    Ok(summary(&stream))
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(studio
        .streams
        .list()
        .iter()
        .map(|stream| summary(stream))
        .collect())
}

fn poll(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let stream = found(studio, args)?;
    let dataset: usize = arg(args, "dataset")?;
    let changed = studio.session().reload(DatasetId(dataset))?;
    let mut state = summary(&stream);
    if changed {
        let steps = studio
            .session()
            .dataset(DatasetId(dataset))
            .map(|d| d.scripts.clone())
            .unwrap_or_default();
        state["dataset"] = scripts::rerun(studio, dataset, steps, false)?["dataset"].take();
    }
    state["changed"] = json!(changed);
    Ok(state)
}

fn stop(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let stream = found(studio, args)?;
    stream.flow.stop();
    Ok(summary(&stream))
}

fn forget(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    Ok(json!(studio.streams.forget(id)))
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let stream = found(studio, args)?;
    let path: PathBuf = arg(args, "path")?;
    let bytes = std::fs::copy(&stream.path, &path).map_err(|e| Fault::new(e.to_string()))?;
    Ok(json!({ "path": path, "bytes": bytes }))
}

inventory::submit! { Endpoint("streams.feeds", feeds) }
inventory::submit! { Endpoint("streams.start", start) }
inventory::submit! { Endpoint("streams.state", state) }
inventory::submit! { Endpoint("streams.list", list) }
inventory::submit! { Endpoint("streams.poll", poll) }
inventory::submit! { Endpoint("streams.stop", stop) }
inventory::submit! { Endpoint("streams.forget", forget) }
inventory::submit! { Endpoint("streams.save", save) }
inventory::submit! { Kind("dataset.stream", "Started a live stream") }
inventory::submit! { Trace("streams.start", "dataset.stream", Source::Result("/target")) }

#[cfg(test)]
mod tests {
    use std::{io::Write, thread, time::Duration};

    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn a_stream_opens_as_a_dataset_that_grows() {
        let dir = std::env::temp_dir().join(format!("sera-stream-ipc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("feed.csv");
        std::fs::write(&source, "t,value\n1,10\n2,11\n").unwrap();
        let studio = Studio::default();
        let feeds = dispatch(&studio, "streams.feeds", &json!({})).unwrap();
        assert!(feeds
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["id"] == "replay"));
        let started = dispatch(
            &studio,
            "streams.start",
            &json!({ "feed": "file", "target": source, "name": "feed" }),
        )
        .unwrap();
        let id = started["id"].clone();
        while dispatch(&studio, "streams.state", &json!({ "id": id })).unwrap()["lines"] != json!(3)
        {
            thread::sleep(Duration::from_millis(20));
        }
        let opened = dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": started["path"] }),
        )
        .unwrap();
        assert_eq!(opened["rows"], json!(2));
        std::fs::OpenOptions::new()
            .append(true)
            .open(&source)
            .unwrap()
            .write_all(b"3,12\n")
            .unwrap();
        let mut polled = json!({});
        for _ in 0..250 {
            thread::sleep(Duration::from_millis(20));
            polled = dispatch(
                &studio,
                "streams.poll",
                &json!({ "id": id, "dataset": opened["id"] }),
            )
            .unwrap();
            if polled["changed"] == json!(true) {
                break;
            }
        }
        assert_eq!(polled["dataset"]["rows"], json!(3));
        let copy = dir.join("recorded.csv");
        let saved = dispatch(&studio, "streams.save", &json!({ "id": id, "path": copy })).unwrap();
        assert!(saved["bytes"].as_u64().unwrap() > 0);
        dispatch(&studio, "streams.stop", &json!({ "id": id })).unwrap();
        assert_eq!(
            dispatch(&studio, "streams.forget", &json!({ "id": id })).unwrap(),
            json!(true)
        );
    }
}
