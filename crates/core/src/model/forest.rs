use super::{
    folds::Seed,
    tree::{Bins, Grow, Tree},
    Estimator, Fitted, Learner, Train,
};

const TREES: usize = 25;

pub struct Forest(Vec<Tree>);

impl Fitted for Forest {
    fn predict(&self, row: &[f64]) -> Vec<f64> {
        let votes: Vec<Vec<f64>> = self.0.iter().map(|tree| tree.predict(row)).collect();
        let n = votes.len().max(1) as f64;

        (0..votes.first().map_or(0, Vec::len))
            .map(|k| votes.iter().map(|v| v[k]).sum::<f64>() / n)
            .collect()
    }
}

fn fit(train: &Train) -> Box<dyn Fitted> {
    let bins = Bins::new(train);
    let rows = train.rows();
    let mut seed = Seed::new(train.seed);

    let grow = Grow {
        depth: 8,
        leaf: 3,
        features: Some((train.width as f64).sqrt().ceil() as usize),
    };

    let trees = (0..TREES)
        .map(|_| {
            let picked = (0..rows).map(|_| seed.below(rows) as u32).collect();
            Tree::grow(train, &bins, picked, grow, seed.next())
        })
        .collect();

    Box::new(Forest(trees))
}

inventory::submit! {
    Learner(
        "forest",
        "Random forest",
        fit,
        Estimator(
            "sklearn.ensemble",
            "RandomForestRegressor(n_estimators=25, max_depth=8, min_samples_leaf=3, random_state={seed})",
            "RandomForestClassifier(n_estimators=25, max_depth=8, min_samples_leaf=3, random_state={seed})",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Task;

    #[test]
    fn averages_trees_and_repeats_with_the_same_seed() {
        let x: Vec<f64> = (0..120).flat_map(|i| [i as f64, (i % 7) as f64]).collect();
        let y: Vec<f64> = (0..120).map(|i| if i < 60 { 2.0 } else { 6.0 }).collect();

        let train = Train {
            x: &x,
            y: &y,
            width: 2,
            task: Task::Regression,
            outputs: 1,
            seed: 11,
        };

        let low = fit(&train).predict(&[10.0, 3.0])[0];
        let high = fit(&train).predict(&[110.0, 3.0])[0];

        assert!(low < 3.0 && high > 5.0, "{low} {high}");
        assert_eq!(
            fit(&train).predict(&[61.0, 1.0]),
            fit(&train).predict(&[61.0, 1.0])
        );
    }
}
