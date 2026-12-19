use crate::store::Table;

pub struct Selection {
    pub rows: Vec<bool>,
    pub columns: Vec<bool>,
    names: Vec<String>,
}

impl Selection {
    pub fn all(table: &Table) -> Self {
        let (rows, width) = table.shape();
        Self {
            rows: vec![true; rows],
            columns: vec![true; width],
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
        match self.rows.iter().all(|kept| *kept) {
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

    pub fn is_everything(&self) -> bool {
        self.rows.iter().chain(&self.columns).all(|kept| *kept)
    }
}
