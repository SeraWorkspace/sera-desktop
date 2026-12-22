use std::sync::{Arc, Mutex, MutexGuard};

use super::{Output, Script};
use crate::{
    cache::{Cache, Fingerprint, Usage, Weigh},
    plugin,
    store::Table,
};

pub const DEFAULT_MEMO_BUDGET: usize = 512 << 20;

pub struct Done {
    pub table: Arc<Table>,
    pub outputs: Vec<Output>,
    pub logs: Vec<String>,
}

impl Weigh for Done {
    fn weight(&self) -> usize {
        self.outputs
            .iter()
            .filter(|output| !Arc::ptr_eq(&output.table, &self.table))
            .map(|output| output.table.bytes())
            .sum::<usize>()
            + self.table.bytes()
            + self.logs.iter().map(String::len).sum::<usize>()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Seed(pub Fingerprint);

impl Seed {
    pub fn of(source: Fingerprint) -> Self {
        let library: Vec<_> = plugin::installed().iter().map(|p| &p.code).collect();
        Self(source.combine(Fingerprint::of(&library)))
    }

    pub fn keys<'a>(
        self,
        scripts: &'a [Script],
        others: &'a [(String, Fingerprint)],
    ) -> impl Iterator<Item = (usize, Fingerprint)> + 'a {
        scripts
            .iter()
            .enumerate()
            .filter(|(_, script)| script.enabled)
            .scan(self.0, move |key, (index, script)| {
                *key = others
                    .iter()
                    .filter(|(name, _)| script.code.contains(name.as_str()))
                    .fold(key.combine(Fingerprint::of(&script.code)), |key, other| {
                        key.combine(Fingerprint::of(other))
                    });
                Some((index, *key))
            })
    }
}

pub struct Memo(Mutex<Cache<Done>>);

impl Default for Memo {
    fn default() -> Self {
        Self::with_budget(DEFAULT_MEMO_BUDGET)
    }
}

impl Memo {
    pub fn with_budget(budget: usize) -> Self {
        Self(Mutex::new(Cache::with_budget(budget)))
    }

    fn cache(&self) -> MutexGuard<'_, Cache<Done>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, key: Fingerprint) -> Option<Arc<Done>> {
        self.cache().get(key)
    }

    pub fn keep(&self, key: Fingerprint, done: Done) {
        self.cache().insert(key, done);
    }

    pub fn usage(&self) -> Usage {
        self.cache().usage()
    }

    pub fn forget(
        &self,
        seed: Seed,
        scripts: &[Script],
        others: &[(String, Fingerprint)],
    ) -> usize {
        let mut cache = self.cache();
        seed.keys(scripts, others)
            .filter(|(_, key)| cache.remove(*key).is_some())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        script::{run_memo, Limits},
        store::TableBuilder,
    };

    fn table() -> Table {
        let mut builder = TableBuilder::new(["city", "sales"]);
        [["paris", "3"], ["lyon", "8"], ["nice", "5"]]
            .iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn script(code: &str) -> Script {
        Script {
            name: code.into(),
            code: code.into(),
            enabled: true,
        }
    }

    fn rows(outcome: &super::super::Outcome) -> usize {
        outcome.table.as_ref().unwrap().shape().0
    }

    #[test]
    fn reuses_unchanged_steps_and_reruns_from_the_first_change() {
        let memo = Memo::default();
        let seed = Seed(Fingerprint::of("sales.csv"));
        let run = |scripts: &[Script], seed: Seed| {
            run_memo(
                &table(),
                scripts,
                Limits::default(),
                Vec::new(),
                &memo,
                seed,
                &[],
            )
        };
        let first = [
            script("table.keep_where(\"sales\", \">\", 4);"),
            script("print(\"kept\"); table.save(\"big.csv\");"),
        ];
        let cold = run(&first, seed);
        assert!(cold.hits.is_empty());
        assert_eq!(rows(&cold), 2);
        let warm = run(&first, seed);
        assert_eq!(warm.hits, vec![0, 1]);
        assert_eq!(rows(&warm), 2);
        assert_eq!(warm.outputs[0].name, "big.csv");
        assert_eq!(warm.logs[0].text, "kept");
        let edited = [first[0].clone(), script("table.head(1);")];
        assert_eq!(run(&edited, seed).hits, vec![0]);
        assert!(run(&first, Seed(Fingerprint::of("other.csv")))
            .hits
            .is_empty());
        assert_eq!(memo.forget(seed, &first, &[]), 2);
        assert!(run(&first, seed).hits.is_empty());
    }

    #[test]
    fn failed_steps_and_the_ones_after_them_are_not_kept() {
        let memo = Memo::default();
        let seed = Seed(Fingerprint::of("sales.csv"));
        let scripts = [script("throw \"bad\";"), script("table.head(1);")];
        let run = || {
            run_memo(
                &table(),
                &scripts,
                Limits::default(),
                Vec::new(),
                &memo,
                seed,
                &[],
            )
        };
        assert_eq!(run().faults.len(), 1);
        assert!(run().hits.is_empty());
        assert_eq!(memo.usage().entries, 0);
    }

    #[test]
    fn a_step_reading_another_dataset_follows_its_changes() {
        let scripts = [script("table.join(\"costs.csv\", \"city\");")];
        let before = [("costs.csv".to_owned(), Fingerprint(1))];
        let after = [("costs.csv".to_owned(), Fingerprint(2))];
        let unrelated = [("other.csv".to_owned(), Fingerprint(3))];
        let seed = Seed(Fingerprint::of("sales.csv"));
        let key = |others: &[(String, Fingerprint)]| seed.keys(&scripts, others).last();
        assert_ne!(key(&before), key(&after));
        assert_eq!(key(&[]), key(&unrelated));
    }
}
