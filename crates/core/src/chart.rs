use crate::table::{Kind, Table};

pub struct Role(pub &'static str, pub Kind, pub bool);

pub struct Family(pub &'static str, pub &'static str, pub &'static [Role]);

impl Family {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn roles(&self) -> &'static [Role] {
        self.2
    }

    pub fn bind(&'static self, table: &Table) -> Option<ChartSpec> {
        let mut taken = Vec::new();
        let bindings = self
            .roles()
            .iter()
            .filter_map(|Role(name, kind, required)| {
                let column = table
                    .columns
                    .iter()
                    .find(|c| !taken.contains(c) && table.kind(c) == Some(*kind));
                match (column, required) {
                    (Some(column), _) => {
                        taken.push(column);
                        Some(Some((*name, column.clone())))
                    }
                    (None, true) => Some(None),
                    (None, false) => None,
                }
            })
            .collect::<Option<Vec<_>>>()?;
        Some(ChartSpec {
            family: self,
            bindings,
        })
    }
}

inventory::collect!(Family);

const CATEGORY: Role = Role("labels", Kind::Categorical, true);
const VALUE: Role = Role("values", Kind::Numeric, true);
const X: Role = Role("x", Kind::Numeric, true);
const Y: Role = Role("y", Kind::Numeric, true);
const Z: Role = Role("z", Kind::Numeric, true);
const SIZE: Role = Role("size", Kind::Numeric, false);

inventory::submit! { Family("bar", "Bar", &[CATEGORY, VALUE]) }
inventory::submit! { Family("pie", "Pie", &[CATEGORY, VALUE]) }
inventory::submit! { Family("line", "Line", &[X, Y]) }
inventory::submit! { Family("scatter", "Scatter", &[X, Y, SIZE]) }
inventory::submit! { Family("histogram", "Histogram", &[VALUE]) }
inventory::submit! { Family("scatter_3d", "3D scatter", &[X, Y, Z]) }
inventory::submit! { Family("bar_3d", "3D bar", &[CATEGORY, VALUE]) }

pub struct ChartSpec {
    pub family: &'static Family,
    pub bindings: Vec<(&'static str, String)>,
}

impl ChartSpec {
    pub fn column(&self, role: &str) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, c)| c.as_str())
    }
}

pub fn all() -> impl Iterator<Item = &'static Family> {
    inventory::iter::<Family>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Family> {
    all().find(|f| f.id() == id)
}

pub fn suggest(table: &Table) -> Vec<ChartSpec> {
    let mut specs: Vec<_> = all().filter_map(|f| f.bind(table)).collect();
    specs.sort_by_key(|s| (std::cmp::Reverse(s.bindings.len()), s.family.id()));
    specs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Cell;

    fn table(columns: &[&str], rows: &[&[&str]]) -> Table {
        Table::new(
            columns.iter().map(|c| c.to_string()).collect(),
            rows.iter()
                .map(|r| r.iter().map(|v| Cell::from(*v)).collect())
                .collect(),
        )
    }

    #[test]
    fn binds_categories_and_values_for_a_bar_chart() {
        let data = table(&["region", "sales"], &[&["north", "3"], &["south", "5"]]);
        let spec = find("bar").unwrap().bind(&data).unwrap();
        assert_eq!(spec.column("labels"), Some("region"));
        assert_eq!(spec.column("values"), Some("sales"));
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
