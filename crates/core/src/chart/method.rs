use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use super::{dump::Doc, family::words, literal, Dump, Form};

const METHOD: &str = "chart_method";
const QUOTE: char = '\'';
const DEFAULT: &str = "Default";
const MARKS: [char; 2] = [':', ' '];
const UNGROUPED: &str = "More";
const WORD: usize = 24;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Argument {
    pub name: String,
    pub form: Form,
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub default: Value,
    pub optional: bool,
    pub doc: String,
    pub fr: String,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Method {
    pub id: String,
    pub title: String,
    pub group: String,
    pub doc: String,
    pub fr: String,
    pub aliases: Vec<String>,
    pub params: Vec<Argument>,
}

fn quoted(doc: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    doc.split(QUOTE)
        .skip(1)
        .step_by(2)
        .filter(|word| {
            !word.is_empty() && word.len() <= WORD && !word.contains(char::is_whitespace)
        })
        .for_each(|word| {
            if !found.iter().any(|known| known == word) {
                found.push(word.to_owned());
            }
        });
    found
}

fn stated(doc: &str) -> Option<Value> {
    let at = doc.rfind(DEFAULT)?;
    let rest = &doc[at + DEFAULT.len()..];
    if !rest.starts_with(MARKS) {
        return None;
    }
    let text = rest.trim_start_matches(MARKS).trim().trim_end_matches('.');
    literal::value(text).ok().or_else(|| {
        let token = text.split_whitespace().next()?;
        (Form::of(&Value::String(token.to_owned())) == Form::Color)
            .then(|| Value::String(token.to_owned()))
    })
}

fn group(doc: Option<&Doc>) -> String {
    doc.and_then(|doc| {
        let stem = doc.file.rsplit('/').next()?.split('.').next()?;
        (!stem.is_empty()).then(|| words(stem))
    })
    .unwrap_or_else(|| UNGROUPED.to_owned())
}

impl Argument {
    fn new(name: &str, form: Form, default: Option<Value>, doc: &str) -> Self {
        let form = form.refine(name, default.as_ref());
        let mut choices = match form {
            Form::Text => quoted(doc),
            _ => Vec::new(),
        };
        if let Some(Value::String(chosen)) = default.as_ref() {
            if !choices.is_empty() && !choices.contains(chosen) {
                choices.insert(0, chosen.clone());
            }
        }
        if choices.len() < 2 {
            choices.clear();
        }
        Self {
            name: name.to_owned(),
            form,
            ty: form.label(),
            optional: default.is_some(),
            default: default.unwrap_or(Value::Null),
            doc: doc.to_owned(),
            fr: String::new(),
            choices,
        }
    }

    fn editable(&self) -> bool {
        self.optional || self.form != Form::Opaque
    }
}

fn documented(doc: &Doc, defaults: &BTreeMap<String, Option<Value>>) -> Vec<Argument> {
    doc.params
        .iter()
        .map(|param| {
            let signed = defaults.get(&param.name);
            let default = signed.cloned().flatten().or_else(|| stated(&param.en));
            let optional = param.ty.contains("None")
                || signed.is_some_and(Option::is_some)
                || default.is_some();
            let mut argument =
                Argument::new(&param.name, Form::parse(&param.ty), default, &param.en);
            argument.optional = optional;
            argument.fr = param.fr.clone();
            argument
        })
        .collect()
}

fn signed(defaults: &[(String, Option<Value>)]) -> Vec<Argument> {
    defaults
        .iter()
        .map(|(name, default)| {
            let form = default.as_ref().map_or(Form::Any, Form::of);
            Argument::new(name, form, default.clone(), "")
        })
        .collect()
}

impl Method {
    fn new(name: &str, doc: Option<&Doc>, signature: Option<&str>, aliases: Vec<String>) -> Self {
        let defaults = signature.map(literal::signature).unwrap_or_default();
        let named: BTreeMap<String, Option<Value>> = defaults.iter().cloned().collect();
        let params = match doc.filter(|doc| !doc.params.is_empty() || signature.is_none()) {
            Some(doc) => documented(doc, &named),
            None => signed(&defaults),
        };
        Self {
            id: name.to_owned(),
            title: words(name),
            group: group(doc),
            doc: doc.map(|doc| doc.en.clone()).unwrap_or_default(),
            fr: doc.map(|doc| doc.fr.clone()).unwrap_or_default(),
            aliases: doc.map_or(aliases, |doc| doc.aliases.clone()),
            params,
        }
    }

    pub fn editable(&self) -> bool {
        self.params.iter().all(Argument::editable)
    }

    pub fn derive(dump: &Dump) -> Vec<Method> {
        let docs: BTreeMap<&str, &Doc> = dump
            .docs
            .iter()
            .filter(|doc| doc.category == METHOD)
            .flat_map(|doc| {
                std::iter::once(doc.name.as_str())
                    .chain(doc.aliases.iter().map(String::as_str))
                    .map(move |name| (name, doc))
            })
            .collect();
        let names: Vec<&str> = match dump.methods.is_empty() {
            true => docs
                .iter()
                .filter(|(name, doc)| *name == &doc.name.as_str())
                .map(|(name, _)| *name)
                .collect(),
            false => dump.methods.iter().map(String::as_str).collect(),
        };
        let mut heads: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        names
            .into_iter()
            .filter(|name| !name.contains('.'))
            .for_each(|name| {
                let head = docs.get(name).map_or(name, |doc| doc.name.as_str());
                let aliases = heads.entry(head).or_default();
                if name != head && !aliases.iter().any(|alias| alias == name) {
                    aliases.push(name.to_owned());
                }
            });
        heads
            .into_iter()
            .map(|(name, aliases)| {
                let signature = std::iter::once(name)
                    .chain(aliases.iter().map(String::as_str))
                    .find_map(|known| dump.signatures.get(known))
                    .map(String::as_str);
                Method::new(name, docs.get(name).copied(), signature, aliases)
            })
            .filter(Method::editable)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::dump::DocParam;
    use serde_json::json;

    fn param(name: &str, ty: &str, en: &str) -> DocParam {
        DocParam {
            name: name.into(),
            ty: ty.into(),
            en: en.into(),
            ..DocParam::default()
        }
    }

    fn dump() -> Dump {
        Dump {
            version: "1".into(),
            methods: vec![
                "highlight".into(),
                "hl".into(),
                "outline".into(),
                "playback".into(),
                "sort_by".into(),
            ],
            docs: vec![
                Doc {
                    name: "highlight".into(),
                    category: METHOD.into(),
                    file: "charts/chart.md".into(),
                    en: "Highlights one bar.".into(),
                    params: vec![
                        param("index", "int", "Bar to highlight."),
                        param("color", "str | None", ""),
                    ],
                    aliases: vec!["hl".into()],
                    ..Doc::default()
                },
                Doc {
                    name: "sort_by".into(),
                    category: METHOD.into(),
                    file: "charts/chart.md".into(),
                    en: "Sorts the bars.".into(),
                    params: vec![param(
                        "order",
                        "str",
                        "Either 'asc' or 'desc'. Default: 'desc'.",
                    )],
                    aliases: vec![],
                    ..Doc::default()
                },
            ],
            signatures: [
                ("highlight", "($self, /, index, color=None)"),
                ("outline", "($self, /, color=\"#111111\", width=2.0)"),
                ("playback", "($self, /, path, speed=1.0, callback=<object>)"),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
            ..Dump::default()
        }
    }

    #[test]
    fn documented_methods_keep_their_types_and_others_read_their_signature() {
        let methods = Method::derive(&dump());
        let ids: Vec<_> = methods.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["highlight", "outline", "playback", "sort_by"]);
        let highlight = &methods[0];
        assert_eq!(highlight.doc, "Highlights one bar.");
        assert_eq!(
            (highlight.group.as_str(), highlight.aliases.len()),
            ("Chart", 1)
        );
        assert_eq!(
            (highlight.params[0].ty, highlight.params[0].optional),
            ("int", false)
        );
        assert_eq!(
            (highlight.params[1].form, highlight.params[1].optional),
            (Form::Color, true)
        );
        let outline = &methods[1];
        assert_eq!(outline.group, UNGROUPED);
        assert_eq!(outline.params[1].default, json!(2.0));
        assert_eq!(outline.params[1].form, Form::Number);
        assert_eq!(outline.params[0].form, Form::Color);
    }

    #[test]
    fn documented_choices_and_defaults_become_enums() {
        let methods = Method::derive(&dump());
        let order = &methods[3].params[0];
        assert_eq!(order.choices, vec!["asc", "desc"]);
        assert_eq!(
            (order.default.clone(), order.optional),
            (json!("desc"), true)
        );
        assert_eq!(
            stated("Frame color. Default: #6366f1."),
            Some(json!("#6366f1"))
        );
        assert_eq!(stated("Rows. Default: all rows."), None);
        assert_eq!(stated("Defaults to the value itself."), None);
        assert!(quoted("The chart's own color isn't changed.").is_empty());
    }
}
