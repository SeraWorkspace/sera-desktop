mod catalog;
mod family;
mod fit;
mod spec;

use std::cmp::Reverse;

use crate::store::Table;

pub use family::{Family, Need, Role, Score};
pub use fit::Shape;
pub use spec::ChartSpec;

pub fn all() -> impl Iterator<Item = &'static Family> {
    inventory::iter::<Family>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Family> {
    all().find(|f| f.id() == id)
}

pub fn suggest(table: &Table) -> Vec<ChartSpec> {
    let mut ranked: Vec<_> = all()
        .filter_map(|family| family.bind(table))
        .map(|spec| (spec.family.score(&Shape::of(table, &spec)), spec))
        .collect();
    ranked.sort_by_key(|(score, spec)| {
        (
            Reverse(*score),
            Reverse(spec.bindings.len()),
            spec.family.id(),
        )
    });
    ranked.into_iter().map(|(_, spec)| spec).collect()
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

    fn ranked(data: &Table) -> Vec<&'static str> {
        suggest(data).iter().map(|s| s.family.id()).collect()
    }

    #[test]
    fn puts_a_line_first_when_the_data_has_dates() {
        let data = table(
            &["day", "sales"],
            &[
                &["2024-01-01", "3"],
                &["2024-01-02", "5"],
                &["2024-01-03", "4"],
            ],
        );
        assert_eq!(ranked(&data).first(), Some(&"line"));
    }

    #[test]
    fn prefers_a_readable_category_over_an_identifier() {
        let names: Vec<String> = (0..40).map(|i| format!("customer {i}")).collect();
        let rows: Vec<Vec<&str>> = names
            .iter()
            .enumerate()
            .map(|(i, name)| vec![name.as_str(), ["north", "south", "east"][i % 3], "7"])
            .collect();
        let rows: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        let data = table(&["name", "region", "sales"], &rows);
        let first = &suggest(&data)[0];
        assert_eq!(first.family.id(), "bar");
        assert_eq!(first.column("labels"), Some("region"));
        assert_eq!(ranked(&data)[1], "pie");
    }

    #[test]
    fn ranks_a_pie_last_when_it_would_have_too_many_slices() {
        let cities: Vec<String> = (0..12).map(|i| format!("city {i}")).collect();
        let rows: Vec<Vec<&str>> = cities.iter().map(|c| vec![c.as_str(), "1"]).collect();
        let rows: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        let order = ranked(&table(&["city", "sales"], &rows));
        assert_eq!(order.first(), Some(&"bar"));
        assert!(order.iter().rev().take(2).all(|id| id.starts_with("pie")));
    }

    #[test]
    fn family_ids_are_unique() {
        let ids: Vec<_> = all().map(Family::id).collect();
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
    }
}
