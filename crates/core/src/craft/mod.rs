mod parts;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const INDEX: &str = "index";
const DX: &str = "dx";
const DY: &str = "dy";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gesture {
    Text,
    Color,
    Size,
    Angle,
    Side,
    Move,
    Align,
}

pub struct Part(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub &'static str,
    pub bool,
);

pub struct Edit(
    pub &'static str,
    pub Gesture,
    pub &'static str,
    pub &'static [&'static str],
);

inventory::collect!(Part);
inventory::collect!(Edit);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    #[serde(default)]
    pub args: Map<String, Value>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Target {
    pub part: String,
    #[serde(default)]
    pub index: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Span(pub f64, pub f64);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Placement {
    pub side: String,
    pub at: Span,
    pub within: Span,
}

impl Part {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn selector(&self) -> &'static str {
        self.3
    }

    pub fn indexed(&self) -> bool {
        self.4
    }

    pub fn all() -> Vec<&'static Part> {
        let mut all: Vec<_> = inventory::iter::<Part>.into_iter().collect();
        all.sort_by_key(|part| part.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Part> {
        inventory::iter::<Part>
            .into_iter()
            .find(|part| part.id() == id)
    }

    pub fn edits(&self) -> Vec<&'static Edit> {
        inventory::iter::<Edit>
            .into_iter()
            .filter(|edit| edit.0 == self.id())
            .collect()
    }

    pub fn edit(&self, gesture: Gesture) -> Option<&'static Edit> {
        self.edits().into_iter().find(|edit| edit.1 == gesture)
    }
}

impl Edit {
    pub fn gesture(&self) -> Gesture {
        self.1
    }

    pub fn method(&self) -> &'static str {
        self.2
    }

    pub fn args(&self) -> &'static [&'static str] {
        self.3
    }

    pub fn owns(&self, name: &str) -> bool {
        self.args().contains(&name)
    }
}

impl Call {
    fn new(name: &str) -> Self {
        let mut rest = Map::new();
        rest.insert("enabled".into(), Value::Bool(true));
        Self {
            name: name.to_owned(),
            args: Map::new(),
            rest,
        }
    }

    fn number(&self, name: &str) -> f64 {
        self.args.get(name).and_then(Value::as_f64).unwrap_or(0.0)
    }

    fn aims(&self, method: &str, index: Option<i64>) -> bool {
        self.name == method && self.args.get(INDEX).and_then(Value::as_i64) == index
    }

    fn bare(&self) -> bool {
        self.args.keys().all(|key| key == INDEX)
    }
}

fn snapped(value: f64, grid: f64) -> f64 {
    match grid > 0.0 {
        true => (value / grid).round() * grid,
        false => value.round(),
    }
}

fn number(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or(Value::Null, |n| {
        match value.fract() == 0.0 && value.abs() < 1e15 {
            true => Value::from(value as i64),
            false => Value::Number(n),
        }
    })
}

pub fn aligned(placement: &Placement) -> Result<f64, String> {
    let Placement { side, at, within } = placement;
    let goal = match side.as_str() {
        "left" => within.0,
        "center" => (within.0 + within.1 - at.1) / 2.0,
        "right" => within.1 - at.1,
        other => return Err(format!("{other} is not left, center or right")),
    };
    Ok(goal - at.0)
}

fn written(edit: &Edit, call: &mut Call, value: &Value, grid: f64) -> Result<(), String> {
    let first = edit.args().first().copied().unwrap_or_default();
    match edit.gesture() {
        Gesture::Text | Gesture::Side => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{} takes text", edit.method()))?;
            call.args
                .insert(first.into(), Value::String(text.to_owned()));
        }
        Gesture::Color => {
            let color = value
                .as_str()
                .filter(|text| text.starts_with('#'))
                .ok_or_else(|| format!("{} takes a #rrggbb color", edit.method()))?;
            call.args
                .insert(first.into(), Value::String(color.to_owned()));
        }
        Gesture::Size | Gesture::Angle => {
            let size = value
                .as_f64()
                .ok_or_else(|| format!("{} takes a number", edit.method()))?;
            call.args.insert(first.into(), number(size.round()));
        }
        Gesture::Move => {
            let dx = value.get(DX).and_then(Value::as_f64).unwrap_or(0.0);
            let dy = value.get(DY).and_then(Value::as_f64).unwrap_or(0.0);
            let x = snapped(call.number(DX) + dx, grid);
            let y = snapped(call.number(DY) + dy, grid);
            call.args.insert(DX.into(), number(x));
            call.args.insert(DY.into(), number(y));
        }
        Gesture::Align => {
            let placement: Placement =
                serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            let x = (call.number(DX) + aligned(&placement)?).round();
            call.args.insert(DX.into(), number(x));
            call.args.entry(DY).or_insert(number(0.0));
        }
    }
    Ok(())
}

