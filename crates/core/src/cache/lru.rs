use std::{collections::HashMap, sync::Arc};

use super::Fingerprint;
use crate::activity;

pub trait Weigh {
    fn weight(&self) -> usize;
}

struct Entry<V> {
    value: Arc<V>,
    weight: usize,
    tick: u64,
}

pub struct Cache<V> {
    entries: HashMap<Fingerprint, Entry<V>>,
    budget: usize,
    used: usize,
    tick: u64,
    hits: u64,
    misses: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub entries: usize,
    pub used: usize,
    pub budget: usize,
    pub hits: u64,
    pub misses: u64,
}

impl<V: Weigh> Cache<V> {
    pub fn with_budget(budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            budget,
            used: 0,
            tick: 0,
            hits: 0,
            misses: 0,
        }
    }

    pub fn get(&mut self, key: Fingerprint) -> Option<Arc<V>> {
        self.tick += 1;
        match self.entries.get_mut(&key) {
            Some(entry) => {
                entry.tick = self.tick;
                self.hits += 1;
                activity::count(activity::CACHE_HITS);
                Some(Arc::clone(&entry.value))
            }
            None => {
                self.misses += 1;
                activity::count(activity::CACHE_MISSES);
                None
            }
        }
    }

    pub fn insert(&mut self, key: Fingerprint, value: V) -> Arc<V> {
        let value = Arc::new(value);
        let weight = value.weight();
        self.remove(key);
        self.tick += 1;
        if weight <= self.budget {
            self.used += weight;
            let entry = Entry {
                value: Arc::clone(&value),
                weight,
                tick: self.tick,
            };
            self.entries.insert(key, entry);
            self.evict();
        }
        value
    }

    pub fn get_or_insert_with<E>(
        &mut self,
        key: Fingerprint,
        load: impl FnOnce() -> Result<V, E>,
    ) -> Result<Arc<V>, E> {
        match self.get(key) {
            Some(value) => Ok(value),
            None => load().map(|value| self.insert(key, value)),
        }
    }

    pub fn remove(&mut self, key: Fingerprint) -> Option<Arc<V>> {
        self.entries.remove(&key).map(|entry| {
            self.used -= entry.weight;
            entry.value
        })
    }

    pub fn usage(&self) -> Usage {
        Usage {
            entries: self.entries.len(),
            used: self.used,
            budget: self.budget,
            hits: self.hits,
            misses: self.misses,
        }
    }

    fn evict(&mut self) {
        while self.used > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.tick)
                .map(|(k, _)| *k)
            else {
                return;
            };
            self.remove(oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Blob(usize);

    impl Weigh for Blob {
        fn weight(&self) -> usize {
            self.0
        }
    }

    fn key(n: u64) -> Fingerprint {
        Fingerprint(n)
    }

    #[test]
    fn evicts_the_least_recently_used_entry_over_budget() {
        let mut cache = Cache::with_budget(100);
        cache.insert(key(1), Blob(40));
        cache.insert(key(2), Blob(40));
        assert!(cache.get(key(1)).is_some());
        cache.insert(key(3), Blob(40));
        assert!(cache.get(key(2)).is_none());
        assert!(cache.get(key(1)).is_some() && cache.get(key(3)).is_some());
        assert_eq!(cache.usage().used, 80);
    }

    #[test]
    fn never_stores_values_larger_than_the_budget() {
        let mut cache = Cache::with_budget(10);
        let value = cache.insert(key(1), Blob(50));
        assert_eq!(value.0, 50);
        assert_eq!(cache.usage().entries, 0);
    }

    #[test]
    fn loads_once_then_serves_from_memory() {
        let mut cache = Cache::with_budget(100);
        let mut loads = 0;
        for _ in 0..3 {
            cache
                .get_or_insert_with(key(7), || {
                    loads += 1;
                    Ok::<_, ()>(Blob(5))
                })
                .unwrap();
        }
        assert_eq!(loads, 1);
        assert_eq!((cache.usage().hits, cache.usage().misses), (2, 1));
    }

    #[test]
    fn replacing_a_key_releases_its_old_weight() {
        let mut cache = Cache::with_budget(100);
        cache.insert(key(1), Blob(30));
        cache.insert(key(1), Blob(10));
        assert_eq!(cache.usage().used, 10);
    }
}
