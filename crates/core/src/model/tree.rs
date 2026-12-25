use super::{folds::Seed, Estimator, Fitted, Learner, Train};
use crate::clean::quantile;

const BINS: usize = 16;

#[derive(Clone, Copy)]
pub struct Grow {
    pub depth: usize,
    pub leaf: usize,
    pub features: Option<usize>,
}

impl Default for Grow {
    fn default() -> Self {
        Self {
            depth: 6,
            leaf: 5,
            features: None,
        }
    }
}

enum Node {
    Leaf(Vec<f64>),
    Split(usize, f64, usize, usize),
}

pub struct Tree(Vec<Node>);

pub struct Bins {
    cuts: Vec<Vec<f64>>,
    codes: Vec<u8>,
    width: usize,
}

impl Bins {
    pub fn new(train: &Train) -> Self {
        let width = train.width;

        let cuts: Vec<Vec<f64>> = (0..width)
            .map(|f| {
                let mut values: Vec<f64> = (0..train.rows()).map(|r| train.row(r)[f]).collect();
                values.sort_by(f64::total_cmp);

                let mut cuts: Vec<f64> = (1..BINS)
                    .filter_map(|q| quantile(&values, q as f64 / BINS as f64))
                    .collect();

                cuts.dedup();
                cuts
            })
            .collect();

        let codes = (0..train.rows())
            .flat_map(|r| {
                let row = train.row(r);

                cuts.iter()
                    .zip(row)
                    .map(|(cuts, v)| cuts.partition_point(|c| c < v) as u8)
                    .collect::<Vec<_>>()
            })
            .collect();

        Self { cuts, codes, width }
    }

    fn code(&self, row: u32, feature: usize) -> usize {
        self.codes[row as usize * self.width + feature] as usize
    }
}

struct Tally {
    count: f64,
    sums: Vec<f64>,
    squares: Vec<f64>,
}

impl Tally {
    fn new(outputs: usize) -> Self {
        Self {
            count: 0.0,
            sums: vec![0.0; outputs],
            squares: vec![0.0; outputs],
        }
    }

    fn add(&mut self, answer: &[f64]) {
        self.count += 1.0;

        answer.iter().enumerate().for_each(|(k, v)| {
            self.sums[k] += v;
            self.squares[k] += v * v;
        });
    }

    fn merge(&mut self, other: &Tally) {
        self.count += other.count;

        (0..self.sums.len()).for_each(|k| {
            self.sums[k] += other.sums[k];
            self.squares[k] += other.squares[k];
        });
    }

    fn impurity(&self) -> f64 {
        match self.count > 0.0 {
            true => self
                .sums
                .iter()
                .zip(&self.squares)
                .map(|(s, q)| q - s * s / self.count)
                .sum(),
            false => 0.0,
        }
    }

    fn mean(&self) -> Vec<f64> {
        self.sums.iter().map(|s| s / self.count.max(1.0)).collect()
    }
}

struct Grower<'a> {
    train: &'a Train<'a>,
    bins: &'a Bins,
    answers: Vec<Vec<f64>>,
    grow: Grow,
    seed: Seed,
    nodes: Vec<Node>,
}

