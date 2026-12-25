use serde_json::{json, Map, Value};

use super::{manifest::Doc, Manifest, Problem};
use crate::{command::Group, store::Kind};

pub type Read = fn(&Doc, &str) -> Result<Value, Problem>;
pub type Check = fn(&Manifest, &Value) -> Option<String>;

pub struct Point(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Read,
    pub Check,
    pub Option<Group>,
);

impl Point {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn description(&self) -> &'static str {
        self.2
    }

    pub fn read(&self, doc: &Doc, at: &str) -> Result<Value, Problem> {
        (self.3)(doc, at)
    }

    pub fn check(&self, manifest: &Manifest, item: &Value) -> Option<String> {
        (self.4)(manifest, item)
    }

    pub fn group(&self) -> Option<Group> {
        self.5
    }
}

inventory::collect!(Point);

pub fn all() -> Vec<&'static Point> {
    let mut all: Vec<_> = inventory::iter::<Point>.into_iter().collect();
    all.sort_by_key(|point| point.id());
    all
}

pub fn find(id: &str) -> Option<&'static Point> {
    inventory::iter::<Point>
        .into_iter()
        .find(|point| point.id() == id)
}

fn required(doc: &Doc, at: &str, field: &str) -> Result<String, Problem> {
    let pointer = format!("{at}/{field}");
    match doc.text(&pointer) {
        text if text.is_empty() => Err(doc.problem(&pointer, format!("needs a {field}"))),
        text => Ok(text),
    }
}

fn object(doc: &Doc, at: &str, field: &str) -> Result<Map<String, Value>, Problem> {
    let pointer = format!("{at}/{field}");
    match doc.value(&pointer) {
        Value::Null => Ok(Map::new()),
        Value::Object(fields) => Ok(fields.clone()),
        _ => Err(doc.problem(&pointer, format!("{field} must be an object"))),
    }
}

fn one_of(doc: &Doc, at: &str, field: &str, options: &[&str]) -> Result<String, Problem> {
    let pointer = format!("{at}/{field}");
    match doc.text(&pointer) {
        text if text.is_empty() => Ok(options[0].to_owned()),
        text if options.contains(&text.as_str()) => Ok(text),
        text => Err(doc.problem(
            &pointer,
            format!("`{text}` is not one of {}", options.join(", ")),
        )),
    }
}

const CELLS: [&str; 2] = ["code", "markdown"];
const THEMES: [&str; 2] = ["theme", "app"];

fn column_action(doc: &Doc, at: &str) -> Result<Value, Problem> {
    let kinds = doc.texts(&format!("{at}/kinds"));
    if let Some(wrong) = kinds
        .iter()
        .position(|kind| Kind::from_label(kind).is_none())
    {
        let known: Vec<_> = Kind::ALL.iter().map(|kind| kind.label()).collect();
        return Err(doc.problem(
            &format!("{at}/kinds/{wrong}"),
            format!("`{}` is not one of {}", kinds[wrong], known.join(", ")),
        ));
    }
    Ok(json!({
        "title": required(doc, at, "title")?,
        "transform": required(doc, at, "transform")?,
        "kinds": kinds,
    }))
}

fn listed_transform(manifest: &Manifest, item: &Value) -> Option<String> {
    let name = item["transform"].as_str().unwrap_or_default();
    (!manifest
        .transforms
        .iter()
        .any(|entry| entry.function == name))
    .then(|| format!("{name} is not one of the plugin's transforms"))
}

fn snippet(doc: &Doc, at: &str) -> Result<Value, Problem> {
    Ok(json!({
        "title": required(doc, at, "title")?,
        "code": required(doc, at, "code")?,
        "kind": one_of(doc, at, "kind", &CELLS)?,
        "description": doc.text(&format!("{at}/description")),
    }))
}

fn preset(doc: &Doc, at: &str) -> Result<Value, Problem> {
    let methods = doc
        .pointers(&format!("{at}/methods"))
        .iter()
        .map(|method| {
            Ok(json!({
                "name": required(doc, method, "name")?,
                "args": object(doc, method, "args")?,
            }))
        })
        .collect::<Result<Vec<_>, Problem>>()?;
    Ok(json!({
        "title": required(doc, at, "title")?,
        "family": required(doc, at, "family")?,
        "variant": doc.text(&format!("{at}/variant")),
        "params": object(doc, at, "params")?,
        "methods": methods,
    }))
}

fn theme(doc: &Doc, at: &str) -> Result<Value, Problem> {
    let values = object(doc, at, "values")?;
    if values.is_empty() {
        return Err(doc.problem(&format!("{at}/values"), "a theme needs values"));
    }
    Ok(json!({
        "name": required(doc, at, "name")?,
        "kind": one_of(doc, at, "kind", &THEMES)?,
        "values": values,
    }))
}

fn detector(doc: &Doc, at: &str) -> Result<Value, Problem> {
    Ok(json!({
        "title": required(doc, at, "title")?,
        "function": required(doc, at, "function")?,
        "description": doc.text(&format!("{at}/description")),
    }))
}

fn analysis(doc: &Doc, at: &str) -> Result<Value, Problem> {
    let roles = doc.texts(&format!("{at}/roles"));

    if roles.is_empty() {
        return Err(doc.problem(&format!("{at}/roles"), "an analysis needs roles"));
    }

    Ok(json!({
        "title": required(doc, at, "title")?,
        "function": required(doc, at, "function")?,
        "description": doc.text(&format!("{at}/description")),
        "roles": roles,
    }))
}

fn free(_: &Manifest, _: &Value) -> Option<String> {
    None
}

inventory::submit! { Point("columnActions", "Column actions", "Entries in the column menu that run one of the plugin's transforms on the column", column_action, listed_transform, None) }
inventory::submit! { Point("snippets", "Notebook snippets", "Cells the notebook can insert from the command palette", snippet, free, Some(Group::Notebook)) }
inventory::submit! { Point("presets", "Chart presets", "A chart family and variant with its parameters and SeraPlot chart methods, applied from the command palette", preset, free, Some(Group::Chart)) }
inventory::submit! { Point("themes", "Themes", "Chart themes and app themes listed with the saved ones", theme, free, None) }
inventory::submit! {
    Point(
        "analyses",
        "Analysis templates",
        "Functions that map columns to roles and return a table, a chart and a summary",
        analysis,
        free,
        None,
    )
}

inventory::submit! {
    Point(
        "detectors",
        "Insight detectors",
        "Functions that read the open table and return findings for the Insights view",
        detector,
        free,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_point_has_a_title_and_a_description() {
        let ids: Vec<_> = all().iter().map(|point| point.id()).collect();
        assert_eq!(
            ids,
            [
                "analyses",
                "columnActions",
                "detectors",
                "presets",
                "snippets",
                "themes"
            ]
        );
        assert!(all()
            .iter()
            .all(|point| !point.title().is_empty() && !point.description().is_empty()));
        assert!(find("panels").is_none());
    }
}
