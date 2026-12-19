use serde_json::{json, Map, Value};

use sera_desktop_core::{
    chart::{self, Role},
    ChartSpec, Family,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    studio::dataset,
    Studio,
};

fn role(role: &Role) -> Value {
    json!({ "name": role.name(), "kind": role.kind().label(), "required": role.required() })
}

fn family(family: &Family) -> Value {
    json!({
        "id": family.id(),
        "title": family.title(),
        "roles": family.roles().iter().map(role).collect::<Vec<_>>(),
    })
}

fn spec(spec: &ChartSpec) -> Value {
    let bindings: Map<String, Value> = spec
        .bindings
        .iter()
        .map(|(role, column)| ((*role).to_owned(), json!(column)))
        .collect();
    json!({ "family": spec.family.id(), "bindings": bindings })
}

fn families(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let mut families: Vec<_> = chart::all().collect();
    families.sort_by_key(|f| f.id());
    Ok(families.into_iter().map(family).collect())
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let dataset = dataset(&session, arg(args, "id")?)?;
    Ok(chart::suggest(&dataset.table).iter().map(spec).collect())
}

inventory::submit! { Endpoint("charts.families", families) }
inventory::submit! { Endpoint("charts.suggest", suggest) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn lists_families_with_their_roles() {
        let families = dispatch(&Studio::default(), "charts.families", &Value::Null).unwrap();
        let bar = families
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == "bar")
            .unwrap();
        assert_eq!(
            bar["roles"][0],
            json!({ "name": "labels", "kind": "categorical", "required": true })
        );
    }
}
