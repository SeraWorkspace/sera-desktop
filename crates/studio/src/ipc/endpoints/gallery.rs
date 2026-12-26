use serde_json::{json, Value};

use crate::{
    images::gallery::{samples, Gallery, Shelf, Tiles},
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn gallery(studio: &Studio) -> Gallery {
    Gallery::new(&studio.settings.directory())
}

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let engine: String = arg(args, "engine")?;
    let theme: String = arg(args, "theme")?;
    let active = studio.library.current();
    let source = serde_json::to_string(&active.source).unwrap_or_default();
    let shelf = Shelf::new(&(source, engine), &theme);
    Ok(json!({
        "shelf": shelf.name(),
        "tiles": gallery(studio).open(&shelf),
        "samples": samples(&active.catalog),
    }))
}

fn keep(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "shelf")?;
    let shelf =
        Shelf::parse(&name).ok_or_else(|| Fault::new(format!("no gallery shelf {name}")))?;
    let tiles: Tiles = arg(args, "tiles")?;
    Ok(json!(gallery(studio).keep(&shelf, &tiles)?))
}

inventory::submit! { Endpoint("gallery.open", open) }
inventory::submit! { Endpoint("gallery.keep", keep) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn opens_a_shelf_and_keeps_what_the_engine_painted() {
        let studio = Studio::default();
        let asked = json!({ "engine": "test", "theme": format!("gallery-{}", std::process::id()) });
        let opened = dispatch(&studio, "gallery.open", &asked).unwrap();
        let shelf = opened["shelf"].as_str().unwrap().to_owned();
        assert!(opened["tiles"].as_object().is_some_and(|t| t.is_empty()));
        let kept = json!({ "shelf": shelf, "tiles": { "bar~basic": "<svg/>" } });
        assert_eq!(dispatch(&studio, "gallery.keep", &kept).unwrap(), json!(1));
        let reopened = dispatch(&studio, "gallery.open", &asked).unwrap();
        assert_eq!(reopened["tiles"]["bar~basic"], json!("<svg/>"));
        let stray = json!({ "shelf": "../up", "tiles": {} });
        assert!(dispatch(&studio, "gallery.keep", &stray).is_err());
        let _ = std::fs::remove_dir_all(
            studio
                .settings
                .directory()
                .join(crate::images::gallery::FOLDER)
                .join(shelf),
        );
    }
}
