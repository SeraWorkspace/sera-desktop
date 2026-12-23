use serde_json::{json, Map, Value};

use crate::source::SHAPE;
use crate::store::{Column, Table};

use super::catalog::PLACES;

pub const LAYERS: &str = "geo_layers";
const LAYERED: [&str; 1] = ["choropleth"];
const LABELS: &str = "labels";
const VALUES: &str = "values";
const KEY: &str = "key";

pub struct Sources<'a> {
    pub table: &'a Table,
    pub labels: Option<&'a Column>,
    pub values: Option<&'a Column>,
    pub kwargs: &'a Map<String, Value>,
}

pub struct Layer(
    pub &'static str,
    pub u8,
    pub fn(&Sources<'_>) -> Option<Value>,
);

inventory::collect!(Layer);

impl Sources<'_> {
    fn text(column: Option<&Column>, row: usize) -> String {
        column.map(|c| c.cell(row).to_string()).unwrap_or_default()
    }

    fn rows(&self) -> usize {
        self.table.shape().0
    }

    fn place(&self, at: usize) -> Option<&Column> {
        let (_, names) = PLACES[at];
        self.table
            .names()
            .iter()
            .find(|name| names.contains(&name.to_lowercase().as_str()))
            .and_then(|name| self.table.column(name))
            .filter(|column| column.numbers().is_some())
    }
}

fn shapes(sources: &Sources<'_>) -> Option<Value> {
    let shape = sources.table.column(SHAPE)?;
    let features: Vec<Value> = (0..sources.rows())
        .filter_map(|row| {
            let geometry: Value = serde_json::from_str(&shape.cell(row).to_string()).ok()?;
            let key = match sources.labels {
                Some(_) => Sources::text(sources.labels, row),
                None => row.to_string(),
            };
            geometry.get("type").map(
                |_| json!({ "type": "Feature", "properties": { KEY: key }, "geometry": geometry }),
            )
        })
        .collect();
    (!features.is_empty()).then(|| {
        json!({
            "kind": "geojson",
            "geojson": { "type": "FeatureCollection", "features": features },
            "key": format!("properties.{KEY}"),
            "labels": sources.kwargs.get(LABELS).cloned().unwrap_or_else(|| json!([])),
            "values": sources.kwargs.get(VALUES).cloned().unwrap_or_else(|| json!([])),
        })
    })
}

fn points(sources: &Sources<'_>) -> Option<Value> {
    let (lat, lon) = (sources.place(0)?, sources.place(1)?);
    let known = |column: &Column, row: usize| column.validity().get(row);
    let placed: Vec<usize> = (0..sources.rows())
        .filter(|row| known(lat, *row) && known(lon, *row))
        .collect();
    let pick = |column: &Column| -> Vec<f64> {
        let numbers = column.numbers().unwrap_or_default();
        placed
            .iter()
            .map(|row| match known(column, *row) {
                true => numbers[*row],
                false => 0.0,
            })
            .collect()
    };
    let sizes = sources
        .values
        .filter(|column| column.numbers().is_some())
        .map(pick)
        .unwrap_or_default();
    let labels: Vec<String> = placed
        .iter()
        .map(|row| Sources::text(sources.labels, *row))
        .collect();
    (!placed.is_empty()).then(|| {
        json!({ "kind": "points", "lat": pick(lat), "lon": pick(lon), "size": sizes, "labels": labels })
    })
}

inventory::submit! { Layer("shapes", 2, shapes) }
inventory::submit! { Layer("points", 1, points) }

pub fn layers(family: &str, sources: &Sources<'_>) -> Option<Value> {
    if !LAYERED.contains(&family) {
        return None;
    }
    let mut ranked: Vec<&Layer> = inventory::iter::<Layer>.into_iter().collect();
    ranked.sort_by_key(|layer| std::cmp::Reverse(layer.1));
    ranked
        .into_iter()
        .find_map(|layer| (layer.2)(sources))
        .map(|layer| Value::Array(vec![layer]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(columns: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(columns.iter().copied());
        rows.iter()
            .for_each(|r| builder.push_row(r.iter().copied()));
        builder.finish()
    }

    fn sources<'a>(table: &'a Table, kwargs: &'a Map<String, Value>) -> Sources<'a> {
        Sources {
            table,
            labels: table.column("name"),
            values: table.column("score"),
            kwargs,
        }
    }

    #[test]
    fn polygons_draw_their_own_shapes_keyed_by_the_label_column() {
        let square = r#"{"type":"Polygon","coordinates":[[[0,40],[10,40],[10,50],[0,40]]]}"#;
        let zones = table(
            &["name", "score", SHAPE],
            &[&["Zone A", "3", square], &["Zone B", "5", square]],
        );
        let kwargs: Map<String, Value> =
            serde_json::from_value(json!({ "labels": ["Zone A", "Zone B"], "values": [3.0, 5.0] }))
                .unwrap();
        let drawn = layers("choropleth", &sources(&zones, &kwargs)).unwrap();
        let layer = &drawn[0];
        assert_eq!(layer["kind"], "geojson");
        assert_eq!(layer["key"], "properties.key");
        assert_eq!(
            layer["geojson"]["features"][1]["properties"]["key"],
            "Zone B"
        );
        assert_eq!(
            layer["geojson"]["features"][0]["geometry"]["type"],
            "Polygon"
        );
        assert_eq!(layer["values"], json!([3.0, 5.0]));
        assert!(layers("bubble_map", &sources(&zones, &kwargs)).is_none());
    }

    #[test]
    fn points_with_coordinates_are_placed_and_sized_by_the_value() {
        let cities = table(
            &["name", "score", "Latitude", "lon"],
            &[
                &["Paris", "2", "48.86", "2.35"],
                &["Nowhere", "1", "", ""],
                &["Tokyo", "14", "35.69", "139.69"],
            ],
        );
        let kwargs = Map::new();
        let drawn = layers("choropleth", &sources(&cities, &kwargs)).unwrap();
        let layer = &drawn[0];
        assert_eq!(layer["kind"], "points");
        assert_eq!(layer["lat"], json!([48.86, 35.69]));
        assert_eq!(layer["lon"], json!([2.35, 139.69]));
        assert_eq!(layer["size"], json!([2.0, 14.0]));
        assert_eq!(layer["labels"], json!(["Paris", "Tokyo"]));
        let plain = table(&["name", "score"], &[&["a", "1"]]);
        assert!(layers("choropleth", &sources(&plain, &kwargs)).is_none());
    }
}
