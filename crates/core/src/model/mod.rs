mod baseline;
mod design;
mod explain;
mod folds;
mod forest;
mod lab;
mod linear;
mod metric;
mod neighbours;
mod prep;
mod python;
mod tree;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub use design::{Design, Encoding, Excluded, Input, Refusal, Task, LIMIT};
pub use explain::{Dependence, Importance, Residuals};
pub use folds::{folds, Fold, Seed, Split};
pub use lab::{lab, Entry, Lab, Options, FOLDS, SEED};
pub use metric::{Metric, Score};
pub use prep::Prep;
pub use python::python;

pub struct Train<'a> {
    pub x: &'a [f64],
    pub y: &'a [f64],
    pub width: usize,
    pub task: Task,
    pub outputs: usize,
    pub seed: u64,
}

impl Train<'_> {
    pub fn rows(&self) -> usize {
        self.y.len()
    }

    pub fn row(&self, row: usize) -> &[f64] {
        &self.x[row * self.width..(row + 1) * self.width]
    }

    pub fn answer(&self, row: usize) -> Vec<f64> {
        match self.task {
            Task::Regression => vec![self.y[row]],
            Task::Classification => (0..self.outputs)
                .map(|class| {
                    if self.y[row] as usize == class {
                        1.0
                    } else {
                        0.0
                    }
                })
                .collect(),
        }
    }
}

pub trait Fitted: Send + Sync {
    fn predict(&self, row: &[f64]) -> Vec<f64>;
}

pub struct Estimator(pub &'static str, pub &'static str, pub &'static str);

impl Estimator {
    pub fn module(&self) -> &'static str {
        self.0
    }

    pub fn call(&self, task: Task, seed: u64) -> String {
        let template = match task {
            Task::Regression => self.1,
            Task::Classification => self.2,
        };

        template.replace("{seed}", &seed.to_string())
    }
}

pub struct Learner(
    pub &'static str,
    pub &'static str,
    pub fn(&Train) -> Box<dyn Fitted>,
    pub Estimator,
);

inventory::collect!(Learner);

impl Learner {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn fit(&self, train: &Train) -> Box<dyn Fitted> {
        (self.2)(train)
    }

    pub fn estimator(&self) -> &Estimator {
        &self.3
    }
}

pub fn learners() -> Vec<&'static Learner> {
    let mut all: Vec<&'static Learner> = inventory::iter::<Learner>.into_iter().collect();
    all.sort_by_key(|learner| learner.id());
    all
}

pub fn find(id: &str) -> Option<&'static Learner> {
    learners().into_iter().find(|learner| learner.id() == id)
}

pub struct Pipeline {
    pub prep: Prep,
    pub model: Box<dyn Fitted>,
}

impl Pipeline {
    pub fn fit(learner: &Learner, design: &Design, rows: &[u32], seed: u64) -> Self {
        let prep = Prep::fit(design, rows);
        let x = prep.matrix(design, rows);
        let y: Vec<f64> = rows.iter().map(|&r| design.y[r as usize]).collect();

        let train = Train {
            x: &x,
            y: &y,
            width: design.width,
            task: design.task,
            outputs: design.outputs(),
            seed,
        };

        Self {
            model: learner.fit(&train),
            prep,
        }
    }

    pub fn predict(&self, raw: &[f64]) -> Vec<f64> {
        let mut row = Vec::with_capacity(raw.len());
        self.prep.apply(raw, &mut row);
        self.model.predict(&row)
    }
}

#[derive(Default)]
pub struct Watch {
    cancelled: AtomicBool,
    done: AtomicUsize,
    total: AtomicUsize,
}

impl Watch {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn progress(&self) -> (usize, usize) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    fn plan(&self, steps: usize) {
        self.total.fetch_add(steps, Ordering::Relaxed);
    }

    fn tick(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::store::{Table, TableBuilder};

    pub(crate) fn table(names: &[&str], rows: impl Iterator<Item = Vec<String>>) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.for_each(|row| builder.push_row(row));
        builder.finish()
    }

    #[test]
    fn every_learner_is_listed_once_with_a_python_estimator() {
        let ids: Vec<_> = learners().iter().map(|l| l.id()).collect();

        assert_eq!(ids, ["baseline", "forest", "linear", "neighbours", "tree"]);

        assert!(learners().iter().all(|l| {
            !l.title().is_empty()
                && l.estimator().module().starts_with("sklearn.")
                && l.estimator().call(Task::Regression, 1).contains('(')
        }));

        assert!(find("forest").is_some());
        assert!(find("nope").is_none());
    }

    #[test]
    fn a_watch_counts_and_cancels() {
        let watch = Watch::default();
        watch.plan(3);
        watch.tick();

        assert_eq!(watch.progress(), (1, 3));
        assert!(!watch.cancelled());

        watch.cancel();

        assert!(watch.cancelled());
    }
}
