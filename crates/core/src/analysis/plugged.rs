use std::sync::RwLock;

use rhai::{Array, Dynamic, Map};
use serde_json::{Map as Object, Value};

use super::{Analyse, Analysis, Ask, Fit, Picture, Role, Setting};
use crate::{
    plugin::{self, Plugin},
    script::Frame,
};

const POINT: &str = "analyses";

struct Contributed {
    plugin: &'static Plugin,
    id: String,
    title: String,
    description: String,
    function: String,
    roles: &'static [Role],
}

impl Analyse for Contributed {
    fn id(&self) -> &str {
        &self.id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn order(&self) -> u8 {
        u8::MAX
    }

    fn roles(&self) -> &[Role] {
        self.roles
    }

    fn settings(&self) -> &[Setting] {
        &[]
    }

    fn run(&self, ask: &Ask<'_>) -> Result<Analysis, String> {
        let roles: Map = self
            .roles
            .iter()
            .map(|role| {
                let column = ask.optional(role.0).map_or("", |(name, _)| name);

                (role.0.into(), Dynamic::from(column.to_owned()))
            })
            .collect();

        let found = self.plugin.analyse(&self.function, ask.table, roles)?;

        answer(&self.title, found)
    }
}

fn text(map: &Map, key: &str) -> String {
    map.get(key)
        .and_then(|value| value.clone().into_string().ok())
        .unwrap_or_default()
}

fn json(value: &Dynamic) -> Value {
    if let Ok(number) = value.as_int() {
        return Value::from(number);
    }

    if let Ok(number) = value.as_float() {
        return Value::from(number);
    }

    if let Ok(flag) = value.as_bool() {
        return Value::from(flag);
    }

    if value.is_unit() {
        return Value::Null;
    }

    if let Some(items) = value.clone().try_cast::<Array>() {
        return Value::Array(items.iter().map(json).collect());
    }

    if let Some(map) = value.clone().try_cast::<Map>() {
        return Value::Object(
            map.iter()
                .map(|(key, value)| (key.to_string(), json(value)))
                .collect::<Object<String, Value>>(),
        );
    }

    Value::from(value.to_string())
}

fn answer(title: &str, found: Dynamic) -> Result<Analysis, String> {
    let map = found
        .try_cast::<Map>()
        .ok_or_else(|| format!("{title} must return a map with a table"))?;

    let table = map
        .get("table")
        .and_then(|value| value.clone().try_cast::<Frame>())
        .ok_or_else(|| format!("{title} must return a table"))?;

    let chart = map
        .get("chart")
        .and_then(|value| value.clone().try_cast::<Map>())
        .unwrap_or_default();

    let family = Some(text(&chart, "family")).filter(|f| !f.is_empty());
    let variant = Some(text(&chart, "variant")).filter(|v| !v.is_empty());
    let named = Some(text(&chart, "title")).filter(|t| !t.is_empty());
    let kwargs = chart.get("kwargs").map_or(Value::Null, json);

    let picture = Picture::new(
        family.as_deref().unwrap_or("table"),
        variant.as_deref().unwrap_or("basic"),
        named.as_deref().unwrap_or(title),
        kwargs,
    );

    Ok(Analysis::new(table.table().clone(), picture)
        .says(text(&map, "summary"))
        .coded(text(&map, "code")))
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn titled(id: &str) -> String {
    let mut letters = id.chars();

    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn made(plugin: &'static Plugin, item: &Value) -> &'static dyn Analyse {
    let function = item["function"].as_str().unwrap_or_default();

    let roles: Vec<Role> = item["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|role| Role(leak(role), leak(&titled(role)), Fit::Any, false))
        .collect();

    Box::leak(Box::new(Contributed {
        plugin,
        id: format!("{}.{function}", plugin.slug()),
        title: item["title"].as_str().unwrap_or(function).into(),
        description: item["description"].as_str().unwrap_or_default().into(),
        function: function.into(),
        roles: Box::leak(roles.into_boxed_slice()),
    }))
}

static PLUGGED: RwLock<Vec<(usize, &'static dyn Analyse)>> = RwLock::new(Vec::new());

pub(super) fn plugged() -> Vec<&'static dyn Analyse> {
    plugin::contributions(POINT)
        .into_iter()
        .map(|(plugin, _, item)| {
            let key = std::ptr::from_ref(item) as usize;

            let known = PLUGGED
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, template)| *template);

            known.unwrap_or_else(|| {
                let template = made(plugin, item);

                PLUGGED
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((key, template));

                template
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::{
        analysis::{
            find, run,
            tests::{ask, numbers, pairs, table},
        },
        plugin::{install, uninstall, Plugin, CODE, MANIFEST},
    };

    const PLUGIN: &str = r#"{
        "id": "shares",
        "name": "Shares",
        "version": "1.0.0",
        "contributes": {
            "analyses": [{
                "title": "Double",
                "function": "double",
                "description": "Doubles a column",
                "roles": ["value"]
            }]
        }
    }"#;

    const SCRIPT: &str = r#"
fn double(table, roles) {
    let name = roles.value;
    let doubled = table.column(name).map(|v| v * 2.0);

    table.set("doubled", doubled);

    #{
        table: table,
        summary: `doubled ${name}`,
        chart: #{ family: "bar", kwargs: #{ values: doubled } }
    }
}
"#;

    #[test]
    fn a_plugin_adds_a_template_that_runs_like_the_built_in_ones() {
        let folder =
            std::env::temp_dir().join(format!("sera-analysis-plugin-{}", std::process::id()));

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(MANIFEST), PLUGIN).unwrap();
        std::fs::write(folder.join(CODE), SCRIPT).unwrap();

        let plugin = install(Plugin::load(&folder).unwrap());
        let id = format!("{}.double", plugin.slug());
        let template = find(&id).expect("listed");

        assert_eq!(template.title(), "Double");
        assert_eq!(template.roles()[0].1, "Value");

        let data = table(&["amount"], &[&["1"], &["2.5"]]);
        let roles = pairs(&[("value", "amount")]);
        let options = pairs(&[]);
        let found = run(template, &ask(&data, &roles, &options)).unwrap();

        assert_eq!(numbers(&found.table, "doubled"), [2.0, 5.0]);
        assert_eq!(found.summary, "doubled amount");
        assert_eq!(found.picture.family, "bar");
        assert_eq!(found.picture.kwargs["values"][1], 5.0);

        uninstall(&plugin.manifest.id);

        assert!(find(&id).is_none());
    }
}
