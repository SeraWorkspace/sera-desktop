use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use sera_desktop_core::{
    paint::{Painter, Prepared, Rule, TONES},
    Dataset, DatasetId, Session,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    Studio,
};

const KEY: &str = "paints";

pub fn rules(dataset: &Dataset) -> Value {
    json!(dataset.paints)
}

fn opened(session: &mut Session, id: usize) -> Result<&mut Dataset, Fault> {
    session
        .dataset_mut(DatasetId(id))
        .ok_or_else(|| Fault::new(format!("dataset {id} is not open")))
}

fn remember(studio: &Studio, dataset: &Dataset) -> Result<(), Fault> {
    let mut all = studio.settings.get(KEY).unwrap_or_else(|| json!({}));
    let path = dataset.key();
    match dataset.paints.is_empty() {
        true => all.as_object_mut().map(|map| map.remove(&path)),
        false => all
            .as_object_mut()
            .map(|map| map.insert(path, rules(dataset))),
    };
    studio.settings.set(KEY, all)?;
    Ok(())
}

pub fn adopt(dataset: &mut Dataset, paints: BTreeMap<String, Vec<Rule>>) {
    dataset.paints = paints
        .into_iter()
        .map(|(column, rules)| {
            let kept: Vec<Rule> = rules.into_iter().filter(|r| r.valid().is_ok()).collect();
            (column, kept)
        })
        .filter(|(_, rules)| !rules.is_empty())
        .collect();
}

pub fn restore(studio: &Studio, session: &mut Session, id: DatasetId) -> Result<(), Fault> {
    let dataset = opened(session, id.0)?;
    let saved = studio
        .settings
        .get(KEY)
        .and_then(|all| all.get(dataset.key().as_str()).cloned())
        .and_then(|saved| serde_json::from_value(saved).ok());
    if let (true, Some(saved)) = (dataset.paints.is_empty(), saved) {
        adopt(dataset, saved);
    }
    Ok(())
}

pub fn cells(dataset: &Dataset, rows: std::ops::Range<usize>) -> Value {
    let table = &dataset.table;
    let painted: Map<String, Value> = table
        .columns()
        .enumerate()
        .filter_map(|(at, (name, column))| {
            let rules = dataset.paints.get(name)?;
            let prepared = Prepared::of(rules, column);
            let cells: Vec<Value> = rows
                .clone()
                .map(|row| json!(prepared.paint(&column.cell(row))))
                .collect();
            Some((at.to_string(), json!(cells)))
        })
        .collect();
    Value::Object(painted)
}

fn kinds(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!({
        "kinds": Painter::all()
            .into_iter()
            .map(|p| json!({ "id": p.id(), "title": p.title(), "numeric": p.numeric() }))
            .collect::<Vec<_>>(),
        "tones": TONES,
    }))
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let mut session = studio.session();
    Ok(rules(opened(&mut session, arg(args, "id")?)?))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let column: String = arg(args, "column")?;
    let given: Vec<Rule> = arg::<Option<Vec<Rule>>>(args, "rules")?.unwrap_or_default();
    given.iter().try_for_each(Rule::valid).map_err(Fault::new)?;
    let mut session = studio.session();
    let dataset = opened(&mut session, arg(args, "id")?)?;
    match given.is_empty() {
        true => dataset.paints.remove(&column),
        false => dataset.paints.insert(column, given),
    };
    remember(studio, dataset)?;
    Ok(rules(dataset))
}

inventory::submit! { Endpoint("paints.kinds", kinds) }
inventory::submit! { Endpoint("paints.get", get) }
inventory::submit! { Endpoint("paints.set", set) }
inventory::submit! { Grant("paints.kinds", Role::Viewer) }
inventory::submit! { Grant("paints.get", Role::Viewer) }
inventory::submit! { Grant("paints.set", Role::Editor) }
inventory::submit! { Kind("paints.change", "Changed conditional formats") }
inventory::submit! { Trace("paints.set", "paints.change", Source::Dataset("/id")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn rules_paint_the_rows_and_stay_with_the_file() {
        let dir = std::env::temp_dir().join(format!("sera-paints-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        std::fs::write(
            &path,
            "region,sales\nNorth,-20\nSouth,0\nEast,40\nWest,\nCentral,80\n",
        )
        .unwrap();
        let studio = Studio::default();
        std::fs::create_dir_all(dir.join("config")).unwrap();
        studio
            .settings
            .attach(&dir.join("config").join("settings.json"));
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let rules = json!([{ "kind": "bar" }, { "kind": "above", "value": 10.0, "tone": "ok" }]);
        assert!(dispatch(
            &studio,
            "paints.set",
            &json!({ "id": opened["id"], "column": "sales", "rules": [{ "kind": "above" }] }),
        )
        .is_err());
        let set = dispatch(
            &studio,
            "paints.set",
            &json!({ "id": opened["id"], "column": "sales", "rules": rules }),
        )
        .unwrap();
        assert_eq!(set["sales"].as_array().map(Vec::len), Some(2));
        let page = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": opened["id"], "start": 0, "count": 5 }),
        )
        .unwrap();
        let sales = &page["paints"]["1"];
        assert_eq!(sales[4], json!([{ "bar": [0.2, 0.8] }, { "tone": "ok" }]));
        assert_eq!(sales[3], json!([]));
        assert!(page["paints"].get("0").is_none());
        dispatch(&studio, "datasets.close", &json!({ "id": opened["id"] })).unwrap();
        let again = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let kept = dispatch(&studio, "paints.get", &json!({ "id": again["id"] })).unwrap();
        assert_eq!(kept["sales"], rules);
        let kinds = dispatch(&studio, "paints.kinds", &Value::Null).unwrap();
        assert_eq!(kinds["kinds"].as_array().map(Vec::len), Some(10));
        std::fs::remove_dir_all(dir).ok();
    }
}
