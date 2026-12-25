use super::{baseline::Constant, folds::Seed, Estimator, Fitted, Learner, Train};

const NEIGHBOURS: usize = 7;
const REFERENCE: usize = 1_500;

pub struct Neighbours {
    points: Vec<f64>,
    answers: Vec<Vec<f64>>,
    width: usize,
}

impl Fitted for Neighbours {
    fn predict(&self, row: &[f64]) -> Vec<f64> {
        let mut near: Vec<(f64, usize)> = self
            .points
            .chunks(self.width.max(1))
            .enumerate()
            .map(|(i, point)| {
                let distance = point.iter().zip(row).map(|(a, b)| (a - b).powi(2)).sum();
                (distance, i)
            })
            .collect();

        let k = NEIGHBOURS.min(near.len());

        if k < near.len() {
            near.select_nth_unstable_by(k, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }

        let width = self.answers.first().map_or(0, Vec::len);

        (0..width)
            .map(|o| {
                near[..k]
                    .iter()
                    .map(|(_, i)| self.answers[*i][o])
                    .sum::<f64>()
                    / k as f64
            })
            .collect()
    }
}

fn fit(train: &Train) -> Box<dyn Fitted> {
    let mut rows: Vec<usize> = (0..train.rows()).collect();

    if rows.len() > REFERENCE {
        Seed::new(train.seed).shuffle(&mut rows);
        rows.truncate(REFERENCE);
        rows.sort_unstable();
    }

    if rows.is_empty() {
        return Box::new(Constant(vec![0.0; train.outputs.max(1)]));
    }

    Box::new(Neighbours {
        points: rows.iter().flat_map(|&r| train.row(r).to_vec()).collect(),
        answers: rows.iter().map(|&r| train.answer(r)).collect(),
        width: train.width,
    })
}

inventory::submit! {
    Learner(
        "neighbours",
        "Nearest neighbours",
        fit,
        Estimator(
            "sklearn.neighbors",
            "KNeighborsRegressor(n_neighbors=7)",
            "KNeighborsClassifier(n_neighbors=7)",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Task;

    #[test]
    fn averages_the_closest_answers() {
        let x: Vec<f64> = (0..20).map(|i| i as f64).collect();
        let y: Vec<f64> = (0..20).map(|i| if i < 10 { 0.0 } else { 1.0 }).collect();

        let train = Train {
            x: &x,
            y: &y,
            width: 1,
            task: Task::Classification,
            outputs: 2,
            seed: 1,
        };

        assert_eq!(fit(&train).predict(&[2.0]), [1.0, 0.0]);
        assert_eq!(fit(&train).predict(&[18.0]), [0.0, 1.0]);
    }
}
