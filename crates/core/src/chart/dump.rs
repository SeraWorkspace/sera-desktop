use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub type PerVariant<T> = BTreeMap<String, BTreeMap<String, T>>;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub key: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Axis {
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub keys: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub variants: Vec<Key>,
    #[serde(default)]
    pub axes: BTreeMap<String, Axis>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocParam {
    pub name: String,
    #[serde(default)]
    pub ty: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub fr: String,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub fr: String,
    #[serde(default)]
    pub params: Vec<DocParam>,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub key: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Regions {
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub regions: Vec<Region>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dump {
    pub version: String,
    #[serde(default)]
    pub families: BTreeMap<String, Entry>,
    #[serde(default)]
    pub demos: PerVariant<String>,
    #[serde(default)]
    pub required: PerVariant<Vec<String>>,
    #[serde(default)]
    pub docs: Vec<Doc>,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub signatures: BTreeMap<String, String>,
    #[serde(default)]
    pub regions: Regions,
}

impl Dump {
    pub fn parse(text: &str) -> serde_json::Result<Dump> {
        serde_json::from_str(text)
    }

    pub fn demo(&self, family: &str, variant: &str) -> Option<&str> {
        self.demos
            .get(family)
            .and_then(|variants| variants.get(variant))
            .map(String::as_str)
    }

    pub fn required(&self, family: &str, variant: &str) -> &[String] {
        self.required
            .get(family)
            .and_then(|variants| variants.get(variant))
            .map_or(&[], Vec::as_slice)
    }

    pub fn variants(&self) -> usize {
        self.families
            .values()
            .map(|entry| entry.variants.len())
            .sum()
    }
}
