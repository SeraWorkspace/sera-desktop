use std::fmt;

use crate::store::{Column, Table};

use super::{Calculation, Calendar, Detail, Quick};

#[derive(Debug, PartialEq, Eq)]
pub struct ShapeError(pub String);

impl fmt::Display for ShapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ShapeError {}

pub struct Request<'a> {
    pub table: &'a Table,
    pub bindings: Vec<(&'a str, &'a str)>,
    pub aggregate: &'a str,
    pub budget: usize,
    pub detail: Detail,
    pub calendar: Calendar<'a>,
    pub quick: Quick<'a>,
}

impl<'a> Request<'a> {
    pub fn optional(&self, role: &str) -> Option<&'a Column> {
        self.bindings
            .iter()
            .find(|(r, c)| *r == role && !c.is_empty())
            .and_then(|(_, column)| self.table.column(column))
    }

    pub fn column(&self, role: &str) -> Result<&'a Column, ShapeError> {
        self.optional(role)
            .ok_or_else(|| ShapeError(format!("bind a column to {role}")))
    }

    pub fn numbers(&self, role: &str) -> Result<&'a Column, ShapeError> {
        let column = self.column(role)?;
        column
            .numbers()
            .map(|_| column)
            .ok_or_else(|| ShapeError(format!("{role} needs a numeric column")))
    }

    pub fn ordinals(&self, role: &str) -> Result<&'a Column, ShapeError> {
        let column = self.column(role)?;
        column
            .ordinals()
            .map(|_| column)
            .ok_or_else(|| ShapeError(format!("{role} needs a numeric or date column")))
    }

    pub fn calculation(&self) -> Option<&'static Calculation> {
        Calculation::find(self.quick.id)
    }

    pub fn bound(&self) -> impl Iterator<Item = (&'a str, &'a Column)> + '_ {
        self.bindings
            .iter()
            .filter_map(|(role, name)| self.table.column(name).map(|c| (*role, c)))
    }
}
