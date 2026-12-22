use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use sera_desktop_core::{
    chart::{self, Role},
    process,
    shape::{self, Detail, Request, Series},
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
        "manual": role.manual(),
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

fn reducers(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(shape::reducers()
        .map(|r| json!({ "id": r.id(), "title": r.title() }))
        .collect())
}

fn series(series: &Series) -> Value {
    match series {
        Series::Numbers(numbers) => json!(numbers),
        Series::Labels(labels) => json!(labels),
        Series::Matrix(rows) => json!(rows),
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
    let reduce = arg::<Option<String>>(args, "reduce")?.unwrap_or_default();
    let window = arg::<Option<(f64, f64)>>(args, "window")?.unwrap_or((0.0, 1.0));
    let detail = Detail::new(&reduce, window.0, window.1);
    let key = Fingerprint::of(&(
        (dataset.state.0, &shaper, &bindings, &aggregate, budget),
        (detail.0, detail.1.to_bits(), detail.2.to_bits()),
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
            detail,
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
inventory::submit! { Endpoint("charts.reducers", reducers) }
inventory::submit! { Grant("charts.reducers", live::Role::Viewer) }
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
            json!({ "name": "labels", "kinds": ["categorical", "date"], "required": true, "manual": false })
        );
        assert_eq!(bar["roles"][2]["name"], "group");
        assert_eq!(bar["roles"][2]["manual"], true);
    }

    #[test]
    fn refines_a_zoomed_series_with_the_chosen_reducer() {
        let dir = std::env::temp_dir().join(format!("sera-detail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("wave.csv");
        let rows: String = (0..20_000)
            .map(|i| format!("{i},{}\n", (i * 37) % 101))
            .collect();
        std::fs::write(&path, format!("t,v\n{rows}")).unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let shape = |extra: Value| {
            let mut args = json!({ "id": opened["id"], "shaper": "series", "bindings": { "x": "t", "y": "v" } });
            args.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            dispatch(&studio, "charts.shape", &args).unwrap()
        };
        let labels = |v: &Value| -> Vec<f64> {
            v["labels"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l.as_str().unwrap().parse().unwrap())
                .collect()
        };
        let whole = labels(&shape(json!({})));
        let zoomed = labels(&shape(json!({ "window": [0.2, 0.4] })));
        assert_eq!((whole.len(), zoomed.len()), (1_500, 1_500));
        assert!(zoomed.iter().all(|t| (3_999.0..=8_000.0).contains(t)));
        let buckets = shape(json!({ "reduce": "minmax", "window": [0.2, 0.4] }));
        assert_ne!(labels(&buckets), zoomed);
        let close = labels(&shape(json!({ "window": [0.5, 0.52] })));
        assert_eq!(close.len(), 400);
        assert!(close.windows(2).all(|w| w[1] - w[0] == 1.0));
        let reducers = dispatch(&studio, "charts.reducers", &Value::Null).unwrap();
        assert_eq!(reducers.as_array().map(Vec::len), Some(2));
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
