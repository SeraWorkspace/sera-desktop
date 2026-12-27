use std::time::Instant;

use serde::Serialize;

use super::{
    explain::{dependence, importance, residuals},
    folds, learners, Dependence, Design, Excluded, Fold, Importance, Input, Learner, Metric,
    Pipeline, Refusal, Residuals, Score, Task, Watch,
};
use crate::pool;

pub const FOLDS: usize = 5;
pub const SEED: u64 = 42;
const CANCELLED: &str = "training was cancelled";

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub seed: u64,
    pub folds: usize,
    pub learners: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: SEED,
            folds: FOLDS,
            learners: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub learner: String,
    pub title: String,
    pub scores: Vec<Score>,
    pub took: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lab {
    pub task: Task,
    pub target: String,
    pub classes: Vec<String>,
    pub split: &'static str,
    pub order: Option<String>,
    pub seed: u64,
    pub folds: usize,
    pub rows: usize,
    pub total: usize,
    pub sampled: bool,
    pub inputs: Vec<Input>,
    pub excluded: Vec<Excluded>,
    pub leaderboard: Vec<Entry>,
    pub best: String,
    pub importance: Vec<Importance>,
    pub residuals: Residuals,
    pub dependence: Vec<Dependence>,
}

struct Unit<'a> {
    learner: &'a Learner,
    fold: &'a Fold,
}

struct Trained {
    pipeline: Pipeline,
    predicted: Vec<Vec<f64>>,
    took: f64,
}

fn chosen(options: &Options) -> Vec<&'static Learner> {
    learners()
        .into_iter()
        .filter(|l| options.learners.is_empty() || options.learners.iter().any(|id| id == l.id()))
        .collect()
}

fn train(design: &Design, unit: &Unit, seed: u64, watch: &Watch) -> Option<Trained> {
    if watch.cancelled() {
        return None;
    }

    let started = Instant::now();
    let pipeline = Pipeline::fit(unit.learner, design, &unit.fold.train, seed);

    let predicted = unit
        .fold
        .test
        .iter()
        .map(|&r| pipeline.predict(design.row(r as usize)))
        .collect();

    watch.tick();

    Some(Trained {
        pipeline,
        predicted,
        took: started.elapsed().as_secs_f64() * 1000.0,
    })
}

fn entry(design: &Design, learner: &Learner, runs: &[(&Unit, &Trained)]) -> Entry {
    let scores = Metric::of(design.task)
        .into_iter()
        .map(|metric| {
            let folds = runs
                .iter()
                .map(|(unit, trained)| {
                    let y: Vec<f64> = unit
                        .fold
                        .test
                        .iter()
                        .map(|&r| design.y[r as usize])
                        .collect();
                    metric.score(&y, &trained.predicted)
                })
                .collect();

            Score::new(metric, folds)
        })
        .collect();

    Entry {
        learner: learner.id().into(),
        title: learner.title().into(),
        scores,
        took: runs.iter().map(|(_, t)| t.took).sum(),
    }
}

