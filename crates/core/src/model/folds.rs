pub struct Seed(u64);

impl Seed {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        z ^ (z >> 31)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        (1..items.len()).rev().for_each(|i| {
            let j = self.below(i + 1);
            items.swap(i, j);
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    Shuffled,
    Time,
}

impl Split {
    pub fn id(self) -> &'static str {
        match self {
            Split::Shuffled => "shuffled",
            Split::Time => "time",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fold {
    pub train: Vec<u32>,
    pub test: Vec<u32>,
}

fn shuffled(rows: usize, folds: usize, seed: u64) -> Vec<Fold> {
    let mut order: Vec<u32> = (0..rows as u32).collect();
    Seed::new(seed).shuffle(&mut order);

    let size = rows.div_ceil(folds);

    (0..folds)
        .map(|fold| {
            let start = (fold * size).min(rows);
            let end = ((fold + 1) * size).min(rows);
            let mut test = order[start..end].to_vec();
            let mut train = [&order[..start], &order[end..]].concat();

            test.sort_unstable();
            train.sort_unstable();

            Fold { train, test }
        })
        .filter(|fold| !fold.test.is_empty())
        .collect()
}

fn time(rows: usize, folds: usize) -> Vec<Fold> {
    let size = rows / (folds + 1);

    (0..folds)
        .map(|fold| {
            let start = rows - (folds - fold) * size;
            let end = start + size;

            Fold {
                train: (0..start as u32).collect(),
                test: (start as u32..end as u32).collect(),
            }
        })
        .filter(|fold| !fold.train.is_empty() && !fold.test.is_empty())
        .collect()
}

pub fn folds(rows: usize, folds: usize, seed: u64, split: Split) -> Vec<Fold> {
    let folds = folds.clamp(2, rows.max(2));

    match split {
        Split::Shuffled => shuffled(rows, folds, seed),
        Split::Time => time(rows, folds),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_shuffles_the_same_way() {
        let mut a: Vec<u32> = (0..50).collect();
        let mut b = a.clone();
        let mut c = a.clone();

        Seed::new(7).shuffle(&mut a);
        Seed::new(7).shuffle(&mut b);
        Seed::new(8).shuffle(&mut c);

        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn shuffled_folds_cover_every_row_once() {
        let found = folds(23, 5, 42, Split::Shuffled);
        let mut tested: Vec<u32> = found.iter().flat_map(|f| f.test.clone()).collect();
        tested.sort_unstable();

        assert_eq!(found.len(), 5);
        assert_eq!(tested, (0..23).collect::<Vec<_>>());

        assert!(found
            .iter()
            .all(|f| f.train.len() + f.test.len() == 23));
    }

    #[test]
    fn time_folds_only_train_on_the_past() {
        let found = folds(60, 5, 42, Split::Time);

        assert_eq!(found.len(), 5);

        assert!(found
            .iter()
            .all(|f| f.train.iter().max() < f.test.iter().min()));

        assert_eq!(found[4].test.last(), Some(&59));
        assert_eq!(found[0].train.len(), 10);
    }
}
