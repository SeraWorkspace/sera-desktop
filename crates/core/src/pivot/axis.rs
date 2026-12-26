use crate::{
    shape::{Calendar, Periods},
    store::{date, Column, Validity},
};

pub const EMPTY: u32 = u32::MAX;

pub struct Axis {
    pub labels: Vec<String>,
    pub codes: Vec<u32>,
}

fn spell(n: f64) -> String {
    match n.fract() == 0.0 && n.abs() < 1e15 {
        true => format!("{}", n as i64),
        false => n.to_string(),
    }
}

impl Axis {
    pub fn of(column: &Column, grain: &str) -> Axis {
        let calendar = Calendar {
            grain,
            ..Calendar::default()
        };

        if let Some(coded) = Periods::of(&calendar, column).and_then(|p| p.column(column)) {
            return Self::text(&coded);
        }

        match column {
            Column::Text(..) => Self::text(column),
            Column::Date(values, validity, precision) => {
                Self::ordinal(values, validity, |key| date::format(key, *precision))
            }
            Column::Numeric(values, validity) => Self::ordinal(values, validity, spell),
        }
    }

    fn text(column: &Column) -> Axis {
        let Column::Text(codes, dictionary, validity) = column else {
            return Self::empty(column.len());
        };

        let names: Vec<&str> = dictionary.values().collect();

        let mut order: Vec<u32> = (0..names.len() as u32).collect();
        order.sort_by(|a, b| names[*a as usize].cmp(names[*b as usize]));

        let mut rank = vec![0u32; names.len()];
        order
            .iter()
            .enumerate()
            .for_each(|(at, code)| rank[*code as usize] = at as u32);

        let codes = codes
            .iter()
            .enumerate()
            .map(|(row, code)| match validity.get(row) {
                true => rank[*code as usize],
                false => EMPTY,
            })
            .collect();

        Axis {
            labels: order
                .iter()
                .map(|code| names[*code as usize].to_owned())
                .collect(),
            codes,
        }
    }

    fn ordinal(values: &[f64], validity: &Validity, label: impl Fn(f64) -> String) -> Axis {
        let mut keys: Vec<f64> = (0..values.len())
            .filter(|row| validity.get(*row))
            .map(|row| values[row])
            .collect();

        keys.sort_by(f64::total_cmp);
        keys.dedup();

        let codes = (0..values.len())
            .map(|row| match validity.get(row) {
                true => keys.partition_point(|k| *k < values[row]) as u32,
                false => EMPTY,
            })
            .collect();

        Axis {
            labels: keys.into_iter().map(label).collect(),
            codes,
        }
    }

    fn empty(rows: usize) -> Axis {
        Axis {
            labels: Vec::new(),
            codes: vec![EMPTY; rows],
        }
    }

    pub fn size(&self) -> u64 {
        self.labels.len() as u64
    }
}
