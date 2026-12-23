use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use sera_desktop_core::{
    chart::{self, Catalog, ChartSpec, Family, Sources, Variant},
    process,
    shape::{self, Calculation, Calendar, Detail, Grain, Quick, Request, Series},
    store::Table,
    Dataset, Fingerprint,
};

use super::processes;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{self, Grant},
    studio::dataset,
    Studio,
};

fn spec(spec: &ChartSpec) -> Value {
    let bindings: Map<String, Value> = spec
        .bindings
        .iter()
        .map(|(param, column)| (param.clone(), json!(column)))
        .collect();
    json!({
        "family": spec.family.id(),
        "variant": spec.variant.key,
        "bindings": bindings,
        "score": spec.score,
    })
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let active = studio.library.current();
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(active
        .catalog
        .suggest(&dataset.table)
        .iter()
        .map(spec)
        .collect())
}

fn chosen<'a>(catalog: &'a Catalog, args: &Value) -> Result<(&'a Family, &'a Variant), Fault> {
    let id: String = arg(args, "family")?;
    let family = catalog.find(&id).ok_or_else(|| {
        Fault::new(format!(
            "SeraPlot {} has no chart named {id}",
            catalog.version
        ))
    })?;
    let key = arg::<Option<String>>(args, "variant")?.unwrap_or_default();
    let variant = family
        .variant(&key)
        .ok_or_else(|| Fault::new(format!("{} has no variants", family.title)))?;
    Ok((family, variant))
}

fn bind(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let active = studio.library.current();
    let (family, variant) = chosen(&active.catalog, args)?;
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(active
        .catalog
        .bind(family, variant, &dataset.table, true)
        .map_or_else(
            || json!({ "family": family.id(), "variant": variant.key, "bindings": {} }),
            |s| spec(&s),
        ))
}

fn reducers(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(shape::reducers()
        .map(|r| json!({ "id": r.id(), "title": r.title() }))
        .collect())
}

fn aggregates(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(shape::Aggregate::all()
        .into_iter()
        .map(|a| {
            json!({
                "id": a.id(),
                "title": a.title(),
                "weighted": a.need().has(shape::Need::WEIGHT),
                "quantile": a.id() == "percentile",
            })
        })
        .collect())
}

fn grains(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(Grain::all()
        .into_iter()
        .map(|g| json!({ "id": g.id(), "title": g.title() }))
        .collect())
}

fn calculations(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(Calculation::all()
        .into_iter()
        .map(|c| json!({ "id": c.id(), "title": c.title(), "reach": c.reach().label() }))
        .collect())
}

fn series(series: &Series) -> Value {
    match series {
        Series::Numbers(numbers) => json!(numbers),
        Series::Labels(labels) => json!(labels),
        Series::Matrix(rows) => json!(rows),
    }
}

struct Window {
    narrowed: Vec<process::Process>,
    aggregate: String,
    weight: String,
    budget: usize,
    detail: Detail,
    calendar: (String, u32, bool),
    quick: (String, usize),
}

impl Window {
    fn read(args: &Value) -> Result<Self, Fault> {
        let narrowed = match args.get("where") {
            Some(steps) if !steps.is_null() => processes::decode(steps.clone())?,
            _ => Vec::new(),
        };
        let reduce = arg::<Option<String>>(args, "reduce")?.unwrap_or_default();
        let window = arg::<Option<(f64, f64)>>(args, "window")?.unwrap_or((0.0, 1.0));
        Ok(Self {
            narrowed,
            aggregate: arg::<Option<String>>(args, "aggregate")?.unwrap_or_else(|| "sum".into()),
            weight: arg::<Option<String>>(args, "weight")?.unwrap_or_default(),
            budget: arg::<Option<usize>>(args, "budget")?.unwrap_or_default(),
            detail: Detail::new(&reduce, window.0, window.1),
            calendar: (
                arg::<Option<String>>(args, "grain")?.unwrap_or_default(),
                arg::<Option<u32>>(args, "fiscal")?.unwrap_or(1),
                arg::<Option<String>>(args, "empty")?.as_deref() == Some("zero"),
            ),
            quick: (
                arg::<Option<String>>(args, "calculation")?.unwrap_or_default(),
                arg::<Option<usize>>(args, "span")?.unwrap_or(1),
            ),
        })
    }

