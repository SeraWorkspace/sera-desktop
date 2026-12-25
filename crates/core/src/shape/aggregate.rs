use crate::store::{Column, Validity};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Need(pub u8);

impl Need {
    pub const NONE: Need = Need(0);
    pub const VALUES: Need = Need(1);
    pub const SPREAD: Need = Need(2);
    pub const WEIGHT: Need = Need(4);
    pub const TEXT: Need = Need(8);
    pub const RANGE: Need = Need(16);
    pub const ORDER: Need = Need(32);

    pub const fn and(self, other: Need) -> Need {
        Need(self.0 | other.0)
    }

    pub const fn has(self, other: Need) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn plain(self) -> bool {
        self.0 & !Need::TEXT.0 == 0
    }
}

#[derive(Clone, Debug)]
pub struct Bucket {
    rows: usize,
    count: usize,
    sum: f64,
    mean: f64,
    squares: f64,
    least: f64,
    most: f64,
    first: Option<f64>,
    last: Option<f64>,
    weights: f64,
    weighted: f64,
    values: Vec<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally(pub usize, pub usize, pub f64);

impl Tally {
    #[inline]
    pub fn add(&mut self, value: Option<f64>) {
        self.0 += 1;
        if let Some(value) = value {
            self.1 += 1;
            self.2 += value;
        }
    }
}

impl From<Tally> for Bucket {
    fn from(Tally(rows, count, sum): Tally) -> Self {
        Self {
            rows,
            count,
            sum,
            ..Self::default()
        }
    }
}

impl Default for Bucket {
    fn default() -> Self {
        Self {
            rows: 0,
            count: 0,
            sum: 0.0,
            mean: 0.0,
            squares: 0.0,
            least: f64::INFINITY,
            most: f64::NEG_INFINITY,
            first: None,
            last: None,
            weights: 0.0,
            weighted: 0.0,
            values: Vec::new(),
        }
    }
}

impl Bucket {
    pub fn of(values: impl IntoIterator<Item = f64>, need: Need) -> Self {
        let mut bucket = Self::default();
        values
            .into_iter()
            .for_each(|v| bucket.record(Some(v), 1.0, need));
        bucket
    }

    #[inline]
    pub fn tally(&mut self, value: Option<f64>) {
        self.rows += 1;
        if let Some(value) = value {
            self.count += 1;
            self.sum += value;
        }
    }

    #[inline]
    pub fn record(&mut self, value: Option<f64>, weight: f64, need: Need) {
        self.rows += 1;
        let Some(value) = value else {
            return;
        };
        self.count += 1;
        self.sum += value;
        if need.has(Need::RANGE) {
            self.least = self.least.min(value);
            self.most = self.most.max(value);
        }
        if need.has(Need::ORDER) {
            self.first.get_or_insert(value);
            self.last = Some(value);
        }
        if need.has(Need::SPREAD) {
            let delta = value - self.mean;
            self.mean += delta / self.count as f64;
            self.squares += delta * (value - self.mean);
        }
        if need.has(Need::WEIGHT) && !weight.is_nan() {
            self.weights += weight;
            self.weighted += weight * value;
        }
        if need.has(Need::VALUES) {
            self.values.push(value);
        }
    }

