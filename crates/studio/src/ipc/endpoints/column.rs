use serde_json::{json, Value};

use sera_desktop_core::{
    code::{self, script},
    profile::spread,
    Column,
};

use super::explore::Snapshot;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    Studio,
};

fn pick<'a>(snapshot: &'a Snapshot, name: &str) -> Result<&'a Column, Fault> {
    snapshot
        .0
        .column(name)
        .ok_or_else(|| Fault::new(format!("no column named {name}")))
}

fn measure(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let snapshot = Snapshot::take(studio, args)?;
    let found = spread(pick(&snapshot, &arg::<String>(args, "name")?)?);
    Ok(found.map_or(Value::Null, |s| {
        let origin: Vec<u32> = s.sample.iter().map(|&r| snapshot.source(r)).collect();
        json!({
            "count": s.count,
            "mean": s.mean,
            "deviation": s.deviation,
            "min": s.min,
            "quartiles": s.quartiles,
            "max": s.max,
            "fences": [s.fences.0, s.fences.1],
            "outliers": s.outliers,
            "sample": s.sample,
            "origin": origin,
            "sampled": s.sampled,
        })
    }))
}

fn dialects(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut all: Vec<_> = code::all().collect();
    all.sort_by_key(|d| d.id());
    Ok(all
        .iter()
        .map(|d| json!({ "id": d.id(), "title": d.title() }))
        .collect())
}

fn write(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let wanted: String = arg(args, "dialect")?;
    let dialect =
        code::find(&wanted).ok_or_else(|| Fault::new(format!("unknown dialect {wanted}")))?;
    let name: String = arg(args, "name")?;
    let snapshot = Snapshot::take(studio, args)?;
    let column = pick(&snapshot, &name)?;
    let body = dialect
        .grammar()
        .column(&name, column.kind(), spread(column).as_ref());
    Ok(json!({ "code": script(dialect, &snapshot.2, snapshot.3.as_deref(), body) }))
}

inventory::submit! { Endpoint("column.spread", measure) }
inventory::submit! { Endpoint("column.dialects", dialects) }
inventory::submit! { Endpoint("column.code", write) }
inventory::submit! { Grant("column.spread", Role::Viewer) }
inventory::submit! { Grant("column.dialects", Role::Viewer) }
inventory::submit! { Grant("column.code", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn studio(tag: &str) -> (Studio, Value) {
        let dir = std::env::temp_dir().join(format!("sera-column-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        std::fs::write(
            &path,
            "city,sales\na,1\nb,2\nc,3\nd,4\ne,5\nf,6\ng,7\nh,8\ni,100\n",
        )
        .unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        (studio, opened["id"].clone())
    }

    #[test]
    fn measures_numeric_columns_only() {
        let (studio, id) = studio("measures");
        let found = dispatch(
            &studio,
            "column.spread",
            &json!({ "id": id, "name": "sales" }),
        )
        .unwrap();
        assert_eq!(found["quartiles"], json!([3.0, 5.0, 7.0]));
        assert_eq!(found["outliers"], json!(1));
        assert_eq!(found["origin"], json!([8]));
        let text = dispatch(
            &studio,
            "column.spread",
            &json!({ "id": id, "name": "city" }),
        )
        .unwrap();
        assert_eq!(text, Value::Null);
        assert!(dispatch(
            &studio,
            "column.spread",
            &json!({ "id": id, "name": "nope" })
        )
        .is_err());
    }

    #[test]
    fn writes_code_in_every_dialect() {
        let (studio, id) = studio("dialects");
        let listed = dispatch(&studio, "column.dialects", &json!({})).unwrap();
        assert_eq!(listed[0]["id"], json!("pandas"));
        let pandas = dispatch(
            &studio,
            "column.code",
            &json!({ "id": id, "name": "sales", "dialect": "pandas" }),
        )
        .unwrap();
        let text = pandas["code"].as_str().unwrap();
        assert!(text.contains("pd.read_csv(") && text.contains("sales.csv"));
        assert!(text.contains("> 13.0"));
        assert!(dispatch(
            &studio,
            "column.code",
            &json!({ "id": id, "name": "sales", "dialect": "cobol" })
        )
        .is_err());
    }
}
