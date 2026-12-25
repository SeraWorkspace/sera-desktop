use std::time::Instant;

use serde_json::{json, Value};

use sera_desktop_core::insight::{self, Frame};

use super::explore::Snapshot;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    Studio,
};

fn detectors(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(insight::all()
        .iter()
        .map(|d| json!({ "id": d.id(), "title": d.title() }))
        .collect())
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "detector")?;

    let detector =
        insight::find(&name).ok_or_else(|| Fault::new(format!("no detector named {name}")))?;

    let snapshot = Snapshot::take(studio, args)?;
    let started = Instant::now();
    let frame = Frame::new(&snapshot.0);

    let found: Vec<Value> = insight::run(detector, &frame)
        .into_iter()
        .map(|found| {
            let origin: Vec<u32> = found.rows.iter().map(|&r| snapshot.source(r)).collect();
            let mut value = json!(found);
            value["origin"] = json!(origin);
            value
        })
        .collect();

    Ok(json!({
        "detector": detector.id(),
        "title": detector.title(),
        "insights": found,
        "rows": frame.rows,
        "sampled": frame.sample.len(),
        "took": started.elapsed().as_secs_f64() * 1000.0,
    }))
}

inventory::submit! { Endpoint("insights.detectors", detectors) }
inventory::submit! { Endpoint("insights.run", run) }
inventory::submit! { Grant("insights.detectors", Role::Viewer) }
inventory::submit! { Grant("insights.run", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn runs_each_detector_on_the_open_table() {
        let dir = std::env::temp_dir().join(format!("sera-insights-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pairs.csv");

        let rows: String = (0..80)
            .map(|i| format!("{i},{},{}\n", i * 3, if i == 40 { 5000 } else { i % 6 }))
            .collect();

        std::fs::write(&path, format!("a,b,c\n{rows}")).unwrap();
        let studio = Studio::default();

        let id =
            dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();

        let listed = dispatch(&studio, "insights.detectors", &json!({})).unwrap();

        assert!(listed
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == "outlier"));

        let related = dispatch(
            &studio,
            "insights.run",
            &json!({ "id": id, "detector": "correlation" }),
        )
        .unwrap();

        assert_eq!(related["insights"][0]["columns"], json!(["a", "b"]));
        assert_eq!(related["insights"][0]["chart"]["family"], "scatter");

        let far = dispatch(
            &studio,
            "insights.run",
            &json!({ "id": id, "detector": "outlier" }),
        )
        .unwrap();

        assert_eq!(far["insights"][0]["origin"], json!([40]));
        assert_eq!(far["rows"], 80);

        assert!(dispatch(
            &studio,
            "insights.run",
            &json!({ "id": id, "detector": "nope" })
        )
        .is_err());
    }
}
