mod correlation;
mod duplicates;
mod spread;
mod summary;
mod top;

use crate::{
    kernel::{histogram, stats, Stats},
    store::{Column, Kind, Precision, Table},
};

pub use correlation::{correlations, Correlations};
pub use duplicates::{duplicates, Duplicates};
pub use spread::{spread, Spread};
pub use summary::{summary, Summary};
pub use top::top;

pub const BINS: usize = 24;
pub const TOP: usize = 6;

pub struct Profile<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub rows: usize,
    pub nulls: usize,
    pub bytes: usize,
    pub distinct: Option<usize>,
    pub stats: Option<Stats>,
    pub histogram: Option<Vec<u32>>,
    pub top: Vec<(&'a str, usize)>,
    pub precision: Option<Precision>,
}

impl<'a> Profile<'a> {
    pub fn of(name: &'a str, column: &'a Column) -> Self {
        Self {
            name,
            kind: column.kind(),
            rows: column.len(),
            nulls: column.validity().nulls(),
            bytes: column.bytes(),
            distinct: column.dictionary().map(|d| d.len()),
            stats: stats(column),
            histogram: histogram(column, BINS),
            top: top(column, TOP),
            precision: column.precision(),
        }
    }
}

pub fn profile(table: &Table) -> Vec<Profile<'_>> {
    let columns: Vec<_> = table.columns().collect();
    crate::pool::map(&columns, |(name, column)| Profile::of(name, column))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn profiles_every_column_by_kind() {
        let mut builder = TableBuilder::new(["region", "sales"]);
        [["north", "3"], ["south", "5"], ["north", ""]]
            .iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        let table = builder.finish();
        let profiles = profile(&table);
        let (region, sales) = (&profiles[0], &profiles[1]);
        assert_eq!((region.kind, region.distinct), (Kind::Categorical, Some(2)));
        assert_eq!(region.top, vec![("north", 2), ("south", 1)]);
        assert!(region.stats.is_none() && region.histogram.is_none());
        assert_eq!((sales.kind, sales.nulls, sales.rows), (Kind::Numeric, 1, 3));
        assert_eq!(sales.stats.map(|s| s.sum), Some(8.0));
        assert_eq!(sales.histogram.as_ref().map(Vec::len), Some(BINS));
        assert!(sales.top.is_empty());
    }
}
