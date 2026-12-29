use crate::{
    shape::Codes,
    store::{Column, Kind, Validity},
};

pub const DAY: f64 = 86_400_000.0;

pub struct Customers {
    pub names: Vec<String>,
    pub rows: Vec<Option<usize>>,
}

impl Customers {
    pub fn of(column: &Column) -> Self {
        let codes = Codes::of(column);
        let names = codes.names();
        let counts = codes.counts();
        let numeric = column.kind() == Kind::Numeric;

        let mut present: Vec<usize> = (0..names.len()).filter(|c| counts[*c] > 0).collect();

        present.sort_by(|a, b| match numeric {
            true => value(&names[*a]).total_cmp(&value(&names[*b])),
            false => names[*a].cmp(&names[*b]),
        });

        let mut place = vec![0; names.len()];

        present
            .iter()
            .enumerate()
            .for_each(|(at, code)| place[*code] = at);

        Self {
            names: present.iter().map(|code| names[*code].clone()).collect(),
            rows: (0..column.len())
                .map(|row| codes.code(row).map(|code| place[code]))
                .collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

fn value(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

pub struct Moments<'a>(&'a [f64], &'a Validity);

impl<'a> Moments<'a> {
    pub fn of(name: &str, column: &'a Column) -> Result<Self, String> {
        match column.ordinals() {
            Some(moments) if column.precision().is_some() => Ok(Self(moments, column.validity())),
            _ => Err(format!("`{name}` holds no dates")),
        }
    }

    pub fn get(&self, row: usize) -> Option<f64> {
        self.1.get(row).then(|| self.0[row])
    }

    pub fn latest(&self) -> Option<f64> {
        (0..self.0.len())
            .filter_map(|row| self.get(row))
            .max_by(f64::total_cmp)
    }
}

pub fn days(span: f64) -> f64 {
    (span / DAY).floor()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::tests::table;

    #[test]
    fn sorts_customers_as_pandas_groups_them() {
        let data = table(
            &["id", "name"],
            &[&["10", "b"], &["9", "a"], &["10", "b"], &["", "c"]],
        );

        let numeric = Customers::of(data.column("id").unwrap());

        assert_eq!(numeric.names, ["9", "10"]);
        assert_eq!(numeric.rows, [Some(1), Some(0), Some(1), None]);

        let text = Customers::of(data.column("name").unwrap());

        assert_eq!(text.names, ["a", "b", "c"]);
    }
}