    fn key(&self, dataset: &Dataset, extra: impl std::hash::Hash) -> Fingerprint {
        Fingerprint::of(&(
            (dataset.state.0, &self.aggregate, &self.weight, self.budget),
            (
                self.detail.0,
                self.detail.1.to_bits(),
                self.detail.2.to_bits(),
            ),
            &self.narrowed,
            &self.calendar,
            &self.quick,
            extra,
        ))
    }

    fn narrow(&self, dataset: &Dataset) -> Option<Table> {
        match self.narrowed.is_empty() {
            true => None,
            false => process::apply(&dataset.table, &self.narrowed).table,
        }
    }

    fn layers(
        &self,
        dataset: &Dataset,
        family: &str,
        plan: &chart::Plan,
        kwargs: &mut Map<String, Value>,
    ) {
        let filtered = self.narrow(dataset);
        let table = filtered.as_ref().unwrap_or(&dataset.table);
        let column = |role: &str| {
            plan.bindings
                .iter()
                .find(|(r, _)| r == role)
                .and_then(|(_, name)| table.column(name))
        };
        let found = chart::layers(
            family,
            &Sources {
                table,
                labels: column("labels"),
                values: column("values"),
                kwargs,
            },
        );
        if let Some(layers) = found {
            kwargs.insert(chart::LAYERS.into(), layers);
        }
    }

    fn shape<'a>(
        &'a self,
        dataset: &Dataset,
        shaper: &str,
        mut bindings: Vec<(&'a str, &'a str)>,
    ) -> Result<Vec<(String, Series)>, Fault> {
        if !self.weight.is_empty() {
            bindings.push(("weight", &self.weight));
        }
        let filtered = self.narrow(dataset);
        let request = Request {
            table: filtered.as_ref().unwrap_or(&dataset.table),
            bindings,
            aggregate: &self.aggregate,
            budget: self.budget,
            detail: self.detail,
            calendar: Calendar {
                grain: &self.calendar.0,
                fiscal: self.calendar.1,
                zero: self.calendar.2,
            },
            quick: Quick {
                id: &self.quick.0,
                span: self.quick.1,
            },
        };
        shape::shape(shaper, &request).map_err(|error| Fault::new(error.to_string()))
    }
}

fn planned(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let active = studio.library.current();
    let (family, variant) = chosen(&active.catalog, args)?;
    let bindings: Vec<(String, String)> =
        arg::<Option<BTreeMap<String, String>>>(args, "bindings")?
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, column)| !column.is_empty())
            .collect();
    let (variant, bindings) = active.catalog.regroup(family, variant, bindings);
    let window = Window::read(args)?;
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let plan = active.catalog.plan(variant, &bindings, &dataset.table);
    let key = window.key(
        dataset,
        (
            &active.catalog.version,
            family.id(),
            &variant.key,
            &plan.bindings,
            plan.shaper,
        ),
    );
    let shape = studio.shapes.get_or_insert_with(key, || {
        let kwargs = match plan.bindings.is_empty() {
            true => Map::new(),
            false => {
                let bound = plan
                    .bindings
                    .iter()
                    .map(|(r, c)| (r.as_str(), c.as_str()))
                    .collect();
                let mut kwargs = plan.assemble(
                    window.shape(dataset, plan.shaper, bound)?,
                    active.catalog.params(variant),
                );
                window.layers(dataset, family.id(), &plan, &mut kwargs);
                kwargs
            }
        };
        Ok::<_, Fault>(json!({
            "variant": variant.key,
            "shaper": plan.shaper,
            "aggregated": plan.aggregated(),
            "zoomable": plan.zoomable(),
            "kwargs": kwargs,
        }))
    })?;
    Ok(shape.0.clone())
}