pub fn lab(design: &Design, options: &Options, watch: &Watch) -> Result<Lab, Refusal> {
    let cancelled = || Refusal(CANCELLED.into());
    let learners = chosen(options);

    if learners.is_empty() {
        return Err(Refusal("no model is selected: turn on at least one".into()));
    }

    let split = design.split();
    let made = folds(design.rows(), options.folds, options.seed, split);

    let units: Vec<Unit> = learners
        .iter()
        .flat_map(|learner| made.iter().map(move |fold| Unit { learner, fold }))
        .collect();

    watch.plan(units.len() + 2);

    let trained = pool::map(&units, |unit| train(design, unit, options.seed, watch));

    let trained: Vec<Trained> = trained
        .into_iter()
        .collect::<Option<_>>()
        .ok_or_else(cancelled)?;

    let primary = Metric::of(design.task)[0];

    let mut leaderboard: Vec<Entry> = learners
        .iter()
        .map(|learner| {
            let runs: Vec<(&Unit, &Trained)> = units
                .iter()
                .zip(&trained)
                .filter(|(unit, _)| unit.learner.id() == learner.id())
                .collect();

            entry(design, learner, &runs)
        })
        .collect();

    leaderboard.sort_by(|a, b| {
        primary
            .better(a.scores[0].mean, b.scores[0].mean)
            .then(a.learner.cmp(&b.learner))
    });

    let best = leaderboard[0].learner.clone();

    let runs: Vec<(&Unit, &Trained)> = units
        .iter()
        .zip(&trained)
        .filter(|(unit, _)| unit.learner.id() == best)
        .collect();

    if watch.cancelled() {
        return Err(cancelled());
    }

    let fitted: Vec<_> = runs.iter().map(|(u, t)| (u.fold, &t.pipeline)).collect();
    let ranked = importance(design, primary, &fitted, options.seed);
    watch.tick();

    let mut predicted: Vec<(u32, Vec<f64>)> = runs
        .iter()
        .flat_map(|(unit, trained)| {
            unit.fold
                .test
                .iter()
                .copied()
                .zip(trained.predicted.clone())
        })
        .collect();

    predicted.sort_by_key(|(row, _)| *row);

    if watch.cancelled() {
        return Err(cancelled());
    }

    let learner = super::find(&best).ok_or_else(cancelled)?;
    let all: Vec<u32> = (0..design.rows() as u32).collect();
    let whole = Pipeline::fit(learner, design, &all, options.seed);
    let curves = dependence(design, &whole, &ranked);
    watch.tick();

    Ok(Lab {
        task: design.task,
        target: design.target.clone(),
        classes: design.classes.clone(),
        split: split.id(),
        order: design.order.clone(),
        seed: options.seed,
        folds: made.len(),
        rows: design.rows(),
        total: design.total,
        sampled: design.sampled(),
        inputs: design.inputs.clone(),
        excluded: design.excluded.clone(),
        leaderboard,
        best,
        importance: ranked,
        residuals: residuals(design, &predicted),
        dependence: curves,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::table;

    fn houses() -> crate::store::Table {
        table(
            &["area", "rooms", "district", "noise", "price"],
            (0..240).map(|i| {
                let area = 40 + (i * 37) % 160;
                let rooms = 1 + (i * 13) % 6;
                let district = ["centre", "harbour", "hills"][(i * 7) % 3];
                let bonus = if district == "centre" { 80 } else { 0 };
                let noise = (i * 53) % 29;
                let price = area * 3 + rooms * 10 + bonus + noise % 5;

                vec![
                    area.to_string(),
                    rooms.to_string(),
                    district.into(),
                    noise.to_string(),
                    price.to_string(),
                ]
            }),
        )
    }

    #[test]
    fn ranks_models_explains_the_best_and_repeats_itself() {
        let data = houses();
        let design = Design::new(&data, "price", None).unwrap();
        let watch = Watch::default();
        let found = lab(&design, &Options::default(), &watch).unwrap();

        assert_eq!(found.leaderboard.len(), 5);
        assert_eq!(found.leaderboard.last().unwrap().learner, "baseline");
        assert!(found.leaderboard[0].scores[0].mean > 0.9);
        assert_eq!(found.importance[0].input, "area");
        assert_eq!(found.residuals.rows.len(), 240);
        assert_eq!(found.dependence[0].input, "area");

        let curve = &found.dependence[0].average;

        assert!(curve.last() > curve.first());
        assert_eq!(watch.progress(), (27, 27));

        let again = lab(&design, &Options::default(), &Watch::default()).unwrap();

        let timeless = |mut lab: Lab| {
            lab.leaderboard.iter_mut().for_each(|e| e.took = 0.0);
            lab
        };

        assert_eq!(timeless(found), timeless(again));
    }

    #[test]
    fn a_cancelled_watch_stops_the_run() {
        let data = houses();
        let design = Design::new(&data, "price", None).unwrap();
        let watch = Watch::default();
        watch.cancel();

        assert_eq!(
            lab(&design, &Options::default(), &watch),
            Err(Refusal(CANCELLED.into()))
        );

        let picked = Options {
            learners: vec!["baseline".into(), "linear".into()],
            ..Options::default()
        };

        let two = lab(&design, &picked, &Watch::default()).unwrap();

        assert_eq!(two.leaderboard[0].learner, "linear");

        let none = Options {
            learners: vec!["nope".into()],
            ..Options::default()
        };

        assert!(lab(&design, &none, &Watch::default()).is_err());
    }
}
