use std::ops::RangeInclusive;

use crate::store::{Column, Kind, Table};

use super::ChartSpec;

pub const READABLE: RangeInclusive<usize> = 2..=30;

pub struct Shape {
    pub rows: usize,
    pub categories: Option<usize>,
    pub dated: bool,
    pub optional: usize,
}

pub fn distinct(column: &Column) -> Option<usize> {
    column.dictionary().map(|dictionary| dictionary.len())
}

pub fn readable(table: &Table, name: &str) -> bool {
    table
        .column(name)
        .and_then(distinct)
        .map_or(true, |count| READABLE.contains(&count))
}

impl Shape {
    pub fn of(table: &Table, spec: &ChartSpec) -> Self {
        let bound = || spec.bindings.iter().map(|(_, column)| column.as_str());
        Self {
            rows: table.shape().0,
            categories: spec
                .column("labels")
                .and_then(|name| table.column(name))
                .and_then(distinct),
            dated: bound().any(|name| table.kind(name) == Some(Kind::Date)),
            optional: spec
                .family
                .roles()
                .iter()
                .filter(|role| !role.required() && spec.column(role.name()).is_some())
                .count(),
        }
    }
}
