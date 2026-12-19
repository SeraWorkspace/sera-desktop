use std::path::PathBuf;

use serde_json::{json, Value};

use sera_desktop_core::DatasetId;

use super::{processes::restore, summary};
use crate::{
    ipc::{arg, Endpoint, Fault},
    studio::dataset,
    Studio,
};

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let mut session = studio.session();
    let id = session.open(&path)?;
    restore(studio, &mut session, id)?;
    Ok(summary(dataset(&session, id.0)?))
}

fn close(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: usize = arg(args, "id")?;
    Ok(json!(studio.session().close(DatasetId(id))))
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(studio.session().datasets().iter().map(summary).collect())
}

inventory::submit! { Endpoint("datasets.open", open) }
inventory::submit! { Endpoint("datasets.close", close) }
inventory::submit! { Endpoint("datasets.list", list) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn opens_lists_and_closes_a_file() {
        let dir = std::env::temp_dir().join(format!("sera-studio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny.csv");
        std::fs::write(&path, "a,b\n1,x\n2,y\n").unwrap();
        let studio = Studio::default();
        let opened = dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap();
        assert_eq!(
            (opened["rows"].as_u64(), opened["columns"].as_u64()),
            (Some(2), Some(2))
        );
        let listed = dispatch(&studio, "datasets.list", &Value::Null).unwrap();
        assert_eq!(listed.as_array().map(Vec::len), Some(1));
        let closed = dispatch(&studio, "datasets.close", &json!({ "id": opened["id"] })).unwrap();
        assert_eq!(closed, json!(true));
        assert!(dispatch(
            &studio,
            "datasets.open",
            &json!({ "path": dir.join("x.xlsx") })
        )
        .is_err());
    }
}