    pub fn merge(mut self, other: Bucket) -> Self {
        if other.count > 0 && self.count > 0 {
            let total = (self.count + other.count) as f64;
            let delta = other.mean - self.mean;
            self.squares +=
                other.squares + delta * delta * self.count as f64 * other.count as f64 / total;
            self.mean += delta * other.count as f64 / total;
        } else if self.count == 0 {
            self.mean = other.mean;
            self.squares = other.squares;
        }
        self.rows += other.rows;
        self.count += other.count;
        self.sum += other.sum;
        self.least = self.least.min(other.least);
        self.most = self.most.max(other.most);
        self.first = self.first.or(other.first);
        self.last = other.last.or(self.last);
        self.weights += other.weights;
        self.weighted += other.weighted;
        self.values.extend(other.values);
        self
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn sum(&self) -> f64 {
        self.sum
    }

    fn filled(&self) -> Option<()> {
        (self.count > 0).then_some(())
    }

    fn variance(&self) -> Option<f64> {
        (self.count > 1).then(|| self.squares / (self.count - 1) as f64)
    }

    pub fn quantile(&mut self, q: f64) -> Option<f64> {
        self.filled()?;
        let position = q.clamp(0.0, 1.0) * (self.values.len() - 1) as f64;
        let low = position.floor() as usize;
        let (_, at, above) = self.values.select_nth_unstable_by(low, f64::total_cmp);
        let at = *at;
        let next = above.iter().copied().reduce(f64::min).unwrap_or(at);
        Some(at + (next - at) * (position - low as f64))
    }

    fn distinct(&mut self) -> f64 {
        self.values.sort_unstable_by(f64::total_cmp);
        self.values.dedup_by(|a, b| a.total_cmp(b).is_eq());
        self.values.len() as f64
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scope {
    pub q: f64,
    pub total: f64,
}

pub type Fold = fn(&mut Bucket, Scope) -> Option<f64>;

pub struct Aggregate(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub Need,
    pub Fold,
);

#[derive(Clone, Copy)]
pub struct Measure(pub &'static Aggregate, pub f64);

impl Aggregate {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn need(&self) -> Need {
        self.3
    }

    pub fn all() -> Vec<&'static Aggregate> {
        let mut all: Vec<_> = inventory::iter::<Aggregate>.into_iter().collect();
        all.sort_by_key(|a| a.2);
        all
    }

    fn named(id: &str) -> Option<&'static Aggregate> {
        inventory::iter::<Aggregate>
            .into_iter()
            .find(|a| a.id() == id)
    }

    pub fn lookup(id: &str) -> Option<Measure> {
        let id = id.trim();
        if let Some(found) = Self::named(id) {
            return Some(Measure(found, PERCENTILE));
        }
        let q: f64 = id.strip_prefix('p')?.parse().ok()?;
        match (0.0..=100.0).contains(&q) {
            true => Self::named("percentile").map(|found| Measure(found, q / 100.0)),
            false => None,
        }
    }

    pub fn find(id: &str) -> Measure {
        Self::lookup(id).unwrap_or(Measure(&SUM, PERCENTILE))
    }
}

impl Measure {
    pub fn id(&self) -> &'static str {
        self.0.id()
    }

    pub fn need(&self) -> Need {
        self.0.need()
    }

    pub fn fold(&self, bucket: &mut Bucket, total: f64) -> Option<f64> {
        (self.0 .4)(bucket, Scope { q: self.1, total })
    }

    pub fn keeps_single_values(&self) -> bool {
        self.fold(&mut Bucket::of([3.0], self.need()), 7.0) == Some(3.0)
    }

    pub fn total<'a>(buckets: impl IntoIterator<Item = &'a Bucket>) -> f64 {
        buckets.into_iter().map(Bucket::sum).sum()
    }
}

pub struct Source<'a> {
    values: Option<(&'a [f64], &'a Validity)>,
    codes: Option<(&'a [u32], &'a Validity)>,
    weights: Option<(&'a [f64], &'a Validity)>,
}

impl<'a> Source<'a> {
    pub fn new(values: Option<&'a Column>, weight: Option<&'a Column>, measure: Measure) -> Self {
        let codes = match values {
            Some(Column::Text(codes, _, validity)) if measure.need().has(Need::TEXT) => {
                Some((codes.as_slice(), validity))
            }
            _ => None,
        };
        let numbers = |column: &'a Column| column.ordinals().map(|n| (n, column.validity()));
        Self {
            values: values.and_then(numbers),
            codes,
            weights: weight.and_then(numbers),
        }
    }

    pub fn numbers(&self) -> Option<(&'a [f64], &'a Validity)> {
        self.values
    }

    pub fn weighted(&self) -> bool {
        self.weights.is_some()
    }

    pub fn bound(&self) -> bool {
        self.values.is_some() || self.codes.is_some()
    }

