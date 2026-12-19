use std::sync::{Arc, Mutex};

use serde_json::Value;

use sera_desktop_core::{Cache, Fingerprint, Weigh};

pub const BUDGET: usize = 64 << 20;

pub struct Shape(pub Value);

impl Weigh for Shape {
    fn weight(&self) -> usize {
        self.0.to_string().len()
    }
}

pub struct Shapes(Mutex<Cache<Shape>>);

impl Default for Shapes {
    fn default() -> Self {
        Self(Mutex::new(Cache::with_budget(BUDGET)))
    }
}

impl Shapes {
    pub fn get_or_insert_with<E>(
        &self,
        key: Fingerprint,
        make: impl FnOnce() -> Result<Value, E>,
    ) -> Result<Arc<Shape>, E> {
        let mut cache = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.get_or_insert_with(key, || make().map(Shape))
    }
}