fn shaped(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    if args.get("family").is_some_and(|f| !f.is_null()) {
        return planned(studio, args);
    }
    let shaper: String = arg(args, "shaper")?;
    let bindings: BTreeMap<String, String> = arg(args, "bindings")?;
    let window = Window::read(args)?;
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let key = window.key(dataset, (&shaper, &bindings));
    let shape = studio.shapes.get_or_insert_with(key, || {
        let bound = bindings
            .iter()
            .map(|(r, c)| (r.as_str(), c.as_str()))
            .collect();
        window.shape(dataset, &shaper, bound).map(|out| {
            out.iter()
                .map(|(role, data)| (role.clone(), series(data)))
                .collect::<Map<_, _>>()
                .into()
        })
    })?;
    Ok(shape.0.clone())
}

inventory::submit! { Endpoint("charts.bind", bind) }
inventory::submit! { Endpoint("charts.shape", shaped) }
inventory::submit! { Endpoint("charts.suggest", suggest) }
inventory::submit! { Endpoint("charts.reducers", reducers) }
inventory::submit! { Endpoint("charts.aggregates", aggregates) }
inventory::submit! { Grant("charts.bind", live::Role::Viewer) }
inventory::submit! { Grant("charts.reducers", live::Role::Viewer) }
inventory::submit! { Grant("charts.aggregates", live::Role::Viewer) }
inventory::submit! { Endpoint("charts.grains", grains) }
inventory::submit! { Endpoint("charts.calculations", calculations) }
inventory::submit! { Grant("charts.calculations", live::Role::Viewer) }
inventory::submit! { Grant("charts.grains", live::Role::Viewer) }
inventory::submit! { Grant("charts.shape", live::Role::Viewer) }
inventory::submit! { Grant("charts.suggest", live::Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn suggests_binds_and_shapes_through_the_catalog() {
        let studio = Studio::default();
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let suggestions =
            dispatch(&studio, "charts.suggest", &json!({ "id": opened["id"] })).unwrap();
        let first = &suggestions[0];
        assert!(first["family"].is_string() && first["bindings"].is_object());
        let bar = dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "family": "bar", "variant": "basic", "bindings": { "labels": "region", "values": "revenue" }, "aggregate": "mean" }),
        )
        .unwrap();
        assert_eq!(bar["shaper"], "category");
        assert_eq!(bar["kwargs"]["labels"].as_array().map(Vec::len), Some(5));
        let grouped = dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "family": "bar", "variant": "basic", "bindings": { "labels": "region", "values": "revenue", "group": "channel" } }),
        )
        .unwrap();
        assert_eq!(grouped["variant"], "grouped");
        assert_eq!(
            grouped["kwargs"]["series"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(
            grouped["kwargs"]["series_names"],
            json!(["Online", "Store"])
        );
        let bound = dispatch(
            &studio,
            "charts.bind",
            &json!({ "id": opened["id"], "family": "sankey" }),
        )
        .unwrap();
        assert_eq!(bound["family"], "sankey");
        assert!(dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "family": "nope" })
        )
        .is_err());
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
    fn a_geojson_choropleth_carries_its_own_shapes() {
        let dir = std::env::temp_dir().join(format!("sera-geo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zones.geojson");
        let square = |x: u32| json!([[[x, 35], [x + 10, 35], [x + 10, 45], [x, 45], [x, 35]]]);
        let features: Vec<Value> = (1..=3)
            .map(|i| json!({ "type": "Feature", "properties": { "zone": format!("Zone {i}"), "score": i * 10 }, "geometry": { "type": "Polygon", "coordinates": square(i * 12) } }))
            .collect();
        std::fs::write(
            &path,
            json!({ "type": "FeatureCollection", "features": features }).to_string(),
        )
        .unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        let shaped = dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "family": "choropleth", "bindings": { "labels": "zone", "values": "score" } }),
        )
        .unwrap();
        let layer = &shaped["kwargs"]["geo_layers"][0];
        assert_eq!(layer["kind"], "geojson");
        assert_eq!(
            layer["geojson"]["features"].as_array().map(Vec::len),
            Some(3)
        );
        assert_eq!(layer["labels"], json!(["Zone 1", "Zone 2", "Zone 3"]));
        std::fs::remove_dir_all(&dir).ok();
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

    #[test]
    fn a_figure_totals_the_filtered_rows_and_compares_periods() {
        let studio = Studio::default();
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let bars = dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "shaper": "category", "bindings": { "labels": "region", "values": "revenue" } }),
        )
        .unwrap();
        let labels = bars["labels"].as_array().unwrap();
        let picked: Vec<&str> = labels.iter().take(2).filter_map(Value::as_str).collect();
        let expected: f64 = (0..2).map(|i| bars["values"][i].as_f64().unwrap()).sum();
        let keep = json!({ "action": "keep_where", "enabled": true, "column": "region", "operator": "in", "value": picked.join(","), "targets": [], "rows": [] });
        let figure = dispatch(
            &studio,
            "charts.shape",
            &json!({ "id": opened["id"], "shaper": "figure", "bindings": { "values": "revenue", "x": "month" }, "grain": "month", "where": [keep] }),
        )
        .unwrap();
        assert!(
            (figure["value"][0].as_f64().unwrap() - expected).abs()
                < 1e-6 * expected.abs().max(1.0)
        );
        let months = figure["values"].as_array().unwrap();
        let last = months.len() - 1;
        assert_eq!(figure["current"][0], months[last]);
        assert_eq!(figure["current"][1], months[last - 1]);
        assert_eq!(figure["periods"][0], figure["labels"][last]);
    }

    #[test]
    fn lists_the_aggregates_and_weights_a_mean() {
        let studio = Studio::default();
        let listed = dispatch(&studio, "charts.aggregates", &Value::Null).unwrap();
        let ids: Vec<&str> = listed
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["id"].as_str())
            .collect();
        assert_eq!(ids[..5], ["sum", "mean", "median", "min", "max"]);
        assert!(listed
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "wmean" && a["weighted"] == true));
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let shaped = |aggregate: &str, weight: &str| {
            dispatch(
                &studio,
                "charts.shape",
                &json!({ "id": opened["id"], "shaper": "category", "bindings": { "labels": "region", "values": "revenue" }, "aggregate": aggregate, "weight": weight }),
            )
            .unwrap()["values"]
                .clone()
        };
        assert_eq!(shaped("wmean", ""), shaped("mean", ""));
        assert_ne!(shaped("wmean", "revenue"), shaped("mean", ""));
        assert_ne!(shaped("median", ""), shaped("p90", ""));
    }

    #[test]
    fn lists_the_calculations_and_ranks_bars() {
        let studio = Studio::default();
        let listed = dispatch(&studio, "charts.calculations", &Value::Null).unwrap();
        assert!(listed
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "rolling_mean" && c["reach"] == "window"));
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let shaped = |calculation: &str| {
            dispatch(
                &studio,
                "charts.shape",
                &json!({ "id": opened["id"], "shaper": "category", "bindings": { "labels": "region", "values": "revenue" }, "calculation": calculation }),
            )
        };
        let ranks = shaped("rank").unwrap()["values"].clone();
        let mut sorted: Vec<f64> = ranks
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        sorted.sort_by(f64::total_cmp);
        assert_eq!(sorted[0], 1.0);
        let shares: f64 = shaped("share").unwrap()["values"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_f64)
            .sum();
        assert!((shares - 1.0).abs() < 1e-9);
        assert!(shaped("yoy").is_err());
    }
}
