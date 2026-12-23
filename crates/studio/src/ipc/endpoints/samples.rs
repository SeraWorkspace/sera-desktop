use serde_json::{json, Value};

use super::{processes::restore, summary};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    samples,
    studio::dataset,
    Studio,
};

fn list(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(samples::all()
        .map(|s| json!({ "id": s.id(), "title": s.title(), "summary": s.summary() }))
        .collect())
}

fn open(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let sample = samples::find(&id).ok_or_else(|| Fault::new(format!("no sample named {id}")))?;
    let path = sample.materialize()?;
    let mut session = studio.session();
    let opened = session.open(&path)?;
    restore(studio, &mut session, opened)?;
    super::formats::restore(studio, &mut session, opened)?;
    super::paints::restore(studio, &mut session, opened)?;
    Ok(summary(dataset(&session, opened.0)?))
}

inventory::submit! { Endpoint("samples.list", list) }
inventory::submit! { Endpoint("samples.open", open) }
inventory::submit! { Grant("samples.open", Role::Editor) }
inventory::submit! { Trace("samples.open", "dataset.open", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn every_sample_opens() {
        let studio = Studio::default();
        let listed = dispatch(&studio, "samples.list", &Value::Null).unwrap();
        for sample in listed.as_array().unwrap() {
            let opened = dispatch(&studio, "samples.open", &json!({ "id": sample["id"] })).unwrap();
            assert!(opened["rows"].as_u64().unwrap() > 100);
        }
    }
}
