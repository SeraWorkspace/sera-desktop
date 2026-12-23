use serde_json::{json, Map, Value};

use crate::store::Table;

use super::{encoding, json::document, Source, SourceEntry, SourceError};

pub const SHAPE: &str = "shape";
const SPOTS: [&str; 2] = ["Point", "MultiPoint"];

fn features(value: &Value) -> Vec<&Value> {
    match value["type"].as_str() {
        Some("FeatureCollection") => value["features"]
            .as_array()
            .map(|all| all.iter().collect())
            .unwrap_or_default(),
        Some(_) => vec![value],
        None => Vec::new(),
    }
}

fn geometry(feature: &Value) -> &Value {
    match feature["type"].as_str() {
        Some("Feature") => &feature["geometry"],
        _ => feature,
    }
}

fn positions(coordinates: &Value, found: &mut Vec<(f64, f64)>) {
    match coordinates.as_array() {
        Some(pair) if pair.first().is_some_and(Value::is_number) => {
            if let (Some(lon), Some(lat)) = (pair[0].as_f64(), pair.get(1).and_then(Value::as_f64))
            {
                found.push((lon, lat));
            }
        }
        Some(nested) => nested.iter().for_each(|inner| positions(inner, found)),
        None => {}
    }
}

fn points(shape: &Value) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    match shape["type"].as_str() {
        Some("GeometryCollection") => shape["geometries"]
            .as_array()
            .into_iter()
            .flatten()
            .for_each(|part| found.extend(points(part))),
        _ => positions(&shape["coordinates"], &mut found),
    }
    found
}

fn centre(found: &[(f64, f64)]) -> (Value, Value) {
    match found.len() {
        0 => (Value::Null, Value::Null),
        count => {
            let (lon, lat) = found
                .iter()
                .fold((0.0, 0.0), |(x, y), (lon, lat)| (x + lon, y + lat));
            (json!(lon / count as f64), json!(lat / count as f64))
        }
    }
}

fn row(feature: &Value) -> Value {
    let shape = geometry(feature);
    let mut fields = Map::new();
    if let Some(id) = feature.get("id").filter(|id| !id.is_null()) {
        fields.insert("id".into(), id.clone());
    }
    if let Some(properties) = feature["properties"].as_object() {
        fields.extend(properties.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    let (longitude, latitude) = centre(&points(shape));
    fields.insert("geometry".into(), shape["type"].clone());
    fields.insert("longitude".into(), longitude);
    fields.insert("latitude".into(), latitude);
    if shape["type"]
        .as_str()
        .is_some_and(|kind| !SPOTS.contains(&kind))
    {
        fields.insert(SHAPE.into(), Value::String(shape.to_string()));
    }
    Value::Object(fields)
}

pub fn parse(text: &str) -> Result<Table, SourceError> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| SourceError::Malformed(e.to_string()))?;
    let rows: Vec<Value> = features(&value).into_iter().map(row).collect();
    match rows.is_empty() {
        true => Err(SourceError::Empty),
        false => Ok(document(&Value::Array(rows))),
    }
}

pub struct GeoJson(pub &'static str, pub &'static [&'static str]);

impl Source for GeoJson {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.1
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        parse(&encoding::decode(bytes).1)
    }
}

inventory::submit! { SourceEntry(&GeoJson("geojson", &["geojson"])) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Kind;

    fn cells(table: &Table, row: usize) -> Vec<String> {
        table.row(row).map(|c| c.to_string()).collect()
    }

    #[test]
    fn reads_every_feature_as_a_row_with_its_properties_and_centre() {
        let table = parse(
            r#"{"type":"FeatureCollection","features":[
                {"type":"Feature","id":"FR","properties":{"name":"France","pop":68},
                 "geometry":{"type":"Polygon","coordinates":[[[0,40],[4,40],[4,50],[0,50]]]}},
                {"type":"Feature","properties":{"name":"Lyon","pop":0.5},
                 "geometry":{"type":"Point","coordinates":[4.83,45.76]}},
                {"type":"Feature","properties":{"name":"Nowhere"},"geometry":null}]}"#,
        )
        .unwrap();
        assert_eq!(
            table.names(),
            [
                "id",
                "name",
                "pop",
                "geometry",
                "longitude",
                "latitude",
                SHAPE
            ]
        );
        let square = r#"{"type":"Polygon","coordinates":[[[0,40],[4,40],[4,50],[0,50]]]}"#;
        assert_eq!(
            cells(&table, 0),
            ["FR", "France", "68", "Polygon", "2", "45", square]
        );
        assert_eq!(
            cells(&table, 1),
            ["", "Lyon", "0.5", "Point", "4.83", "45.76", ""]
        );
        assert_eq!(cells(&table, 2), ["", "Nowhere", "", "", "", "", ""]);
        assert_eq!(table.kind("latitude"), Some(Kind::Numeric));
    }

    #[test]
    fn reads_a_lone_feature_or_geometry_and_rejects_empty_collections() {
        let single = parse(r#"{"type":"Feature","properties":{"a":1},"geometry":{"type":"MultiPoint","coordinates":[[0,0],[2,2]]}}"#).unwrap();
        assert_eq!(cells(&single, 0), ["1", "MultiPoint", "1", "1"]);
        let bare = parse(r#"{"type":"LineString","coordinates":[[0,0],[10,0]]}"#).unwrap();
        assert_eq!(cells(&bare, 0)[..3], ["LineString", "5", "0"]);
        assert!(cells(&bare, 0)[3].contains("LineString"));
        assert_eq!(
            parse(r#"{"type":"FeatureCollection","features":[]}"#).err(),
            Some(SourceError::Empty)
        );
        assert!(parse("{oops").is_err());
    }

    #[test]
    fn opens_geojson_files_by_extension() {
        assert_eq!(
            super::super::for_extension("GeoJSON").map(|s| s.id()),
            Some("geojson")
        );
    }
}
