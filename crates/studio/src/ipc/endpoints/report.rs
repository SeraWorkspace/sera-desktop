use std::{path::PathBuf, time::SystemTime};

use serde_json::{json, Value};

use super::export::render_pages;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

fn pdf(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let pages: Vec<String> = arg(args, "pages")?;
    let path: PathBuf = arg(args, "path")?;

    let bytes = render_pages(&pages)?;
    std::fs::write(&path, &bytes)?;

    Ok(json!({ "path": path, "pages": pages.len(), "bytes": bytes.len() }))
}

fn millis(time: SystemTime) -> Option<u128> {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis())
}

fn freshness(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ids: Vec<usize> = arg(args, "ids")?;
    let session = studio.session();

    let found: Vec<Value> = ids
        .iter()
        .filter_map(|id| dataset(&session, *id).ok())
        .map(|dataset| {
            let modified = std::fs::metadata(&dataset.path)
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(millis);

            json!({ "id": dataset.id.0, "name": dataset.name(), "modified": modified })
        })
        .collect();

    Ok(json!({ "datasets": found }))
}

inventory::submit! { Endpoint("report.pdf", pdf) }

inventory::submit! { Endpoint("report.freshness", freshness) }

inventory::submit! { Grant("report.freshness", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    const PAGE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300">
<rect width="400" height="300" fill="white"/>
<text x="20" y="280" font-size="12">Data as of 2025-12-31</text>
</svg>"#;

    #[test]
    fn writes_the_pages_of_a_report_and_dates_its_data() {
        let dir =
            std::env::temp_dir().join(format!("sera-dashboard-report-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let csv = dir.join("sales.csv");
        std::fs::write(&csv, "region,sales\nNorth,3\n").unwrap();

        let studio = Studio::default();
        std::fs::create_dir_all(dir.join("config")).unwrap();
        studio
            .settings
            .attach(&dir.join("config").join("settings.json"));

        let call = |name: &str, args: Value| dispatch(&studio, name, &args).expect(name);

        let opened = call("datasets.open", json!({ "path": csv }));
        let fresh = call("report.freshness", json!({ "ids": [opened["id"]] }));

        assert_eq!(fresh["datasets"][0]["name"], "sales.csv");
        assert!(fresh["datasets"][0]["modified"].as_u64().unwrap() > 0);

        let path = dir.join("report.pdf");
        let written = call("report.pdf", json!({ "pages": [PAGE, PAGE], "path": path }));

        assert_eq!(written["pages"], 2);
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));

        std::fs::remove_dir_all(dir).ok();
    }
}
