use crate::store::{Kind, Table};

use super::{fit, ChartSpec, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Required,
    Optional,
    Manual,
}

pub struct Role(pub &'static str, pub &'static [Kind], pub Need);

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
        self.2 == Need::Required
    }

    pub fn manual(&self) -> bool {
        self.2 == Need::Manual
    }
}

pub struct Score(pub fn(&Shape) -> i32, pub i32);

impl Score {
    pub fn of(&self, shape: &Shape) -> i32 {
        (self.0)(shape) + self.1
    }
}

pub struct Family(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static [Role],
    pub Score,
);

impl Family {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn shaper(&self) -> &'static str {
        self.2
    }

    pub fn roles(&self) -> &'static [Role] {
        self.3
    }

    pub fn score(&self, shape: &Shape) -> i32 {
        self.4.of(shape)
    }

    pub fn bind(&'static self, table: &Table) -> Option<ChartSpec> {
        let mut taken: Vec<&str> = Vec::new();
        let bindings = self
            .roles()
            .iter()
            .filter(|role| !role.manual())
            .filter_map(|role| {
                let column = role.kinds().iter().find_map(|kind| {
                    table
                        .names()
                        .iter()
                        .map(String::as_str)
                        .filter(|c| !taken.contains(c) && table.kind(c) == Some(*kind))
                        .min_by_key(|c| !fit::readable(table, c))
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