pub fn edit(
    mut calls: Vec<Call>,
    target: &Target,
    gesture: Gesture,
    value: &Value,
    grid: f64,
) -> Result<Vec<Call>, String> {
    let part = Part::find(&target.part).ok_or_else(|| format!("no part named {}", target.part))?;
    let edit = part
        .edit(gesture)
        .ok_or_else(|| format!("the {} cannot take this edit", part.title().to_lowercase()))?;
    let index = part.indexed().then_some(target.index.unwrap_or(0));
    let at = match calls
        .iter()
        .rposition(|call| call.aims(edit.method(), index))
    {
        Some(at) => at,
        None => {
            let mut call = Call::new(edit.method());
            index.map(|index| call.args.insert(INDEX.into(), Value::from(index)));
            calls.push(call);
            calls.len() - 1
        }
    };
    written(edit, &mut calls[at], value, grid)?;
    Ok(calls)
}

pub fn reset(calls: Vec<Call>, target: &Target) -> Vec<Call> {
    let Some(part) = Part::find(&target.part) else {
        return calls;
    };
    let index = part.indexed().then_some(target.index.unwrap_or(0));
    let edits = part.edits();
    calls
        .into_iter()
        .filter_map(|mut call| {
            let owned: Vec<_> = edits
                .iter()
                .filter(|edit| call.aims(edit.method(), index))
                .collect();
            if owned.is_empty() {
                return Some(call);
            }
            call.args
                .retain(|key, _| !owned.iter().any(|edit| edit.owns(key)));
            (!call.bare()).then_some(call)
        })
        .collect()
}

