use std::collections::BTreeSet;

use serde::Serialize;

use super::Catalog;

pub const JOINT: char = ':';

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Beyond {
    pub families: Vec<String>,
    pub variants: Vec<String>,
    pub methods: Vec<String>,
}

impl Beyond {
    pub fn is_empty(&self) -> bool {
        self.families.is_empty() && self.variants.is_empty() && self.methods.is_empty()
    }

    pub fn family(&self, id: &str) -> bool {
        self.families.iter().any(|known| known == id)
    }

    pub fn variant(&self, family: &str, key: &str) -> bool {
        self.family(family)
            || self
                .variants
                .iter()
                .any(|known| known.split_once(JOINT) == Some((family, key)))
    }

    pub fn method(&self, id: &str) -> bool {
        self.methods.iter().any(|known| known == id)
    }
}

impl Catalog {
    pub fn beyond(&self, base: &Catalog) -> Beyond {
        let methods: BTreeSet<&str> = base
            .methods
            .iter()
            .flat_map(|method| std::iter::once(&method.id).chain(&method.aliases))
            .map(String::as_str)
            .collect();
        let (families, variants) = self.families.iter().fold(
            (Vec::new(), Vec::new()),
            |(mut families, mut variants), family| {
                match base.find(&family.id) {
                    None => families.push(family.id.clone()),
                    Some(known) => variants.extend(
                        family
                            .variants
                            .iter()
                            .filter(|variant| {
                                !known.variants.iter().any(|kept| kept.key == variant.key)
                            })
                            .map(|variant| format!("{}{JOINT}{}", family.id, variant.key)),
                    ),
                }
                (families, variants)
            },
        );
        Beyond {
            families,
            variants,
            methods: self
                .methods
                .iter()
                .filter(|method| !methods.contains(method.id.as_str()))
                .map(|method| method.id.clone())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_engine_reaches_its_own_catalog() {
        let engine = Catalog::engine();
        assert!(engine.beyond(engine).is_empty());
    }

    #[test]
    fn lists_what_the_bundled_engine_cannot_draw() {
        let mut dump = Catalog::engine_dump();
        let (id, entry) = dump
            .families
            .iter()
            .next()
            .map(|(id, entry)| (id.clone(), entry.clone()))
            .unwrap();
        dump.families.insert(format!("{id}_next"), entry);
        let mut grown = Catalog::derive(&dump);
        let family = grown.families.iter_mut().find(|f| f.id == id).unwrap();
        let mut extra = family.variants[0].clone();
        extra.key = "tomorrow".into();
        family.variants.push(extra);
        let mut method = grown.methods[0].clone();
        method.id = "sparkle".into();
        method.aliases.clear();
        grown.methods.push(method);
        let beyond = grown.beyond(Catalog::engine());
        assert_eq!(beyond.families, vec![format!("{id}_next")]);
        assert_eq!(beyond.variants, vec![format!("{id}:tomorrow")]);
        assert_eq!(beyond.methods, vec!["sparkle".to_owned()]);
        assert!(beyond.variant(&format!("{id}_next"), "basic"));
        assert!(beyond.variant(&id, "tomorrow"));
        let kept = grown.find(&id).unwrap().variants[0].key.clone();
        assert!(!beyond.variant(&id, &kept));
        assert!(beyond.method("sparkle"));
    }
}
