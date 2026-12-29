use std::{collections::BTreeMap, hash::Hasher};

use crate::{
    cache::{Fingerprint, Fnv},
    plugin,
    store::{Cell, Column, Table},
};

pub struct Component(pub &'static str, pub fn() -> Vec<(String, String)>);

inventory::collect!(Component);

pub fn environment() -> BTreeMap<String, String> {
    inventory::iter::<Component>
        .into_iter()
        .flat_map(|component| (component.1)())
        .collect()
}

fn engine() -> Vec<(String, String)> {
    vec![(
        "Sera Desktop engine".to_owned(),
        env!("CARGO_PKG_VERSION").to_owned(),
    )]
}

fn system() -> Vec<(String, String)> {
    vec![(
        "System".to_owned(),
        format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    )]
}

fn plugins() -> Vec<(String, String)> {
    plugin::installed()
        .iter()
        .map(|plugin| {
            (
                format!("Plugin {}", plugin.manifest.name),
                format!(
                    "{} · {}",
                    plugin.manifest.version,
                    Fingerprint::of(&plugin.code)
                ),
            )
        })
        .collect()
}

inventory::submit! { Component("engine", engine) }
inventory::submit! { Component("system", system) }
inventory::submit! { Component("plugins", plugins) }

fn column(column: &Column) -> u64 {
    let mut hasher = Fnv::default();
    (0..column.len()).for_each(|row| match column.cell(row) {
        Cell::Empty => hasher.write_u8(0),
        Cell::Number(n) => {
            hasher.write_u8(1);
            hasher.write_u64(n.to_bits());
        }
        Cell::Text(text) => {
            hasher.write_u8(2);
            hasher.write(text.as_bytes());
            hasher.write_u8(0xff);
        }
        Cell::Date(ms, _) => {
            hasher.write_u8(3);
            hasher.write_u64(ms.to_bits());
        }
    });
    hasher.finish()
}

pub fn content(table: &Table) -> Fingerprint {
    let columns: Vec<&Column> = table.columns().map(|(_, column)| column).collect();
    crate::pool::map(&columns, |c| column(c))
        .into_iter()
        .fold(Fingerprint::of(table.names()), |key, part| {
            key.combine(Fingerprint(part))
        })
}

#[derive(Clone, Debug, PartialEq)]
pub enum Drift {
    Data {
        before: String,
        after: String,
    },
    Shape {
        before: (usize, usize),
        after: (usize, usize),
    },
    Result {
        before: String,
        after: String,
    },
    Component {
        name: String,
        before: Option<String>,
        after: Option<String>,
    },
}

impl Drift {
    pub fn kind(&self) -> &'static str {
        match self {
            Drift::Data { .. } => "data",
            Drift::Shape { .. } => "shape",
            Drift::Result { .. } => "result",
            Drift::Component { .. } => "component",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub data: Fingerprint,
    pub result: Fingerprint,
    pub shape: (usize, usize),
    pub environment: BTreeMap<String, String>,
}

impl Snapshot {
    pub fn take(source: &Table, result: &Table) -> Self {
        Self {
            data: content(source),
            result: content(result),
            shape: result.shape(),
            environment: environment(),
        }
    }

    pub fn drifts(&self, later: &Snapshot) -> Vec<Drift> {
        let data = (self.data != later.data).then(|| Drift::Data {
            before: self.data.to_string(),
            after: later.data.to_string(),
        });
        let shape = (self.shape != later.shape).then_some(Drift::Shape {
            before: self.shape,
            after: later.shape,
        });
        let result = (self.result != later.result).then(|| Drift::Result {
            before: self.result.to_string(),
            after: later.result.to_string(),
        });
        let names: std::collections::BTreeSet<&String> = self
            .environment
            .keys()
            .chain(later.environment.keys())
            .collect();
        let components = names.into_iter().filter_map(|name| {
            let (before, after) = (self.environment.get(name), later.environment.get(name));
            (before != after).then(|| Drift::Component {
                name: name.clone(),
                before: before.cloned(),
                after: after.cloned(),
            })
        });
        data.into_iter()
            .chain(shape)
            .chain(result)
            .chain(components)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(rows: &[[&str; 2]]) -> Table {
        let mut builder = TableBuilder::new(["city", "sales"]);
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    #[test]
    fn content_follows_every_cell_and_column_name() {
        let base = table(&[["paris", "3"], ["lyon", "8"]]);
        assert_eq!(
            content(&base),
            content(&table(&[["paris", "3"], ["lyon", "8"]]))
        );
        assert_ne!(
            content(&base),
            content(&table(&[["paris", "3"], ["lyon", "9"]]))
        );
        assert_ne!(
            content(&base),
            content(&table(&[["lyon", "8"], ["paris", "3"]]))
        );
        let mut renamed = TableBuilder::new(["town", "sales"]);
        renamed.push_row(["paris", "3"]);
        renamed.push_row(["lyon", "8"]);
        assert_ne!(content(&base), content(&renamed.finish()));
    }

    #[test]
    fn environment_lists_the_engine_and_the_system() {
        let found = environment();
        assert_eq!(found["Sera Desktop engine"], env!("CARGO_PKG_VERSION"));
        assert!(found["System"].contains(std::env::consts::OS));
    }

    #[test]
    fn drifts_name_what_changed_between_two_snapshots() {
        let source = table(&[["paris", "3"], ["lyon", "8"]]);
        let first = Snapshot::take(&source, &source);
        assert!(first.drifts(&first.clone()).is_empty());
        let edited = table(&[["paris", "3"], ["lyon", "8"], ["nice", "5"]]);
        let mut later = Snapshot {
            environment: first.environment.clone(),
            ..Snapshot::take(&edited, &edited)
        };

        later
            .environment
            .insert("Plugin geo".to_owned(), "1.0".to_owned());
        let kinds: Vec<_> = first.drifts(&later).iter().map(Drift::kind).collect();
        assert_eq!(kinds, ["data", "shape", "result", "component"]);
    }
}
