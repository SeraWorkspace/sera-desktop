use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use sera_desktop_core::{
    chart::{self, Role},
    process,
    shape::{self, Request, Series},
    ChartSpec, Family, Fingerprint,
};

use super::processes;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{self, Grant},
    studio::dataset,
    Studio,
};

fn role(role: &Role) -> Value {
    json!({
        "name": role.name(),
        "kinds": role.kinds().iter().map(|k| k.label()).collect::<Vec<_>>(),
        "required": role.required(),
    })
}

fn family(family: &Family) -> Value {
    json!({
        "id": family.id(),
        "title": family.title(),
        "shaper": family.shaper(),
        "roles": family.roles().iter().map(role).collect::<Vec<_>>(),
    })
}

fn spec(spec: &ChartSpec) -> Value {
    let bindings: Map<String, Value> = spec
        .bindings
        .iter()
        .map(|(role, column)| ((*role).to_owned(), json!(column)))
        .collect();
    json!({ "family": spec.family.id(), "bindings": bindings })
}

fn families(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut families: Vec<_> = chart::all().collect();
    families.sort_by_key(|f| f.id());
    Ok(families.into_iter().map(family).collect())
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(chart::suggest(&dataset.table).iter().map(spec).collect())
}

fn series(series: &Series) -> Value {
    match series {
        Series::Numbers(numbers) => json!(numbers),
        Series::Labels(labels) => json!(labels),
    }
}

fn shaped(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let shaper: String = arg(args, "shaper")?;
    let bindings: BTreeMap<String, String> = arg(args, "bindings")?;
    let aggregate = arg::<Option<String>>(args, "aggregate")?.unwrap_or_else(|| "sum".into());
    let budget = arg::<Option<usize>>(args, "budget")?.unwrap_or_default();
    let narrowed = match args.get("where") {
        Some(steps) if !steps.is_null() => processes::decode(steps.clone())?,
        _ => Vec::new(),
    };
    let key = Fingerprint::of(&(
        dataset.state.0,
        &shaper,
        &bindings,
        &aggregate,
        budget,
        &narrowed,
    ));
    let shape = studio.shapes.get_or_insert_with(key, || {
        let filtered = match narrowed.is_empty() {
            true => None,
            false => process::apply(&dataset.table, &narrowed).table,
        };
        let request = Request {
            table: filtered.as_ref().unwrap_or(&dataset.table),
            bindings: bindings
                .iter()
                .map(|(r, c)| (r.as_str(), c.as_str()))
                .collect(),
            aggregate: &aggregate,
            budget,
        };
        shape::shape(&shaper, &request).map(|out| {
            out.iter()
                .map(|(role, data)| (role.clone(), series(data)))
                .collect::<Map<_, _>>()
                .into()
        })
    })?;
    Ok(shape.0.clone())
}

inventory::submit! { Endpoint("charts.families", families) }
inventory::submit! { Endpoint("charts.shape", shaped) }
inventory::submit! { Endpoint("charts.suggest", suggest) }
inventory::submit! { Grant("charts.shape", live::Role::Viewer) }
inventory::submit! { Grant("charts.suggest", live::Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn lists_families_with_their_roles() {
        let families = dispatch(&Studio::default(), "charts.families", &Value::Null).unwrap();
        let bar = families
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == "bar")
            .unwrap();
        assert_eq!(
            bar["roles"][0],
            json!({ "name": "labels", "kinds": ["categorical", "date"], "required": true })
        );
    }

    #[test]
    fn shapes_a_sample_and_serves_the_repeat_from_the_cache() {
        let studio = Studio::default();
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let args = json!({
            "id": opened["id"],
            "shaper": "category",
            "bindings": { "labels": "region", "values": "revenue" },
            "aggregate": "mean",
        });
        let first = dispatch(&studio, "charts.shape", &args).unwrap();
        assert_eq!(first["labels"].as_array().map(Vec::len), Some(5));
        assert_eq!(first["values"].as_array().map(Vec::len), Some(5));
        assert_eq!(dispatch(&studio, "charts.shape", &args).unwrap(), first);
        let missing =
            json!({ "id": opened["id"], "shaper": "series", "bindings": { "x": "month" } });
        assert!(dispatch(&studio, "charts.shape", &missing).is_err());
        let south = json!({ "action": "keep_where", "enabled": true, "column": "region", "operator": "eq", "value": "South", "targets": [], "rows": [] });
        let narrowed = dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "shaper": "category", "bindings": { "labels": "region", "values": "revenue" }, "where": [south] }),
        )
        .unwrap();
        assert_eq!(narrowed["labels"], json!(["South"]));
    }
}
