use std::collections::HashMap;

use crate::store::{Kind, Table};

use super::Process;

pub type Condition = (String, String, String);

pub struct Selection {
    pub rows: Vec<bool>,
    pub columns: Vec<bool>,
    pub kinds: Vec<Option<Kind>>,
    pub order: Vec<(usize, bool)>,
    pub prepared: HashMap<Condition, Vec<bool>>,
    pub derived: Vec<Process>,
    names: Vec<String>,
}

impl Selection {
    pub fn all(table: &Table) -> Self {
        let (rows, width) = table.shape();
        Self {
            rows: vec![true; rows],
            columns: vec![true; width],
            kinds: vec![None; width],
            order: Vec::new(),
            prepared: HashMap::new(),
            derived: Vec::new(),
            names: table.names().to_vec(),
        }
    }

    pub fn column(&self, name: &str) -> Result<usize, String> {
        self.names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| format!("no column named {name}"))
    }

    pub fn kept_rows(&self) -> Option<Vec<u32>> {
        match self.rows.iter().all(|kept| *kept) && self.order.is_empty() {
            true => None,
            false => Some(
                self.rows
                    .iter()
                    .enumerate()
                    .filter(|(_, kept)| **kept)
                    .map(|(row, _)| row as u32)
                    .collect(),
            ),
        }
    }

    pub fn kept_columns(&self) -> Vec<usize> {
        self.columns
            .iter()
            .enumerate()
            .filter(|(_, kept)| **kept)
            .map(|(column, _)| column)
            .collect()
    }

    pub fn casts(&self) -> Vec<(usize, Kind)> {
        self.kept_columns()
            .iter()
            .enumerate()
            .filter_map(|(at, column)| self.kinds[*column].map(|kind| (at, kind)))
            .collect()
    }

    pub fn is_everything(&self) -> bool {
        self.rows.iter().chain(&self.columns).all(|kept| *kept)
            && self.kinds.iter().all(Option::is_none)
            && self.order.is_empty()
            && self.derived.is_empty()
    }
}
