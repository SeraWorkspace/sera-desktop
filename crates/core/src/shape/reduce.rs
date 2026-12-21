use super::lttb;

pub type Reduce = fn(&[(f64, f64)], usize) -> Vec<(f64, f64)>;

pub struct Reducer(pub &'static str, pub &'static str, pub Reduce);

impl Reducer {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn reduce(&self, points: &[(f64, f64)], budget: usize) -> Vec<(f64, f64)> {
        (self.2)(points, budget)
    }
}

inventory::collect!(Reducer);

pub fn reducers() -> impl Iterator<Item = &'static Reducer> {
    inventory::iter::<Reducer>.into_iter()
}

pub fn reducer(id: &str) -> &'static Reducer {
    reducers()
        .find(|r| r.id() == id)
        .or_else(|| reducers().find(|r| r.id() == DEFAULT))
        .expect("the default reducer is registered")
}

pub const DEFAULT: &str = "lttb";

pub fn minmax(points: &[(f64, f64)], budget: usize) -> Vec<(f64, f64)> {
    if budget < 4 || points.len() <= budget {
        return points.to_vec();
    }
    let size = points.len().div_ceil(budget / 2);
    points
        .chunks(size)
        .flat_map(|bucket| {
            let low = bucket
                .iter()
                .enumerate()
                .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
            let high = bucket
                .iter()
                .enumerate()
                .max_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
            let (low, high) = (low.map_or(0, |p| p.0), high.map_or(0, |p| p.0));
            match low.cmp(&high) {
                std::cmp::Ordering::Equal => vec![bucket[low]],
                std::cmp::Ordering::Less => vec![bucket[low], bucket[high]],
                std::cmp::Ordering::Greater => vec![bucket[high], bucket[low]],
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail(pub &'static str, pub f64, pub f64);

impl Default for Detail {
    fn default() -> Self {
        Self(DEFAULT, 0.0, 1.0)
    }
}

impl Detail {
    pub fn new(reduce: &str, from: f64, to: f64) -> Self {
        let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
        Self(reducer(reduce).id(), from.min(to), from.max(to))
    }

    pub fn whole(&self) -> bool {
        self.1 <= 0.0 && self.2 >= 1.0
    }

    pub fn window<'a>(&self, points: &'a [(f64, f64)]) -> &'a [(f64, f64)] {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return points;
        };
        if self.whole() {
            return points;
        }
        let span = last.0 - first.0;
        let (lo, hi) = (first.0 + span * self.1, first.0 + span * self.2);
        let start = points.partition_point(|p| p.0 < lo);
        let end = points.partition_point(|p| p.0 <= hi);
        &points[start..end.max(start)]
    }

    pub fn reduce(&self, points: &[(f64, f64)], budget: usize) -> Vec<(f64, f64)> {
        reducer(self.0).reduce(self.window(points), budget)
    }
}

inventory::submit! { Reducer("lttb", "Largest triangle", lttb) }
inventory::submit! { Reducer("minmax", "Min and max per bucket", minmax) }

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(n: usize) -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| (i as f64, ((i * 7919) % 1000) as f64))
            .collect()
    }

    #[test]
    fn min_max_buckets_keep_every_extreme_in_order() {
        let mut points = wave(10_000);
        points[4_321].1 = 5_000.0;
        points[8_765].1 = -5_000.0;
        let reduced = minmax(&points, 200);
        assert!(reduced.len() <= 200);
        assert!(reduced.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(reduced.contains(&(4_321.0, 5_000.0)));
        assert!(reduced.contains(&(8_765.0, -5_000.0)));
        assert_eq!(minmax(&points[..10], 200).len(), 10);
    }

    #[test]
    fn a_window_refines_the_zoomed_range_at_full_budget() {
        let points = wave(100_000);
        let whole = Detail::default().reduce(&points, 1_000);
        let zoomed = Detail::new("lttb", 0.5, 0.51).reduce(&points, 1_000);
        assert_eq!(whole.len(), 1_000);
        assert_eq!(zoomed.len(), 1_000);
        assert!(zoomed.iter().all(|p| (49_999.5..=50_999.5).contains(&p.0)));
        assert_eq!(Detail::new("nope", 0.9, 0.2), Detail("lttb", 0.2, 0.9));
        assert_eq!(Detail::new("minmax", -1.0, 3.0), Detail("minmax", 0.0, 1.0));
        assert!(Detail::default().window(&[]).is_empty());
        assert_eq!(reducers().count(), 2);
    }
}