    #[inline]
    pub fn value(&self, row: usize) -> Option<f64> {
        match (self.values, self.codes) {
            (Some((numbers, validity)), _) => validity.get(row).then(|| numbers[row]),
            (None, Some((codes, validity))) => validity.get(row).then(|| codes[row] as f64),
            (None, None) => None,
        }
    }

    #[inline]
    pub fn weight(&self, row: usize) -> f64 {
        match self.weights {
            Some((weights, validity)) => match validity.get(row) {
                true => weights[row],
                false => f64::NAN,
            },
            None => 1.0,
        }
    }
}

inventory::collect!(Aggregate);

const PERCENTILE: f64 = 0.95;
const QUANTILES: Need = Need::VALUES.and(Need::RANGE);

static SUM: Aggregate = Aggregate("sum", "Sum", 0, Need::NONE, |b, _| Some(b.sum));

inventory::submit! { Aggregate("sum", "Sum", 0, Need::NONE, |b, _| Some(b.sum)) }
inventory::submit! { Aggregate("mean", "Mean", 1, Need::NONE, |b, _| b.filled().map(|_| b.sum / b.count as f64)) }
inventory::submit! { Aggregate("median", "Median", 2, QUANTILES, |b, _| b.quantile(0.5)) }
inventory::submit! { Aggregate("min", "Minimum", 3, Need::RANGE, |b, _| b.filled().map(|_| b.least)) }
inventory::submit! { Aggregate("max", "Maximum", 4, Need::RANGE, |b, _| b.filled().map(|_| b.most)) }
inventory::submit! { Aggregate("count", "Count of rows", 5, Need::TEXT, |b, _| Some(b.rows as f64)) }
inventory::submit! { Aggregate("nonempty", "Count of non-empty values", 6, Need::TEXT, |b, _| Some(b.count as f64)) }
inventory::submit! { Aggregate("distinct", "Distinct count", 7, Need::VALUES.and(Need::TEXT), |b, _| Some(b.distinct())) }
inventory::submit! { Aggregate("first", "First", 8, Need::ORDER, |b, _| b.first) }
inventory::submit! { Aggregate("last", "Last", 9, Need::ORDER, |b, _| b.last) }
inventory::submit! { Aggregate("std", "Standard deviation", 10, Need::SPREAD, |b, _| b.variance().map(f64::sqrt)) }
inventory::submit! { Aggregate("var", "Variance", 11, Need::SPREAD, |b, _| b.variance()) }
inventory::submit! { Aggregate("p25", "25th percentile", 12, QUANTILES, |b, _| b.quantile(0.25)) }
inventory::submit! { Aggregate("p75", "75th percentile", 13, QUANTILES, |b, _| b.quantile(0.75)) }
inventory::submit! { Aggregate("p90", "90th percentile", 14, QUANTILES, |b, _| b.quantile(0.9)) }
inventory::submit! { Aggregate("percentile", "Percentile", 15, QUANTILES, |b, s| b.quantile(s.q)) }
inventory::submit! { Aggregate("wmean", "Weighted mean", 16, Need::WEIGHT, |b, _| (b.weights != 0.0).then_some(b.weighted / b.weights)) }
inventory::submit! { Aggregate("share", "Share of total", 17, Need::NONE, |b, s| (s.total != 0.0 && b.count > 0).then_some(b.sum / s.total)) }

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: [f64; 9] = [4.0, 1.0, 7.0, 7.0, 2.0, 9.0, 3.0, 5.0, 8.0];

    fn folded(id: &str, values: &[f64]) -> Option<f64> {
        let measure = Aggregate::find(id);
        let mut bucket = Bucket::of(values.iter().copied(), measure.need());
        let total = bucket.sum();
        measure.fold(&mut bucket, total)
    }

    fn near(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-9)
    }

    #[test]
    fn ids_are_unique_and_ordered() {
        let all = Aggregate::all();
        let ids: Vec<_> = all.iter().map(|a| a.id()).collect();
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
        assert_eq!(ids[..3], ["sum", "mean", "median"]);
        assert_eq!(ids.len(), 18);
    }

    #[test]
    fn matches_pandas_on_a_sample() {
        assert!(near(folded("sum", &SAMPLE), 46.0));
        assert!(near(folded("mean", &SAMPLE), 46.0 / 9.0));
        assert!(near(folded("median", &SAMPLE), 5.0));
        assert!(near(folded("min", &SAMPLE), 1.0));
        assert!(near(folded("max", &SAMPLE), 9.0));
        assert!(near(folded("count", &SAMPLE), 9.0));
        assert!(near(folded("distinct", &SAMPLE), 8.0));
        assert!(near(folded("first", &SAMPLE), 4.0));
        assert!(near(folded("last", &SAMPLE), 8.0));
        assert!(near(folded("var", &SAMPLE), 7.861_111_111_111_111));
        assert!(near(folded("std", &SAMPLE), 2.803_767_306_876_786_8));
        assert!(near(folded("p25", &SAMPLE), 3.0));
        assert!(near(folded("p75", &SAMPLE), 7.0));
        assert!(near(folded("p90", &SAMPLE), 8.2));
        assert!(near(folded("p37.5", &SAMPLE), 4.0));
        assert!(near(folded("percentile", &SAMPLE), 8.6));
        assert!(near(folded("share", &SAMPLE), 1.0));
    }

    #[test]
    fn empty_groups_give_nothing_but_counts() {
        let measure = Aggregate::find("mean");
        let mut bucket = Bucket::default();
        bucket.record(None, 1.0, measure.need());
        assert_eq!(measure.fold(&mut bucket, 0.0), None);
        for id in [
            "median", "min", "max", "first", "std", "p90", "wmean", "share",
        ] {
            assert_eq!(
                Aggregate::find(id).fold(&mut bucket.clone(), 1.0),
                None,
                "{id}"
            );
        }
        assert_eq!(
            Aggregate::find("count").fold(&mut bucket.clone(), 0.0),
            Some(1.0)
        );
        assert_eq!(
            Aggregate::find("nonempty").fold(&mut bucket, 0.0),
            Some(0.0)
        );
        assert_eq!(folded("std", &[3.0]), None);
    }

    #[test]
    fn weighted_mean_skips_empty_weights() {
        let measure = Aggregate::find("wmean");
        let mut bucket = Bucket::default();
        bucket.record(Some(10.0), 1.0, measure.need());
        bucket.record(Some(20.0), 3.0, measure.need());
        bucket.record(Some(99.0), f64::NAN, measure.need());
        assert!(near(measure.fold(&mut bucket, 0.0), 17.5));
    }

    #[test]
    fn merged_halves_fold_like_the_whole() {
        let need = Need::VALUES
            .and(Need::SPREAD)
            .and(Need::RANGE)
            .and(Need::ORDER);
        let (left, right) = SAMPLE.split_at(4);
        let merged = Bucket::of(left.iter().copied(), need)
            .merge(Bucket::of(right.iter().copied(), need))
            .merge(Bucket::default());
        let whole = Bucket::of(SAMPLE, need);
        for id in ["var", "first", "last", "min", "max", "median", "mean"] {
            let measure = Aggregate::find(id);
            assert_eq!(
                measure
                    .fold(&mut merged.clone(), 0.0)
                    .map(|v| (v * 1e9).round()),
                measure
                    .fold(&mut whole.clone(), 0.0)
                    .map(|v| (v * 1e9).round()),
                "{id}"
            );
        }
    }

    #[test]
    fn unknown_names_fall_back_to_sum_and_custom_percentiles_parse() {
        assert_eq!(Aggregate::find("nope").id(), "sum");
        assert!(Aggregate::lookup("nope").is_none());
        assert!(Aggregate::lookup("p101").is_none());
        let custom = Aggregate::find("p99");
        assert_eq!((custom.id(), custom.1), ("percentile", 0.99));
        assert!(near(folded("p0", &SAMPLE), 1.0));
        assert!(near(folded("p100", &SAMPLE), 9.0));
    }
}
