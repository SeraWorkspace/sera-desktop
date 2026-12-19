pub struct Aggregate(pub &'static str, pub fn(f64, usize) -> f64);

impl Aggregate {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn fold(&self, sum: f64, count: usize) -> f64 {
        (self.1)(sum, count)
    }

    pub fn find(id: &str) -> &'static Aggregate {
        inventory::iter::<Aggregate>
            .into_iter()
            .find(|a| a.id() == id)
            .unwrap_or(&SUM)
    }
}

inventory::collect!(Aggregate);

static SUM: Aggregate = Aggregate("sum", |sum, _| sum);

inventory::submit! { Aggregate("sum", |sum, _| sum) }
inventory::submit! { Aggregate("mean", |sum, count| if count == 0 { 0.0 } else { sum / count as f64 }) }
inventory::submit! { Aggregate("count", |_, count| count as f64) }
