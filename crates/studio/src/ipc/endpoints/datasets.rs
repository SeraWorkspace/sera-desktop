use std::path::PathBuf;

use serde_json::{json, Value};

use sera_desktop_core::{source, DatasetId, Fingerprint};

use super::{processes::restore, scripts, summary};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

pub fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let section: Option<String> = arg(args, "section").ok().flatten();
    if section.is_none() {
        let kind = source::for_path(&path)?.section();
        let sections = source::sections(&path)?;
        if sections.len() > 1 || kind.queries() {
            return Ok(json!({
                "path": path,
                "sections": sections,
                "noun": kind.noun(),
                "queries": kind.queries(),
            }));
        }
    }
    let rows: usize = arg(args, "rows").ok().flatten().unwrap_or(usize::MAX);
    let ticket: Option<String> = arg(args, "ticket").ok().flatten();
    let lookup = studio.session().lookup(&path, section.as_deref(), rows)?;
    let id = match lookup {
        Ok(id) => id,
        Err(pending) => {
            let table = studio
                .loads
                .run(ticket, pending.watch(), |watch| pending.read(watch))?;
            studio.session().admit(pending, table)
        }
    };
    let mut session = studio.session();
    restore(studio, &mut session, id)?;
    scripts::restore(studio, &mut session, id)?;
    super::formats::restore(studio, &mut session, id)?;
    super::paints::restore(studio, &mut session, id)?;
    Ok(summary(dataset(&session, id.0)?))
}

fn progress(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;
    Ok(studio.loads.get(&ticket).map_or(Value::Null, |watch| {
        let (read, total) = watch.progress();
        json!({ "read": read, "total": total })
    }))
}

fn cancel(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;
    Ok(json!(studio
        .loads
        .get(&ticket)
        .map(|watch| watch.cancel())
        .is_some()))
}

const PASTED: &str = "pasted";

fn paste(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let text: String = arg(args, "text")?;
    let name: Option<String> = arg(args, "name")?;
    let delimiter = source::delimiter(&text);
    let rows = text.lines().filter(|line| !line.trim().is_empty()).take(2);
    if name.is_none() && rows.filter(|line| line.contains(delimiter as char)).count() < 2 {
        return Err(Fault::new("the clipboard does not hold a table"));
    }
    let dir = studio.settings.directory().join(PASTED);
    std::fs::create_dir_all(&dir).map_err(|e| Fault::new(e.to_string()))?;
    let stem: String = name
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    let stem = match stem.trim() {
        "" => "pasted",
        named => named,
    };
    let path = dir.join(format!(
        "{stem}-{}.txt",
        &Fingerprint::bytes(text.as_bytes()).to_string()[..8]
    ));
    std::fs::write(&path, text).map_err(|e| Fault::new(e.to_string()))?;
    open(studio, &json!({ "path": path }))
}

fn close(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    Ok(json!(studio.session().close(DatasetId(id))))
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(studio.session().datasets().iter().map(summary).collect())
}

inventory::submit! { Endpoint("datasets.open", open) }
inventory::submit! { Endpoint("datasets.close", close) }
inventory::submit! { Endpoint("datasets.paste", paste) }
inventory::submit! { Endpoint("datasets.list", list) }
inventory::submit! { Endpoint("datasets.progress", progress) }
inventory::submit! { Endpoint("datasets.cancel", cancel) }
inventory::submit! { Endpoint("datasets.reload", scripts::reload) }
inventory::submit! { Grant("datasets.list", Role::Viewer) }
inventory::submit! { Trace("datasets.open", "dataset.open", Source::Result("/name")) }
inventory::submit! { Trace("datasets.paste", "dataset.open", Source::Result("/name")) }
inventory::submit! { Trace("datasets.close", "dataset.close", Source::Dataset("/id")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn opens_lists_and_closes_a_file() {
        let dir = std::env::temp_dir().join(format!("sera-studio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny.csv");
        std::fs::write(&path, "a,b\n1,x\n2,y\n").unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        assert_eq!(
            (opened["rows"].as_u64(), opened["columns"].as_u64()),
            (Some(2), Some(2))
        );
        let listed = dispatch(&studio, "datasets.list", &Value::Null).unwrap();
        assert_eq!(listed.as_array().map(Vec::len), Some(1));
        let closed = dispatch(&studio, "datasets.close", &json!({ "id": opened["id"] })).unwrap();
        assert_eq!(closed, json!(true));
        let pasted = dispatch(
            &studio,
            "datasets.paste",
            &json!({ "text": "city\tsales\nParis\t3\nLyon\t5\n" }),
        )
        .unwrap();
        assert_eq!(
            (pasted["rows"].as_u64(), pasted["columns"].as_u64()),
            (Some(2), Some(2))
        );
        assert!(dispatch(&studio, "datasets.paste", &json!({ "text": "just words" })).is_err());
        let named = dispatch(
            &studio,
            "datasets.paste",
            &json!({ "text": "values\n4\n7\n9\n", "name": "Ages: 2026/Q3" }),
        )
        .unwrap();
        assert_eq!(named["rows"].as_u64(), Some(3));
        assert!(named["name"].as_str().unwrap().starts_with("Ages 2026Q3-"));
        assert!(dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": dir.join("x.xlsx") })
        )
        .is_err());
    }

    #[test]
    fn opens_a_preview_and_reports_an_unknown_ticket() {
        let dir = std::env::temp_dir().join(format!("sera-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rows.csv");
        std::fs::write(&path, "n\n1\n2\n3\n").unwrap();
        let studio = Studio::default();
        let preview = dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": path, "rows": 2, "ticket": "t1" }),
        )
        .unwrap();
        assert_eq!(preview["rows"].as_u64(), Some(2));
        let full = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        assert_eq!(full["rows"].as_u64(), Some(3));
        assert_eq!(
            dispatch(&studio, "datasets.progress", &json!({ "ticket": "t1" })).unwrap(),
            Value::Null
        );
        assert_eq!(
            dispatch(&studio, "datasets.cancel", &json!({ "ticket": "t1" })).unwrap(),
            json!(false)
        );
    }

    #[test]
    fn asks_for_a_sheet_then_opens_each_one_apart() {
        let dir = std::env::temp_dir().join(format!("sera-sheets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("book.xlsx");
        std::fs::write(&path, include_bytes!("../../../../core/fixtures/book.xlsx")).unwrap();
        let studio = Studio::default();
        let asked = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        assert_eq!(asked["sections"], json!(["Sales", "Grid", "Empty"]));
        assert_eq!(
            (&asked["noun"], &asked["queries"]),
            (&json!("sheet"), &json!(false))
        );
        assert!(studio.journal.entries().is_empty());
        let sales = dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": path, "section": "Sales" }),
        )
        .unwrap();
        let grid = dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": path, "section": "Grid" }),
        )
        .unwrap();
        assert_ne!(sales["id"], grid["id"]);
        assert_eq!(sales["name"], json!("book.xlsx › Sales"));
        assert_eq!(
            (grid["rows"].as_u64(), grid["columns"].as_u64()),
            (Some(2), Some(3))
        );
        let again = dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": path, "section": "Sales" }),
        )
        .unwrap();
        assert_eq!(again["id"], sales["id"]);
        let opened: Vec<_> = studio
            .journal
            .entries()
            .iter()
            .map(|entry| entry["detail"].clone())
            .collect();
        assert_eq!(
            opened,
            [
                json!("book.xlsx › Sales"),
                json!("book.xlsx › Grid"),
                json!("book.xlsx › Sales")
            ]
        );
    }
}
