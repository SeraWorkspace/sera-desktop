use serde::Serialize;

use super::Task;

const TINY: f64 = 1e-15;

pub struct Metric(
    pub u8,
    pub &'static str,
    pub &'static str,
    pub Task,
    pub bool,
    pub fn(&[f64], &[Vec<f64>]) -> f64,
);

inventory::collect!(Metric);

impl Metric {
    pub fn id(&self) -> &'static str {
        self.1
    }

    pub fn title(&self) -> &'static str {
        self.2
    }

    pub fn higher(&self) -> bool {
        self.4
    }

    pub fn score(&self, y: &[f64], predicted: &[Vec<f64>]) -> f64 {
        (self.5)(y, predicted)
    }

    pub fn of(task: Task) -> Vec<&'static Metric> {
        let mut found: Vec<&'static Metric> = inventory::iter::<Metric>
            .into_iter()
            .filter(|metric| metric.3 == task)
            .collect();

        found.sort_by_key(|metric| metric.0);
        found
    }

    pub fn better(&self, a: f64, b: f64) -> std::cmp::Ordering {
        match self.higher() {
            true => b.total_cmp(&a),
            false => a.total_cmp(&b),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Score {
    pub metric: String,
    pub title: String,
    pub mean: f64,
    pub spread: f64,
    pub folds: Vec<f64>,
}

impl Score {
    pub fn new(metric: &Metric, folds: Vec<f64>) -> Self {
        let n = folds.len().max(1) as f64;
        let mean = folds.iter().sum::<f64>() / n;
        let spread = (folds.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();

        Self {
            metric: metric.id().into(),
            title: metric.title().into(),
            mean,
            spread,
            folds,
        }
    }
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    sum / n.max(1) as f64
}

fn errors<'a>(y: &'a [f64], predicted: &'a [Vec<f64>]) -> impl Iterator<Item = f64> + 'a {
    y.iter().zip(predicted).map(|(y, p)| y - p[0])
}

fn r2(y: &[f64], predicted: &[Vec<f64>]) -> f64 {
    let centre = mean(y.iter().copied());
    let total: f64 = y.iter().map(|v| (v - centre).powi(2)).sum();
    let left: f64 = errors(y, predicted).map(|e| e * e).sum();

    match total > 0.0 {
        true => 1.0 - left / total,
        false => 0.0,
    }
}

fn rmse(y: &[f64], predicted: &[Vec<f64>]) -> f64 {
    mean(errors(y, predicted).map(|e| e * e)).sqrt()
}

fn mae(y: &[f64], predicted: &[Vec<f64>]) -> f64 {
    mean(errors(y, predicted).map(f64::abs))
}

pub fn pick(probabilities: &[f64]) -> usize {
    probabilities
        .iter()
        .enumerate()
        .fold((0, f64::NEG_INFINITY), |best, (i, p)| match *p > best.1 {
            true => (i, *p),
            false => best,
        })
        .0
}

fn accuracy(y: &[f64], predicted: &[Vec<f64>]) -> f64 {
    mean(
        y.iter()
            .zip(predicted)
            .map(|(y, p)| (pick(p) == *y as usize) as u8 as f64),
    )
}

fn f1(y: &[f64], predicted: &[Vec<f64>]) -> f64 {
    let classes = predicted.first().map_or(0, Vec::len);
    let mut counts = vec![(0.0, 0.0, 0.0); classes];

    y.iter().zip(predicted).for_each(|(y, p)| {
        let (truth, guess) = (*y as usize, pick(p));

        match truth == guess {
            true => counts[truth].0 += 1.0,
            false => {
                counts[guess].1 += 1.0;
                counts[truth].2 += 1.0;
            }
        }
    });

    mean(
        counts
            .iter()
            .map(|(hit, wrong, missed)| match hit + wrong + missed > 0.0 {
                true => 2.0 * hit / (2.0 * hit + wrong + missed),
                false => 0.0,
            }),
    )
}

fn log_loss(y: &[f64], predicted: &[Vec<f64>]) -> f64 {
    mean(
        y.iter()
            .zip(predicted)
            .map(|(y, p)| -p[*y as usize].clamp(TINY, 1.0).ln()),
    )
}

inventory::submit! { Metric(0, "r2", "R²", Task::Regression, true, r2) }
inventory::submit! { Metric(1, "rmse", "RMSE", Task::Regression, false, rmse) }
inventory::submit! { Metric(2, "mae", "MAE", Task::Regression, false, mae) }
inventory::submit! { Metric(0, "accuracy", "Accuracy", Task::Classification, true, accuracy) }
inventory::submit! { Metric(1, "f1", "Macro F1", Task::Classification, true, f1) }
inventory::submit! { Metric(2, "log_loss", "Log loss", Task::Classification, false, log_loss) }

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: &str) -> &'static Metric {
        inventory::iter::<Metric>
            .into_iter()
            .find(|m| m.id() == id)
            .unwrap()
    }

    #[test]
    fn regression_metrics_match_hand_computed_values() {
        let y = [1.0, 2.0, 3.0, 4.0];
        let predicted: Vec<Vec<f64>> = [1.0, 2.0, 3.0, 6.0].iter().map(|v| vec![*v]).collect();

        assert_eq!(found("mae").score(&y, &predicted), 0.5);
        assert_eq!(found("rmse").score(&y, &predicted), 1.0);
        assert!((found("r2").score(&y, &predicted) - 0.2).abs() < 1e-12);

        let ids: Vec<_> = Metric::of(Task::Regression)
            .iter()
            .map(|m| m.id())
            .collect();

        assert_eq!(ids, ["r2", "rmse", "mae"]);
    }

    #[test]
    fn classification_metrics_read_probabilities() {
        let y = [0.0, 1.0, 1.0, 0.0];

        let predicted = vec![
            vec![0.9, 0.1],
            vec![0.2, 0.8],
            vec![0.6, 0.4],
            vec![0.7, 0.3],
        ];

        assert_eq!(found("accuracy").score(&y, &predicted), 0.75);
        assert!((found("f1").score(&y, &predicted) - (0.8 + 2.0 / 3.0) / 2.0).abs() < 1e-12);
        assert!(found("log_loss").score(&y, &predicted) > 0.0);
        assert_eq!(found("rmse").better(1.0, 2.0), std::cmp::Ordering::Less);
        assert_eq!(found("r2").better(1.0, 2.0), std::cmp::Ordering::Greater);

        let score = Score::new(found("accuracy"), vec![0.5, 1.0]);

        assert_eq!((score.mean, score.spread), (0.75, 0.25));
    }
}
