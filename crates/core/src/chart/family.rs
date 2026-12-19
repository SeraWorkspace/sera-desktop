use crate::store::{Kind, Table};

use super::ChartSpec;

pub struct Role(pub &'static str, pub &'static [Kind], pub bool);

impl Role {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn kinds(&self) -> &'static [Kind] {
        self.1
    }

    pub fn accepts(&self, kind: Kind) -> bool {
        self.1.contains(&kind)
    }

    pub fn required(&self) -> bool {
        self.2
    }
}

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
        let mut taken: Vec<&str> = Vec::new();
        let bindings = self
            .roles()
            .iter()
            .filter_map(|role| {
                let column = role.kinds().iter().find_map(|kind| {
                    table
                        .names()
                        .iter()
                        .map(String::as_str)
                        .find(|c| !taken.contains(c) && table.kind(c) == Some(*kind))
                });
                match (column, role.required()) {
                    (Some(column), _) => {
                        taken.push(column);
                        Some(Some((role.name(), column.to_owned())))
                    }
                    (None, true) => Some(None),
                    (None, false) => None,
                }
            })
            .collect::<Option<Vec<_>>>()?;
        Some(ChartSpec::new(self, bindings))
    }
}

inventory::collect!(Family);
