use serde::Serialize;

use super::{
    folds::Seed,
    metric::{pick, Metric},
    Design, Encoding, Fold, Pipeline, Task,
};
use crate::{clean::quantile, pool};

const CHECKED: usize = 400;
const POINTS: usize = 2_000;
const GRID: usize = 10;
const SAMPLE: usize = 200;
const CURVES: usize = 3;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Importance {
    pub input: String,
    pub drop: f64,
    pub spread: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Residuals {
    pub predicted: Vec<f64>,
    pub actual: Vec<f64>,
    pub residual: Vec<f64>,
    pub rows: Vec<u32>,
    pub confusion: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Dependence {
    pub input: String,
    pub grid: Vec<f64>,
    pub average: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

pub fn spaced<T: Clone>(items: &[T], limit: usize) -> Vec<T> {
    let step = items.len().div_ceil(limit.max(1)).max(1);
    items.iter().step_by(step).cloned().collect()
}

fn signed(metric: &Metric, base: f64, broken: f64) -> f64 {
    match metric.higher() {
        true => base - broken,
        false => broken - base,
    }
}

fn shuffled(design: &Design, rows: &[u32], lanes: &std::ops::Range<usize>, seed: u64) -> Vec<f64> {
    let mut donors = rows.to_vec();
    Seed::new(seed).shuffle(&mut donors);

    rows.iter()
        .zip(&donors)
        .flat_map(|(&row, &donor)| {
            let mut raw = design.row(row as usize).to_vec();
            let given = design.row(donor as usize);

            lanes.clone().for_each(|lane| raw[lane] = given[lane]);
            raw
        })
        .collect()
}

pub fn importance(
    design: &Design,
    metric: &Metric,
    fitted: &[(&Fold, &Pipeline)],
    seed: u64,
) -> Vec<Importance> {
    let checks: Vec<(Vec<u32>, f64, &Pipeline)> = fitted
        .iter()
        .map(|(fold, pipeline)| {
            let rows = spaced(&fold.test, CHECKED);
            let y: Vec<f64> = rows.iter().map(|&r| design.y[r as usize]).collect();

            let predicted: Vec<Vec<f64>> = rows
                .iter()
                .map(|&r| pipeline.predict(design.row(r as usize)))
                .collect();

            let base = metric.score(&y, &predicted);

            (rows, base, *pipeline)
        })
        .collect();

    let mut found = pool::map(&design.inputs, |input| {
        let drops: Vec<f64> = checks
            .iter()
            .enumerate()
            .map(|(i, (rows, base, pipeline))| {
                let raw = shuffled(design, rows, &input.features, seed.wrapping_add(i as u64));
                let y: Vec<f64> = rows.iter().map(|&r| design.y[r as usize]).collect();

                let predicted: Vec<Vec<f64>> = raw
                    .chunks(design.width)
                    .map(|row| pipeline.predict(row))
                    .collect();

                signed(metric, *base, metric.score(&y, &predicted))
            })
            .collect();

        let n = drops.len().max(1) as f64;
        let drop = drops.iter().sum::<f64>() / n;
        let spread = (drops.iter().map(|d| (d - drop).powi(2)).sum::<f64>() / n).sqrt();

        Importance {
            input: input.name.clone(),
            drop,
            spread,
        }
    });

    found.sort_by(|a, b| b.drop.total_cmp(&a.drop).then(a.input.cmp(&b.input)));
    found
}

pub fn residuals(design: &Design, predicted: &[(u32, Vec<f64>)]) -> Residuals {
    let classes = design.classes.len();
    let mut confusion = vec![vec![0; classes]; classes];

    predicted.iter().for_each(|(row, p)| {
        if design.task == Task::Classification {
            confusion[design.y[*row as usize] as usize][pick(p)] += 1;
        }
    });

    let shown = spaced(predicted, POINTS);
    let mut out = Residuals {
        confusion,
        ..Residuals::default()
    };

    shown.iter().for_each(|(row, p)| {
        let actual = design.y[*row as usize];

        let guess = match design.task {
            Task::Regression => p[0],
            Task::Classification => p[actual as usize],
        };

        let residual = match design.task {
            Task::Regression => actual - guess,
            Task::Classification => 1.0 - guess,
        };

        out.predicted.push(guess);
        out.actual.push(actual);
        out.residual.push(residual);
        out.rows.push(design.source[*row as usize]);
    });

    out
}

fn focus(design: &Design) -> Option<usize> {
    match (design.task, design.classes.len()) {
        (Task::Regression, _) => None,
        (Task::Classification, 2) => Some(1),
        (Task::Classification, _) => {
            let mut counts = vec![0usize; design.classes.len()];
            design.y.iter().for_each(|c| counts[*c as usize] += 1);

            (0..counts.len()).max_by(|a, b| counts[*a].cmp(&counts[*b]).then(b.cmp(a)))
        }
    }
}

pub fn dependence(
    design: &Design,
    pipeline: &Pipeline,
    importance: &[Importance],
) -> Vec<Dependence> {
    let class = focus(design);
    let output = class.unwrap_or(0);
    let all: Vec<u32> = (0..design.rows() as u32).collect();
    let sample = spaced(&all, SAMPLE);

    let numbers = importance.iter().filter_map(|i| {
        design
            .inputs
            .iter()
            .find(|input| input.name == i.input && input.encoding == Encoding::Number)
    });

    let picked: Vec<_> = numbers.take(CURVES).collect();

    pool::map(&picked, |input| {
        let lane = input.features.start;

        let mut values: Vec<f64> = (0..design.rows())
            .map(|r| design.row(r)[lane])
            .filter(|v| v.is_finite())
            .collect();

        values.sort_by(f64::total_cmp);

        let mut grid: Vec<f64> = (0..GRID)
            .filter_map(|i| quantile(&values, 0.05 + 0.9 * i as f64 / (GRID - 1) as f64))
            .collect();

        grid.dedup();

        let average = grid
            .iter()
            .map(|value| {
                let total: f64 = sample
                    .iter()
                    .map(|&r| {
                        let mut raw = design.row(r as usize).to_vec();
                        raw[lane] = *value;
                        pipeline.predict(&raw)[output]
                    })
                    .sum();

                total / sample.len().max(1) as f64
            })
            .collect();

        Dependence {
            input: input.name.clone(),
            grid,
            average,
            class: class.map(|c| design.classes[c].clone()),
        }
    })
}
