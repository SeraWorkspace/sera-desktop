use serde::Serialize;

use crate::store::Kind;

use super::{Form, Purpose};

const DEPTH: [&str; 2] = ["_3d", "3d"];

pub fn words(key: &str) -> String {
    let spaced = key.replace('_', " ");
    let mut chars = spaced.trim().chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn title(id: &str) -> String {
    let flat = DEPTH
        .iter()
        .find_map(|suffix| id.strip_suffix(suffix))
        .filter(|base| !base.is_empty())
        .map(|base| format!("3D {}", words(base).to_lowercase()));
    flat.unwrap_or_else(|| words(id))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Param {
    pub name: String,
    pub form: Form,
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub purpose: Purpose,
    #[serde(serialize_with = "labels")]
    pub kinds: Vec<Kind>,
    #[serde(serialize_with = "labels")]
    pub prefers: Vec<Kind>,
    pub required: bool,
    pub multiple: bool,
}

fn labels<S: serde::Serializer>(kinds: &[Kind], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(kinds.iter().map(|kind| kind.label()))
}

impl Param {
    pub fn new(name: &str, form: Form, required: bool) -> Self {
        let purpose = Purpose::of(name, form);
        let form = purpose.form(form.refine(name, None));
        Self {
            name: name.to_owned(),
            form,
            ty: form.label(),
            purpose,
            kinds: purpose.kinds(form),
            prefers: purpose.prefers(form),
            required,
            multiple: form.multiple(),
        }
    }

    pub fn data(&self) -> bool {
        !self.kinds.is_empty()
    }

    pub fn accepts(&self, kind: Kind) -> bool {
        self.kinds.contains(&kind)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Variant {
    pub key: String,
    pub aliases: Vec<String>,
    pub signature: usize,
    pub example: usize,
    pub demo: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Axis {
    pub name: String,
    pub default: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Family {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub default: String,
    pub selector: String,
    pub shaper: &'static str,
    pub lineage: usize,
    pub variants: Vec<Variant>,
    pub axes: Vec<Axis>,
}

impl Family {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn variant(&self, key: &str) -> Option<&Variant> {
        self.variants
            .iter()
            .find(|variant| variant.key == key || variant.aliases.iter().any(|a| a == key))
            .or_else(|| self.variants.iter().find(|v| v.key == self.default))
            .or_else(|| self.variants.first())
    }

    pub fn spatial(&self) -> bool {
        self.kind == "3d"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_read_like_words() {
        assert_eq!(title("bar"), "Bar");
        assert_eq!(title("arc_diagram"), "Arc diagram");
        assert_eq!(title("bar_3d"), "3D bar");
        assert_eq!(title("arc_diagram3d"), "3D arc diagram");
        assert_eq!(title("globe"), "Globe");
        assert_eq!(title("choropleth3d"), "3D choropleth");
    }

    #[test]
    fn params_take_their_purpose_and_kinds_from_the_rules() {
        let edges = Param::new("edges_i", Form::Integers, true);
        assert_eq!((edges.purpose, edges.form), (Purpose::Link, Form::Integers));
        let values = Param::new("values", Form::Integers, true);
        assert_eq!(
            (values.purpose, values.ty),
            (Purpose::Measure, "list[float]")
        );
        let labels = Param::new("labels", Form::Texts, false);
        assert_eq!(labels.kinds[0], Kind::Categorical);
        assert!(!Param::new("bins", Form::Integer, false).data());
    }
}
