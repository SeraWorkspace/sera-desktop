use serde_json::{json, Value};

use sera_desktop_core::{
    profile, search,
    sink::{self, Copied},
    store::date,
    Profile,
};

use super::cell;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

pub const MAX_ROWS: usize = 2_000;
pub const MAX_FOUND: usize = 10_000;

fn describe(profile: &Profile<'_>) -> Value {
    json!({
        "name": profile.name,
        "kind": profile.kind.label(),
        "rows": profile.rows,
        "nulls": profile.nulls,
        "bytes": profile.bytes,
        "distinct": profile.distinct,
        "stats": profile.stats.map(|s| json!({
            "count": s.count,
            "sum": s.sum,
            "min": s.min,
            "max": s.max,
            "mean": s.mean(),
        })),
        "histogram": profile.histogram,
        "top": profile.top,
        "dates": profile.precision.zip(profile.stats).map(|(precision, s)| json!({
            "min": date::format(s.min, precision),
            "max": date::format(s.max, precision),
        })),
    })
}

fn schema(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(profile(&dataset.table).iter().map(describe).collect())
}

fn rows(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    let table = &dataset.table;
    let (total, _) = table.shape();
    let start = arg::<usize>(args, "start")?.min(total);
    let end = (start + arg::<usize>(args, "count")?.min(MAX_ROWS)).min(total);
    let rows: Vec<Value> = (start..end)
        .map(|r| table.row(r).map(cell).collect())
        .collect();
    let origin: Vec<usize> = (start..end).map(|r| dataset.source_row(r)).collect();
    let paints = super::paints::cells(dataset, start..end);
    Ok(json!({ "start": start, "total": total, "rows": rows, "origin": origin, "paints": paints }))
}

fn find(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let table = &dataset(&session, arg(args, "id")?)?.table;
    let found = search::search(table, &arg::<String>(args, "query")?, MAX_FOUND);
    Ok(json!({ "count": found.count, "rows": found.rows }))
}

fn summed(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let table = &dataset(&session, arg(args, "id")?)?.table;
    let (rows, columns) = (
        arg::<(usize, usize)>(args, "rows")?,
        arg::<(usize, usize)>(args, "columns")?,
    );
    let found = profile::summary(table, rows.0..rows.1, columns.0..columns.1);
    Ok(json!({
        "cells": found.cells,
        "count": found.filled,
        "numbers": found.numbers,
        "sum": (found.numbers > 0).then_some(found.sum),
        "mean": found.mean(),
        "min": (found.numbers > 0).then_some(found.min),
        "max": (found.numbers > 0).then_some(found.max),
    }))
}

fn copied(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let table = &dataset(&session, arg(args, "id")?)?.table;
    let (rows, columns) = (
        arg::<(usize, usize)>(args, "rows")?,
        arg::<(usize, usize)>(args, "columns")?,
    );
    let Copied(tsv, html, count) = sink::copy(table, rows.0..rows.1, columns.0..columns.1);
    Ok(json!({ "tsv": tsv, "html": html, "rows": count }))
}

inventory::submit! { Endpoint("table.copy", copied) }
inventory::submit! { Endpoint("table.summary", summed) }
inventory::submit! { Endpoint("table.search", find) }
inventory::submit! { Endpoint("table.schema", schema) }
inventory::submit! { Endpoint("table.rows", rows) }
inventory::submit! { Grant("table.copy", Role::Viewer) }
inventory::submit! { Grant("table.summary", Role::Viewer) }
inventory::submit! { Grant("table.search", Role::Viewer) }
inventory::submit! { Grant("table.schema", Role::Viewer) }
inventory::submit! { Grant("table.rows", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn studio_with(text: &str) -> (Studio, Value) {
        let dir = std::env::temp_dir().join(format!("sera-table-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("t{}.csv", text.len()));
        std::fs::write(&path, text).unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        (studio, opened["id"].clone())
    }

    #[test]
    fn pages_rows_and_clamps_the_window() {
        let (studio, id) = studio_with("n,label\n1,a\n2,\n3,c\n");
        let page = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": id, "start": 1, "count": 10 }),
        )
        .unwrap();
        assert_eq!(page["total"], json!(3));
        assert_eq!(page["rows"], json!([[2.0, null], [3.0, "c"]]));
        let past = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": id, "start": 9, "count": 2 }),
        )
        .unwrap();
        assert_eq!(past["rows"], json!([]));
    }

    #[test]
    fn dates_are_sent_as_text_and_profiled_with_their_range() {
        let (studio, id) = studio_with("day,v\n2024-03-02,1\n2024-02-29,2\n");
        let schema = dispatch(&studio, "table.schema", &json!({ "id": id })).unwrap();
        assert_eq!(schema[0]["kind"], json!("date"));
        assert_eq!(
            schema[0]["dates"],
            json!({ "min": "2024-02-29", "max": "2024-03-02" })
        );
        let page = dispatch(
            &studio,
            "table.rows",
            &json!({ "id": id, "start": 0, "count": 1 }),
        )
        .unwrap();
        assert_eq!(page["rows"], json!([["2024-03-02", 1.0]]));
    }

    #[test]
    fn searches_the_processed_view() {
        let (studio, id) = studio_with("city,n\nParis,1\nLyon,2\nPau,3\n");
        let found = dispatch(&studio, "table.search", &json!({ "id": id, "query": "PA" })).unwrap();
        assert_eq!(found, json!({ "count": 2, "rows": [0, 2] }));
    }

    #[test]
    fn describes_each_column() {
        let (studio, id) = studio_with("value,group\n4,x\n6,x\n,y\n");
        let schema = dispatch(&studio, "table.schema", &json!({ "id": id })).unwrap();
        assert_eq!(schema[0]["kind"], json!("numeric"));
        assert_eq!(schema[0]["stats"]["mean"], json!(5.0));
        assert_eq!(schema[1]["top"], json!([["x", 2], ["y", 1]]));
    }

    #[test]
    fn copies_a_selection_for_excel() {
        let (studio, id) = studio_with("city,n\nParis,1\nLyon,2.5\nPau,3\n");
        let copied = dispatch(
            &studio,
            "table.copy",
            &json!({ "id": id, "rows": [1, 3], "columns": [0, 2] }),
        )
        .unwrap();
        assert_eq!(copied["tsv"], json!("city\tn\r\nLyon\t2.5\r\nPau\t3"));
        assert_eq!(copied["rows"], json!(2));
        assert!(copied["html"].as_str().unwrap().contains("<th>city</th>"));
        let summed = dispatch(
            &studio,
            "table.summary",
            &json!({ "id": id, "rows": [0, 3], "columns": [0, 2] }),
        )
        .unwrap();
        assert_eq!(summed["sum"], json!(6.5));
        assert_eq!(summed["count"], json!(6));
        assert_eq!(summed["max"], json!(3.0));
    }
}
