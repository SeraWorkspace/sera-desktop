use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{
    images::pictures::{Gallery, Picture},
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn kept(studio: &Studio, picture: Picture) -> Result<Value, Fault> {
    let reference = Gallery::of(&studio.settings).keep(&picture)?;
    Ok(json!({ "reference": reference, "bytes": picture.1.len() }))
}

fn keep(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    kept(studio, Picture::from_url(&arg::<String>(args, "url")?)?)
}

fn import(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    kept(studio, Picture::from_path(&arg::<PathBuf>(args, "path")?)?)
}

fn read(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let picture = Gallery::of(&studio.settings).read(&arg::<String>(args, "reference")?)?;
    Ok(json!({ "url": picture.url() }))
}

inventory::submit! { Endpoint("pictures.keep", keep) }
inventory::submit! { Endpoint("pictures.import", import) }
inventory::submit! { Endpoint("pictures.read", read) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn keeps_and_reads_a_picture_through_the_ipc() {
        let dir = std::env::temp_dir().join(format!("sera-picture-ipc-{}", std::process::id()));
        let studio = Studio::default();
        studio.settings.attach(&dir.join("settings.json"));
        let url = "data:image/png;base64,iVBORw0KGgo=";
        let kept = dispatch(&studio, "pictures.keep", &json!({ "url": url })).unwrap();
        let reference = kept["reference"].as_str().unwrap();
        let read = dispatch(&studio, "pictures.read", &json!({ "reference": reference })).unwrap();
        assert_eq!(read["url"], url);
        assert!(dispatch(
            &studio,
            "pictures.read",
            &json!({ "reference": "picture:none.png" })
        )
        .is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
