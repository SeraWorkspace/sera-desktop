use std::collections::BTreeMap;

use serde_json::{json, Value};

use sera_desktop_core::{
    look::{Look, Style},
    Dataset, DatasetId, Session,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    Studio,
};

const KEY: &str = "formats";

pub fn looks(dataset: &Dataset) -> Value {
    json!(dataset.looks)
}

fn opened(session: &mut Session, id: usize) -> Result<&mut Dataset, Fault> {
    session
        .dataset_mut(DatasetId(id))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))
}

fn remember(studio: &Studio, dataset: &Dataset) -> Result<(), Fault> {
    let mut all = studio.settings.get(KEY).unwrap_or_else(|| json!({}));
    let path = dataset.key();
    match dataset.looks.is_empty() {
        true => all.as_object_mut().map(|map| map.remove(&path)),
        false => all
            .as_object_mut()
            .map(|map| map.insert(path, looks(dataset))),
    };
    studio.settings.set(KEY, all)?;
    Ok(())
}

pub fn decode(value: Value) -> Result<BTreeMap<String, Look>, Fault> {
    serde_json::from_value(value).map_err(|e| Fault::new(format!("formats: {e}")))
}

pub fn adopt(dataset: &mut Dataset, looks: BTreeMap<String, Look>) {
    dataset.looks = looks
        .into_iter()
        .filter(|(_, l)| l.valid().is_ok())
        .collect();
}

pub fn restore(studio: &Studio, session: &mut Session, id: DatasetId) -> Result<(), Fault> {
    let dataset = opened(session, id.0)?;
    let saved = studio
        .settings
        .get(KEY)
        .and_then(|all| all.get(dataset.key().as_str()).cloned());
    if let (true, Some(saved)) = (dataset.looks.is_empty(), saved) {
        adopt(dataset, decode(saved)?);
    }
    Ok(())
}

fn styles(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(Style::all()
        .into_iter()
        .map(|s| json!({ "id": s.id(), "title": s.title(), "dated": s.dated() }))
        .collect())
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut session = studio.session();
    Ok(looks(opened(&mut session, arg(args, "id")?)?))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let column: String = arg(args, "column")?;
    let look: Option<Look> = arg(args, "format")?;
    let mut session = studio.session();
    let dataset = opened(&mut session, arg(args, "id")?)?;
    match look {
        Some(look) => {
            look.valid().map_err(Fault::new)?;
            dataset.looks.insert(column, look);
        }
        None => {
            dataset.looks.remove(&column);
        }
    }
    remember(studio, dataset)?;
    Ok(looks(dataset))
}

inventory::submit! { Endpoint("formats.styles", styles) }
inventory::submit! { Endpoint("formats.get", get) }
inventory::submit! { Endpoint("formats.set", set) }
inventory::submit! { Grant("formats.styles", Role::Viewer) }
inventory::submit! { Grant("formats.get", Role::Viewer) }
inventory::submit! { Grant("formats.set", Role::Editor) }
inventory::submit! { Kind("formats.change", "Changed column formats") }
inventory::submit! { Trace("formats.set", "formats.change", Source::Dataset("/id")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn sets_checks_and_clears_a_column_format() {
        let studio = Studio::default();
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let euros =
            json!({ "style": "currency", "currency": "EUR", "decimals": 0, "grouping": true });
        let set = dispatch(
            &studio,
            "formats.set",
            &json!({ "id": opened["id"], "column": "revenue", "format": euros }),
        )
        .unwrap();
        assert_eq!(set["revenue"]["currency"], "EUR");
        assert!(dispatch(
            &studio,
            "formats.set",
            &json!({ "id": opened["id"], "column": "revenue", "format": { "style": "currency", "currency": "euro" } }),
        )
        .is_err());
        let cleared = dispatch(
            &studio,
            "formats.set",
            &json!({ "id": opened["id"], "column": "revenue", "format": null }),
        )
        .unwrap();
        assert_eq!(cleared, json!({}));
        let styles = dispatch(&studio, "formats.styles", &Value::Null).unwrap();
        assert_eq!(styles.as_array().map(Vec::len), Some(7));
    }
}
