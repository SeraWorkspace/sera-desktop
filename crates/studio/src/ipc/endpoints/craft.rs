use serde_json::{json, Value};

use sera_desktop_core::craft::{self, Call, Gesture, Part, Target};

use crate::{
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn target(args: &Value) -> Result<Target, Fault> {
    Ok(Target {
        part: arg(args, "part")?,
        index: arg(args, "index")?,
    })
}

fn listed(calls: Vec<Call>) -> Result<Value, Fault> {
    serde_json::to_value(calls).map_err(|e| Fault::new(e.to_string()))
}

fn parts(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(Part::all()
        .into_iter()
        .map(|part| {
            json!({
                "id": part.id(),
                "title": part.title(),
                "selector": part.selector(),
                "indexed": part.indexed(),
                "edits": part.edits().into_iter().map(|edit| json!({
                    "gesture": edit.gesture(),
                    "method": edit.method(),
                    "args": edit.args(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect())
}

fn edit(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let calls: Vec<Call> = arg(args, "methods")?;
    let gesture: Gesture = arg(args, "gesture")?;
    let snap: Option<f64> = arg(args, "snap")?;
    let value = args.get("value").cloned().unwrap_or(Value::Null);
    let edited = craft::edit(calls, &target(args)?, gesture, &value, snap.unwrap_or(0.0))
        .map_err(Fault::new)?;
    listed(edited)
}

fn reset(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let calls: Vec<Call> = arg(args, "methods")?;
    listed(craft::reset(calls, &target(args)?))
}

inventory::submit! { Endpoint("craft.parts", parts) }
inventory::submit! { Endpoint("craft.edit", edit) }
inventory::submit! { Endpoint("craft.reset", reset) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn lists_parts_and_edits_a_chart_through_its_methods() {
        let studio = Studio::default();
        let parts = dispatch(&studio, "craft.parts", &Value::Null).unwrap();
        let title = parts
            .as_array()
            .and_then(|all| all.iter().find(|p| p["id"] == "title"))
            .unwrap();
        assert!(title["edits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["gesture"] == "color" && e["method"] == "title_color"));
        let methods = json!([{ "name": "trendline", "args": {}, "enabled": false }]);
        let edited = dispatch(
            &studio,
            "craft.edit",
            &json!({ "methods": methods, "part": "mark", "index": 2, "gesture": "color", "value": "#ff0000" }),
        )
        .unwrap();
        assert_eq!(edited[0]["enabled"], false);
        assert_eq!(
            edited[1],
            json!({ "name": "highlight", "args": { "index": 2, "color": "#ff0000" }, "enabled": true })
        );
        let moved = dispatch(
            &studio,
            "craft.edit",
            &json!({ "methods": edited, "part": "legend", "gesture": "move", "value": { "dx": 5, "dy": 9 }, "snap": 4 }),
        )
        .unwrap();
        assert_eq!(moved[2]["args"], json!({ "dx": 4, "dy": 8 }));
        let reset = dispatch(
            &studio,
            "craft.reset",
            &json!({ "methods": moved, "part": "mark", "index": 2 }),
        )
        .unwrap();
        assert_eq!(reset.as_array().map(Vec::len), Some(2));
        assert!(dispatch(
            &studio,
            "craft.edit",
            &json!({ "methods": [], "part": "title", "gesture": "spin", "value": 1 }),
        )
        .is_err());
    }
}
