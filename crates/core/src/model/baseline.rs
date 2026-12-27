use super::{Estimator, Fitted, Learner, Train};

pub struct Constant(pub Vec<f64>);

impl Constant {
    pub fn mean(train: &Train, rows: impl Iterator<Item = usize>) -> Self {
        let width = train.answer(0).len();
        let mut sums = vec![0.0; width];
        let mut n = 0.0;

        rows.for_each(|r| {
            sums.iter_mut()
                .zip(train.answer(r))
                .for_each(|(sum, v)| *sum += v);

            n += 1.0;
        });

        Self(sums.into_iter().map(|s| s / f64::max(n, 1.0)).collect())
    }
}

impl Fitted for Constant {
    fn predict(&self, _: &[f64]) -> Vec<f64> {
        self.0.clone()
    }
}

fn fit(train: &Train) -> Box<dyn Fitted> {
    Box::new(Constant::mean(train, 0..train.rows()))
}

inventory::submit! {
    Learner(
        "baseline",
        "Baseline",
        fit,
        Estimator(
            "sklearn.dummy",
            "DummyRegressor(strategy=\"mean\")",
            "DummyClassifier(strategy=\"prior\")",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Task;

    #[test]
    fn predicts_the_mean_or_the_class_shares() {
        let y = [0.0, 1.0, 1.0, 1.0];
        let x = [0.0; 4];

        let mut train = Train {
            x: &x,
            y: &y,
            width: 1,
            task: Task::Classification,
            outputs: 2,
            seed: 1,
        };

        assert_eq!(fit(&train).predict(&[9.0]), [0.25, 0.75]);

        train.task = Task::Regression;

        assert_eq!(fit(&train).predict(&[9.0]), [0.75]);
    }
}
