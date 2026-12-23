use std::path::PathBuf;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    library::{install::PACKAGE, Request},
    notebook::interpreters,
    python, Studio,
};

fn scan() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}

fn catalog(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let chosen = python::chosen(&studio.settings, None);
    let active = match arg::<Option<bool>>(args, "wait")?.unwrap_or(false) {
        true => studio.library.refresh(&chosen, &scan()),
        false => {
            studio.library.check(&chosen, &scan());
            studio.library.current()
        }
    };
    Ok(active.wire.clone())
}

fn status(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let active = studio.library.current();
    Ok(json!({
        "source": active.source,
        "title": active.source.title(),
        "interpreter": python::chosen(&studio.settings, None),
        "status": studio.library.status(),
    }))
}

fn check(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let chosen = python::chosen(&studio.settings, None);
    studio.library.check(&chosen, &scan());
    status(studio, args)
}

fn choose(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let interpreter: String = arg(args, "interpreter")?;
    studio.settings.set(python::SETTING, json!(interpreter))?;
    let active = studio.library.refresh(&interpreter, &scan());
    Ok(json!({ "source": active.source, "title": active.source.title() }))
}

fn install(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let interpreter = python::chosen(&studio.settings, None);
    let installed =
        interpreters::install(&interpreter, &[PACKAGE.to_owned()]).map_err(Fault::new)?;
    let active = studio.library.refresh(&interpreter, &scan());
    Ok(json!({
        "ok": installed.ok,
        "output": installed.output,
        "source": active.source,
        "title": active.source.title(),
    }))
}

fn draw(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request: Request =
        serde_json::from_value(args.clone()).map_err(|error| Fault::new(error.to_string()))?;
    let html = studio.library.draw(&request)?;
    Ok(json!({ "html": html }))
}

inventory::submit! { Endpoint("catalog.get", catalog) }
inventory::submit! { Endpoint("catalog.draw", draw) }
inventory::submit! { Endpoint("catalog.status", status) }
inventory::submit! { Endpoint("catalog.check", check) }
inventory::submit! { Endpoint("catalog.choose", choose) }
inventory::submit! { Endpoint("catalog.install", install) }
inventory::submit! { Kind("catalog.choose", "Switched the SeraPlot library") }
inventory::submit! { Kind("catalog.install", "Installed SeraPlot") }
inventory::submit! { Trace("catalog.choose", "catalog.choose", Source::Result("/title")) }
inventory::submit! { Trace("catalog.install", "catalog.install", Source::Result("/title")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn serves_a_catalog_with_its_source() {
        let studio = Studio::default();
        let served = dispatch(&studio, "catalog.get", &Value::Null).unwrap();
        assert!(served["families"].as_array().is_some_and(|f| !f.is_empty()));
        assert!(served["title"].as_str().unwrap().starts_with("SeraPlot "));
        let status = dispatch(&studio, "catalog.status", &Value::Null).unwrap();
        assert!(status["source"]["origin"].is_string());
        assert!(served["beyond"]["families"].is_array());
    }

    #[test]
    fn drawing_without_a_library_explains_why() {
        let studio = Studio::default();
        let asked = json!({ "family": "bar", "kwargs": {}, "methods": [] });
        assert!(dispatch(&studio, "catalog.draw", &asked).is_err());
    }
}
