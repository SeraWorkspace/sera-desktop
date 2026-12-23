use std::{fs::File, io::BufWriter, path::PathBuf, sync::Arc};

use serde_json::{json, Value};

use sera_desktop_core::{
    profile::{correlations, duplicates},
    sink, Table,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

pub(super) struct Snapshot(pub Arc<Table>, pub Option<Arc<[u32]>>);

impl Snapshot {
    pub(super) fn take(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let session = studio.session();
        let dataset = dataset(&session, arg(args, "id")?)?;
        Ok(Self(dataset.table.clone(), dataset.origin.clone()))
    }

    pub(super) fn source(&self, row: u32) -> u32 {
        self.1.as_ref().map_or(row, |origin| origin[row as usize])
    }
}

fn repeated(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let snapshot = Snapshot::take(studio, args)?;
    let found = duplicates(&snapshot.0);
    let origin: Vec<u32> = found
        .sample
        .iter()
        .map(|&row| snapshot.source(row))
        .collect();
    Ok(json!({
        "rows": found.rows,
        "groups": found.groups,
        "sample": found.sample,
        "origin": origin,
    }))
}

fn related(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let Snapshot(table, ..) = Snapshot::take(studio, args)?;
    let found = correlations(&table);
    Ok(json!({
        "names": found.names,
        "matrix": found.matrix,
        "sampled": found.sampled,
    }))
}

fn formats(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(sink::all()
        .map(|s| json!({ "extension": s.extension(), "title": s.title() }))
        .collect())
}

fn excel(studio: &Studio, args: &Value) -> Result<sink::Formats, Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(dataset
        .looks
        .iter()
        .filter_map(|(column, look)| look.excel().map(|code| (column.clone(), code)))
        .collect())
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let writer = sink::find(extension)
        .ok_or_else(|| Fault::new(format!("no writer for .{extension} files")))?;
    let Snapshot(table, ..) = Snapshot::take(studio, args)?;
    let formats = excel(studio, args)?;
    let mut out = BufWriter::new(File::create(&path)?);
    match sink::styled(extension).filter(|_| !formats.is_empty()) {
        Some(styled) => styled.write(&table, &formats, &mut out)?,
        None => writer.write(&table, &mut out)?,
    }
    drop(out);
    Ok(json!({
        "path": path,
        "rows": table.shape().0,
        "bytes": std::fs::metadata(&path)?.len(),
    }))
}

inventory::submit! { Endpoint("table.duplicates", repeated) }
inventory::submit! { Endpoint("table.correlations", related) }
inventory::submit! { Endpoint("table.formats", formats) }
inventory::submit! { Endpoint("table.save", save) }
inventory::submit! { Grant("table.duplicates", Role::Viewer) }
inventory::submit! { Grant("table.correlations", Role::Viewer) }
inventory::submit! { Grant("table.formats", Role::Viewer) }
inventory::submit! { Kind("data.export", "Exported the data") }
inventory::submit! { Trace("table.save", "data.export", Source::Result("/path")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn studio_with(name: &str, text: &str) -> (Studio, Value, PathBuf) {
        let dir = std::env::temp_dir().join(format!("sera-explore-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        (studio, opened["id"].clone(), dir)
    }

    #[test]
    fn reports_duplicates_and_correlations() {
        let (studio, id, _) = studio_with("dup.csv", "a,b,c\n1,2,x\n2,4,y\n1,2,x\n3,6,z\n");
        let found = dispatch(&studio, "table.duplicates", &json!({ "id": id })).unwrap();
        assert_eq!(
            found,
            json!({ "rows": 1, "groups": 1, "sample": [2], "origin": [2] })
        );
        let related = dispatch(&studio, "table.correlations", &json!({ "id": id })).unwrap();
        assert_eq!(related["names"], json!(["a", "b"]));
        assert_eq!(related["matrix"][0][1], json!(1.0));
        assert_eq!(related["sampled"], json!(4));
    }

    #[test]
    fn writes_column_formats_into_the_workbook() {
        let (studio, id, dir) = studio_with("looks.csv", "city,n\nParis,1250\nLyon,2\n");
        let euros =
            json!({ "style": "currency", "currency": "EUR", "decimals": 0, "grouping": true });
        dispatch(
            &studio,
            "formats.set",
            &json!({ "id": id, "column": "n", "format": euros }),
        )
        .unwrap();
        let book = dir.join("looks.xlsx");
        dispatch(&studio, "table.save", &json!({ "id": id, "path": book })).unwrap();
        let bytes = std::fs::read(&book).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut styles = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("xl/styles.xml").unwrap(), &mut styles)
            .unwrap();
        assert!(styles.contains("#,##0\\ &quot;€&quot;"));
        let mut sheet = String::new();
        std::io::Read::read_to_string(
            &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
            &mut sheet,
        )
        .unwrap();
        assert!(sheet.contains(r#"<c r="B2" s="5"><v>1250</v></c>"#));
    }

    #[test]
    fn saves_the_processed_table_in_every_registered_format() {
        let (studio, id, dir) = studio_with("save.csv", "city,n\nParis,1\nLyon,2\n");
        let formats = dispatch(&studio, "table.formats", &json!({})).unwrap();
        let extensions: Vec<&str> = formats
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f["extension"].as_str())
            .collect();
        assert!(["csv", "json", "parquet"]
            .iter()
            .all(|e| extensions.contains(e)));
        let csv = dir.join("out.csv");
        let saved = dispatch(&studio, "table.save", &json!({ "id": id, "path": csv })).unwrap();
        assert_eq!(saved["rows"], json!(2));
        assert_eq!(
            std::fs::read_to_string(&csv).unwrap(),
            "city,n\nParis,1\nLyon,2\n"
        );
        let parquet = dir.join("out.parquet");
        dispatch(&studio, "table.save", &json!({ "id": id, "path": parquet })).unwrap();
        let reopened = dispatch(&studio, "datasets.open", &json!({ "path": parquet })).unwrap();
        assert_eq!(reopened["rows"], json!(2));
        assert!(dispatch(
            &studio,
            "table.save",
            &json!({ "id": id, "path": dir.join("out.xyz") })
        )
        .is_err());
    }
}
