mod catalog;
mod family;
mod spec;

use std::cmp::Reverse;

use crate::store::Table;

pub use family::{Family, Role};
pub use spec::ChartSpec;

pub fn all() -> impl Iterator<Item = &'static Family> {
    inventory::iter::<Family>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Family> {
    all().find(|f| f.id() == id)
}

pub fn suggest(table: &Table) -> Vec<ChartSpec> {
    let mut specs: Vec<_> = all().filter_map(|f| f.bind(table)).collect();
    specs.sort_by_key(|s| (Reverse(s.bindings.len()), s.family.id()));
    specs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(columns: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(columns.iter().copied());
        rows.iter()
            .for_each(|r| builder.push_row(r.iter().copied()));
        builder.finish()
    }

    #[test]
    fn binds_categories_and_values_for_a_bar_chart() {
        let data = table(&["region", "sales"], &[&["north", "3"], &["south", "5"]]);
        let spec = find("bar").unwrap().bind(&data).unwrap();
        assert_eq!(spec.column("labels"), Some("region"));
        assert_eq!(spec.column("values"), Some("sales"));
        assert_eq!(spec.describe(), "labels=region, values=sales");
    }

    #[test]
    fn never_binds_the_same_column_twice() {
        let data = table(&["a", "b"], &[&["1", "2"]]);
        let spec = find("scatter").unwrap().bind(&data).unwrap();
        assert_eq!(spec.column("x"), Some("a"));
        assert_eq!(spec.column("y"), Some("b"));
        assert_eq!(spec.column("size"), None);
        assert!(find("scatter_3d").unwrap().bind(&data).is_none());
    }

    #[test]
    fn suggests_richer_bindings_first() {
        let data = table(&["x", "y", "z"], &[&["1", "2", "3"]]);
        let ids: Vec<_> = suggest(&data).iter().map(|s| s.family.id()).collect();
        assert_eq!(ids.first(), Some(&"scatter"));
        assert!(ids.contains(&"scatter_3d"));
        assert!(!ids.contains(&"bar"));
    }

    #[test]
    fn family_ids_are_unique() {
        let ids: Vec<_> = all().map(Family::id).collect();
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
    }
}
