use std::{collections::HashMap, hash::BuildHasherDefault, sync::Arc};

use crate::cache::Fnv;

#[derive(Clone, Debug, Default)]
pub struct Dictionary {
    values: Vec<Arc<str>>,
    index: HashMap<Arc<str>, u32, BuildHasherDefault<Fnv>>,
}

impl Dictionary {
    pub fn intern(&mut self, value: &str) -> u32 {
        if let Some(code) = self.index.get(value) {
            return *code;
        }
        let code = self.values.len() as u32;
        let shared: Arc<str> = Arc::from(value);
        self.values.push(Arc::clone(&shared));
        self.index.insert(shared, code);
        code
    }

    pub fn get(&self, code: u32) -> Option<&str> {
        self.values.get(code as usize).map(AsRef::as_ref)
    }

    pub fn code(&self, value: &str) -> Option<u32> {
        self.index.get(value).copied()
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn values(&self) -> impl Iterator<Item = &str> + Clone {
        self.values.iter().map(AsRef::as_ref)
    }

    pub fn bytes(&self) -> usize {
        self.values.iter().map(|v| v.len() + 16).sum::<usize>() * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_each_distinct_value_once() {
        let mut dictionary = Dictionary::default();
        let codes: Vec<_> = ["north", "south", "north", "east", "south"]
            .iter()
            .map(|v| dictionary.intern(v))
            .collect();
        assert_eq!(codes, vec![0, 1, 0, 2, 1]);
        assert_eq!(dictionary.len(), 3);
        assert_eq!(dictionary.get(2), Some("east"));
        assert_eq!(dictionary.code("south"), Some(1));
        assert_eq!(dictionary.code("west"), None);
    }
}