pub fn touched(calls: &[Call], target: &Target) -> bool {
    reset(calls.to_vec(), target).as_slice() != calls
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn calls(value: Value) -> Vec<Call> {
        serde_json::from_value(value).unwrap()
    }

    fn target(part: &str, index: Option<i64>) -> Target {
        Target {
            part: part.into(),
            index,
        }
    }

    #[test]
    fn every_part_has_edits_with_methods_and_unique_ids() {
        let parts = Part::all();
        assert!(parts.len() >= 7);
        assert!(parts
            .iter()
            .all(|p| parts.iter().filter(|o| o.id() == p.id()).count() == 1));
        assert!(parts.iter().all(|p| !p.edits().is_empty()));
        assert!(parts.iter().all(|p| !p.selector().is_empty()));
        assert!(inventory::iter::<Edit>
            .into_iter()
            .all(|e| Part::find(e.0).is_some() && !e.args().is_empty()));
    }

    #[test]
    fn a_title_edit_becomes_one_method_call_updated_in_place() {
        let first = edit(
            vec![],
            &target("title", None),
            Gesture::Color,
            &json!("#112233"),
            0.0,
        )
        .unwrap();
        let again = edit(
            first,
            &target("title", None),
            Gesture::Color,
            &json!("#445566"),
            0.0,
        )
        .unwrap();
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].name, "title_color");
        assert_eq!(again[0].args["color"], "#445566");
        assert_eq!(again[0].rest["enabled"], true);
    }

    #[test]
    fn moves_add_up_and_snap_to_the_grid() {
        let moved = edit(
            vec![],
            &target("legend", None),
            Gesture::Move,
            &json!({ "dx": 13, "dy": -3 }),
            8.0,
        )
        .unwrap();
        assert_eq!(moved[0].args["dx"], 16);
        assert_eq!(moved[0].args["dy"], 0);
        let nudged = edit(
            moved,
            &target("legend", None),
            Gesture::Move,
            &json!({ "dx": 1 }),
            0.0,
        )
        .unwrap();
        assert_eq!(nudged[0].args["dx"], 17);
    }

    #[test]
    fn marks_are_edited_by_index_and_keep_other_calls() {
        let list = calls(json!([
            { "name": "trendline", "args": {}, "enabled": true },
            { "name": "highlight", "args": { "index": 2, "color": "#000000" } }
        ]));
        let painted = edit(
            list,
            &target("mark", Some(0)),
            Gesture::Color,
            &json!("#ff0000"),
            0.0,
        )
        .unwrap();
        assert_eq!(painted.len(), 3);
        assert_eq!(
            painted[2].args,
            json!({ "index": 0, "color": "#ff0000" })
                .as_object()
                .cloned()
                .unwrap()
        );
        assert_eq!(painted[1].args["index"], 2);
    }

    #[test]
    fn axes_share_one_label_angle_call_and_reset_alone() {
        let x = edit(
            vec![],
            &target("x-axis", None),
            Gesture::Angle,
            &json!(30),
            0.0,
        )
        .unwrap();
        let both = edit(x, &target("y-axis", None), Gesture::Angle, &json!(-45), 0.0).unwrap();
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].args["x_angle"], 30);
        assert_eq!(both[0].args["y_angle"], -45);
        let reset_x = reset(both, &target("x-axis", None));
        assert_eq!(reset_x.len(), 1);
        assert!(!reset_x[0].args.contains_key("x_angle"));
        assert!(reset(reset_x, &target("y-axis", None)).is_empty());
    }

    #[test]
    fn align_moves_the_box_to_the_side_of_the_plot() {
        let placement = |side: &str| Placement {
            side: side.into(),
            at: Span(400.0, 100.0),
            within: Span(60.0, 860.0),
        };
        assert_eq!(aligned(&placement("left")), Ok(-340.0));
        assert_eq!(aligned(&placement("center")), Ok(10.0));
        assert_eq!(aligned(&placement("right")), Ok(360.0));
        assert!(aligned(&placement("top")).is_err());
        let list = edit(
            vec![],
            &target("title", None),
            Gesture::Align,
            &json!({ "side": "left", "at": [400, 100], "within": [60, 860] }),
            0.0,
        )
        .unwrap();
        assert_eq!(list[0].name, "title_offset");
        assert_eq!(list[0].args["dx"], -340);
    }

    #[test]
    fn wrong_values_and_unknown_parts_are_refused() {
        assert!(edit(
            vec![],
            &target("title", None),
            Gesture::Color,
            &json!("red"),
            0.0
        )
        .is_err());
        assert!(edit(
            vec![],
            &target("title", None),
            Gesture::Size,
            &json!("big"),
            0.0
        )
        .is_err());
        assert!(edit(
            vec![],
            &target("nothing", None),
            Gesture::Text,
            &json!("a"),
            0.0
        )
        .is_err());
        assert!(edit(
            vec![],
            &target("mark", None),
            Gesture::Side,
            &json!("top"),
            0.0
        )
        .is_err());
    }

    #[test]
    fn reset_removes_only_the_element_s_own_arguments() {
        let list = calls(json!([
            { "name": "title_color", "args": { "color": "#123456" } },
            { "name": "callout", "args": { "index": 1, "text": "peak", "color": "#000000" } },
            { "name": "highlight", "args": { "index": 1, "color": "#ff0000" } },
            { "name": "highlight", "args": { "index": 2, "color": "#00ff00" } }
        ]));
        assert!(touched(&list, &target("mark", Some(1))));
        assert!(!touched(&list, &target("legend", None)));
        let reset_mark = reset(list.clone(), &target("mark", Some(1)));
        assert_eq!(reset_mark.len(), 2);
        assert_eq!(reset_mark[1].args["index"], 2);
        assert_eq!(reset(list.clone(), &target("title", None)).len(), 3);
        assert_eq!(reset(list.clone(), &target("nothing", None)), list);
    }
}
