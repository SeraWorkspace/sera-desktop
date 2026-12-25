mod aggregate;
mod calculation;
mod category;
mod columns;
mod distribution;
mod figure;
mod grain;
mod lttb;
mod pivot;
mod points;
mod reduce;
mod request;
mod series;

pub use aggregate::{Aggregate, Bucket, Measure, Need, Source};
pub use calculation::{
    absent, present, prior, year_before, years, Calculation, Frame, Quick, Reach,
};
pub use columns::BUDGET as ROWS;
pub use grain::{Calendar, Grain, Periods};
pub use lttb::lttb;
pub use pivot::Codes;
pub use reduce::{minmax, reducer, reducers, Detail, Reducer};
pub use request::{Request, ShapeError};

#[derive(Clone, Debug, PartialEq)]
pub enum Series {
    Numbers(Vec<f64>),
    Labels(Vec<String>),
    Matrix(Vec<Vec<f64>>),
}

pub type Shaped = Vec<(String, Series)>;

pub struct Shaper(
    pub &'static str,
    pub fn(&Request<'_>) -> Result<Shaped, ShapeError>,
);

impl Shaper {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn shape(&self, request: &Request<'_>) -> Result<Shaped, ShapeError> {
        (self.1)(request)
    }
}

inventory::collect!(Shaper);

pub fn all() -> impl Iterator<Item = &'static Shaper> {
    inventory::iter::<Shaper>.into_iter()
}

pub fn shape(id: &str, request: &Request<'_>) -> Result<Shaped, ShapeError> {
    all()
        .find(|s| s.id() == id)
        .ok_or_else(|| ShapeError(format!("no shaper named {id}")))?
        .shape(request)
}

pub fn stride(rows: usize, budget: usize) -> usize {
    rows.div_ceil(budget.max(1)).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaper_ids_are_unique() {
        let ids: Vec<_> = all().map(Shaper::id).collect();
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
        assert_eq!(ids.len(), 6);
    }

    #[test]
    fn stride_never_drops_below_one() {
        assert_eq!(stride(10, 0), 10);
        assert_eq!(stride(10, 100), 1);
        assert_eq!(stride(1001, 1000), 2);
    }
}
