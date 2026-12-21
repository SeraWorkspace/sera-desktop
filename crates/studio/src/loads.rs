use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

use sera_desktop_core::source::Watch;

#[derive(Default)]
pub struct Loads(Mutex<HashMap<String, Arc<Watch>>>);

impl Loads {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<Watch>>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, ticket: &str) -> Option<Arc<Watch>> {
        self.lock().get(ticket).cloned()
    }

    pub fn run<R>(
        &self,
        ticket: Option<String>,
        watch: Watch,
        work: impl FnOnce(&Watch) -> R,
    ) -> R {
        let watch = Arc::new(watch);
        if let Some(ticket) = &ticket {
            self.lock().insert(ticket.clone(), watch.clone());
        }
        let result = work(&watch);
        if let Some(ticket) = &ticket {
            self.lock().remove(ticket);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_a_load_only_while_it_runs() {
        let loads = Loads::default();
        let seen = loads.run(Some("a".into()), Watch::default(), |watch| {
            watch.begin(8);
            watch.advance(2).unwrap();
            loads.get("a").map(|w| w.progress())
        });
        assert_eq!(seen, Some((2, 8)));
        assert!(loads.get("a").is_none());
        assert!(loads.run(None, Watch::default(), |_| loads.lock().is_empty()));
    }
}
