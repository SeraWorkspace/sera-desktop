use super::{Estimator, Fitted, Learner, Task, Train};

const PENALTY: f64 = 1.0;
const STEPS: usize = 300;
const RATE: f64 = 0.5;

pub struct Linear {
    weights: Vec<Vec<f64>>,
    intercepts: Vec<f64>,
    softmax: bool,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

pub fn softmax(scores: &mut [f64]) {
    let top = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    scores.iter_mut().for_each(|s| *s = (*s - top).exp());

    let total: f64 = scores.iter().sum();
    scores.iter_mut().for_each(|s| *s /= total);
}

pub fn solve(mut a: Vec<f64>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();

    for column in 0..n {
        let pivot = (column..n)
            .max_by(|i, j| a[i * n + column].abs().total_cmp(&a[j * n + column].abs()))
            .unwrap_or(column);

        if a[pivot * n + column].abs() < 1e-12 {
            continue;
        }

        if pivot != column {
            (0..n).for_each(|k| a.swap(pivot * n + k, column * n + k));
            b.swap(pivot, column);
        }

        for row in column + 1..n {
            let factor = a[row * n + column] / a[column * n + column];

            (column..n).for_each(|k| a[row * n + k] -= factor * a[column * n + k]);
            b[row] -= factor * b[column];
        }
    }

    let mut x = vec![0.0; n];

    for row in (0..n).rev() {
        let known: f64 = (row + 1..n).map(|k| a[row * n + k] * x[k]).sum();
        let diagonal = a[row * n + row];

        x[row] = match diagonal.abs() < 1e-12 {
            true => 0.0,
            false => (b[row] - known) / diagonal,
        };
    }

    x
}

impl Linear {
    fn ridge(train: &Train) -> Self {
        let (n, width) = (train.rows(), train.width);
        let centre = train.y.iter().sum::<f64>() / n as f64;
        let mut gram = vec![0.0; width * width];
        let mut moment = vec![0.0; width];

        (0..n).for_each(|r| {
            let row = train.row(r);
            let answer = train.y[r] - centre;

            (0..width).for_each(|i| {
                moment[i] += row[i] * answer;
                (0..width).for_each(|j| gram[i * width + j] += row[i] * row[j]);
            });
        });

        (0..width).for_each(|i| gram[i * width + i] += PENALTY);

        Self {
            weights: vec![solve(gram, moment)],
            intercepts: vec![centre],
            softmax: false,
        }
    }

    fn logistic(train: &Train) -> Self {
        let (n, width, classes) = (train.rows(), train.width, train.outputs);
        let mut weights = vec![vec![0.0; width]; classes];
        let mut intercepts = vec![0.0; classes];
        let shrink = PENALTY / n as f64;

        for _ in 0..STEPS {
            let mut slopes = vec![vec![0.0; width]; classes];
            let mut offsets = vec![0.0; classes];

            (0..n).for_each(|r| {
                let row = train.row(r);

                let mut scores: Vec<f64> = weights
                    .iter()
                    .zip(&intercepts)
                    .map(|(w, b)| dot(w, row) + b)
                    .collect();

                softmax(&mut scores);

                scores.iter().enumerate().for_each(|(class, p)| {
                    let error = p - (train.y[r] as usize == class) as u8 as f64;
                    offsets[class] += error;

                    slopes[class]
                        .iter_mut()
                        .zip(row)
                        .for_each(|(s, v)| *s += error * v);
                });
            });

            weights.iter_mut().zip(&slopes).for_each(|(w, s)| {
                w.iter_mut()
                    .zip(s)
                    .for_each(|(w, s)| *w -= RATE * (s / n as f64 + shrink * *w));
            });

            intercepts
                .iter_mut()
                .zip(&offsets)
                .for_each(|(b, o)| *b -= RATE * o / n as f64);
        }

        Self {
            weights,
            intercepts,
            softmax: true,
        }
    }
}

impl Fitted for Linear {
    fn predict(&self, row: &[f64]) -> Vec<f64> {
        let mut scores: Vec<f64> = self
            .weights
            .iter()
            .zip(&self.intercepts)
            .map(|(w, b)| dot(w, row) + b)
            .collect();

        if self.softmax {
            softmax(&mut scores);
        }

        scores
    }
}

fn fit(train: &Train) -> Box<dyn Fitted> {
    Box::new(match train.task {
        Task::Regression => Linear::ridge(train),
        Task::Classification => Linear::logistic(train),
    })
}

inventory::submit! {
    Learner(
        "linear",
        "Linear",
        fit,
        Estimator(
            "sklearn.linear_model",
            "Ridge(alpha=1.0)",
            "LogisticRegression(max_iter=1000)",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_a_small_system() {
        let x = solve(vec![2.0, 1.0, 1.0, 3.0], vec![3.0, 5.0]);

        assert!((x[0] - 0.8).abs() < 1e-12);
        assert!((x[1] - 1.4).abs() < 1e-12);
    }

    #[test]
    fn ridge_recovers_a_line_and_logistic_splits_two_groups() {
        let x: Vec<f64> = (0..40).map(|i| (i as f64 - 19.5) / 10.0).collect();
        let line: Vec<f64> = x.iter().map(|v| 3.0 * v + 5.0).collect();
        let sides: Vec<f64> = x.iter().map(|v| (*v > 0.0) as u8 as f64).collect();

        let mut train = Train {
            x: &x,
            y: &line,
            width: 1,
            task: Task::Regression,
            outputs: 1,
            seed: 1,
        };

        let ridge = fit(&train).predict(&[1.0]);

        assert!((ridge[0] - 8.0).abs() < 0.1, "{ridge:?}");

        train.y = &sides;
        train.task = Task::Classification;
        train.outputs = 2;

        let split = fit(&train);

        assert!(split.predict(&[1.5])[1] > 0.9);
        assert!(split.predict(&[-1.5])[0] > 0.9);
    }
}