impl Grower<'_> {
    fn tally(&self, rows: &[u32]) -> Tally {
        let mut tally = Tally::new(self.train.outputs.max(1));
        rows.iter()
            .for_each(|&r| tally.add(&self.answers[r as usize]));
        tally
    }

    fn features(&mut self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.train.width).collect();

        if let Some(kept) = self.grow.features {
            self.seed.shuffle(&mut all);
            all.truncate(kept.max(1));
            all.sort_unstable();
        }

        all
    }

    fn split(&self, feature: usize, rows: &[u32], parent: f64) -> Option<(f64, usize)> {
        let outputs = self.train.outputs.max(1);
        let edges = self.bins.cuts[feature].len();
        let mut bins: Vec<Tally> = (0..=edges).map(|_| Tally::new(outputs)).collect();

        rows.iter().for_each(|&r| {
            bins[self.bins.code(r, feature)].add(&self.answers[r as usize]);
        });

        let mut total = Tally::new(outputs);
        bins.iter().for_each(|b| total.merge(b));

        let mut left = Tally::new(outputs);

        (0..edges)
            .filter_map(|edge| {
                left.merge(&bins[edge]);

                let mut right = Tally::new(outputs);
                right.merge(&total);
                right.count -= left.count;

                (0..outputs).for_each(|k| {
                    right.sums[k] -= left.sums[k];
                    right.squares[k] -= left.squares[k];
                });

                let small = (left.count as usize) < self.grow.leaf;
                let thin = (right.count as usize) < self.grow.leaf;

                match small || thin {
                    true => None,
                    false => Some((parent - left.impurity() - right.impurity(), edge)),
                }
            })
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
    }

    fn node(&mut self, rows: Vec<u32>, depth: usize) -> usize {
        let tally = self.tally(&rows);
        let at = self.nodes.len();
        self.nodes.push(Node::Leaf(tally.mean()));

        if depth >= self.grow.depth || rows.len() < 2 * self.grow.leaf {
            return at;
        }

        let parent = tally.impurity();

        let best = self
            .features()
            .into_iter()
            .filter_map(|f| {
                self.split(f, &rows, parent)
                    .map(|(gain, edge)| (gain, f, edge))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));

        let Some((_, feature, edge)) = best.filter(|(gain, ..)| *gain > 1e-12) else {
            return at;
        };

        let (left, right): (Vec<u32>, Vec<u32>) = rows
            .into_iter()
            .partition(|&r| self.bins.code(r, feature) <= edge);

        let threshold = self.bins.cuts[feature][edge];
        let low = self.node(left, depth + 1);
        let high = self.node(right, depth + 1);
        self.nodes[at] = Node::Split(feature, threshold, low, high);

        at
    }
}

impl Tree {
    pub fn grow(train: &Train, bins: &Bins, rows: Vec<u32>, grow: Grow, seed: u64) -> Self {
        let mut grower = Grower {
            train,
            bins,
            answers: (0..train.rows()).map(|r| train.answer(r)).collect(),
            grow,
            seed: Seed::new(seed),
            nodes: Vec::new(),
        };

        grower.node(rows, 0);

        Self(grower.nodes)
    }
}

impl Fitted for Tree {
    fn predict(&self, row: &[f64]) -> Vec<f64> {
        let mut at = 0;

        loop {
            match &self.0[at] {
                Node::Leaf(value) => return value.clone(),
                Node::Split(feature, threshold, low, high) => {
                    at = if row[*feature] <= *threshold {
                        *low
                    } else {
                        *high
                    };
                }
            }
        }
    }
}

fn fit(train: &Train) -> Box<dyn Fitted> {
    let bins = Bins::new(train);
    let rows = (0..train.rows() as u32).collect();

    Box::new(Tree::grow(train, &bins, rows, Grow::default(), train.seed))
}

inventory::submit! {
    Learner(
        "tree",
        "Decision tree",
        fit,
        Estimator(
            "sklearn.tree",
            "DecisionTreeRegressor(max_depth=6, min_samples_leaf=5, random_state={seed})",
            "DecisionTreeClassifier(max_depth=6, min_samples_leaf=5, random_state={seed})",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Task;

    #[test]
    fn splits_a_step_and_votes_by_class_share() {
        let x: Vec<f64> = (0..60).map(|i| i as f64).collect();
        let step: Vec<f64> = x
            .iter()
            .map(|v| if *v < 30.0 { 1.0 } else { 9.0 })
            .collect();
        let classes: Vec<f64> = x.iter().map(|v| (*v >= 30.0) as u8 as f64).collect();

        let mut train = Train {
            x: &x,
            y: &step,
            width: 1,
            task: Task::Regression,
            outputs: 1,
            seed: 3,
        };

        let tree = fit(&train);

        assert_eq!(tree.predict(&[5.0]), [1.0]);
        assert_eq!(tree.predict(&[50.0]), [9.0]);

        train.y = &classes;
        train.task = Task::Classification;
        train.outputs = 2;

        assert_eq!(fit(&train).predict(&[50.0]), [0.0, 1.0]);
    }
}
