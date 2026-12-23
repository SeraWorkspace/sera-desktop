use std::ops::RangeInclusive;

use crate::{
    shape::ROWS,
    store::{Column, Kind, Table},
};

use super::{plan::COLUMNS, Family, Form, Param, Purpose};

pub const READABLE: RangeInclusive<usize> = 2..=30;

const READABILITY: [(RangeInclusive<usize>, i32); 3] =
    [(READABLE, 50), (31..=60, 20), (0..=usize::MAX, -30)];

const DEPTHS: [(&str, i32); 2] = [("3d", -15), ("map", -25)];

const SAMPLED: i32 = -40;

const LABELLED: [Purpose; 2] = [Purpose::Category, Purpose::Axis];

pub struct Fit {
    pub rows: usize,
    pub categories: Option<usize>,
    pub dated: bool,
    pub ordered: bool,
    pub unordered: bool,
    pub points: bool,
    pub lone: bool,
    pub optional: usize,
    pub bound: usize,
    pub variants: usize,
    pub lineage: usize,
    pub depth: i32,
    pub sampled: bool,
}

type Rate = fn(&Fit) -> i32;

const RATES: [Rate; 8] = [
    readability,
    chronology,
    scatter,
    spread,
    prominence,
    parsimony,
    depth,
    sampling,
];

fn readability(fit: &Fit) -> i32 {
    fit.categories.map_or(0, |count| {
        READABILITY
            .iter()
            .find(|(range, _)| range.contains(&count))
            .map_or(0, |(_, score)| *score)
    })
}

fn chronology(fit: &Fit) -> i32 {
    match (fit.dated, fit.ordered, fit.unordered) {
        (true, true, _) => 70,
        (true, false, _) => 20,
        (false, _, true) => -20,
        _ => 0,
    }
}

fn scatter(fit: &Fit) -> i32 {
    match fit.points {
        true => 40 + 5 * fit.optional as i32,
        false => 0,
    }
}

fn spread(fit: &Fit) -> i32 {
    match (fit.lone, fit.rows) {
        (true, 30..) => 30,
        (true, _) => 5,
        _ => 0,
    }
}

fn prominence(fit: &Fit) -> i32 {
    fit.variants.min(12) as i32 + 3 * fit.lineage.min(6) as i32
}

fn parsimony(fit: &Fit) -> i32 {
    -5 * fit.bound.saturating_sub(2) as i32
}

fn depth(fit: &Fit) -> i32 {
    fit.depth
}

fn sampling(fit: &Fit) -> i32 {
    match fit.sampled {
        true => SAMPLED,
        false => 0,
    }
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

impl Fit {
    pub fn of(
        table: &Table,
        family: &Family,
        params: &[Param],
        bindings: &[(String, String)],
        shaper: &str,
    ) -> Self {
        let bound: Vec<(&Param, &str, Option<Kind>)> = bindings
            .iter()
            .filter_map(|(key, column)| {
                let name = super::plan::base(key);
                let param = params.iter().find(|p| p.name == name)?;
                Some((param, column.as_str(), table.kind(column)))
            })
            .collect();
        let has = |purpose: Purpose, kind: Kind| {
            bound
                .iter()
                .any(|(p, _, k)| p.purpose == purpose && *k == Some(kind))
        };
        let rows = table.shape().0;
        Self {
            rows,
            categories: bound
                .iter()
                .filter(|(p, _, k)| LABELLED.contains(&p.purpose) && *k == Some(Kind::Categorical))
                .find_map(|(_, column, _)| table.column(column).and_then(distinct)),
            dated: bound.iter().any(|(_, _, k)| *k == Some(Kind::Date)),
            ordered: params.iter().any(|p| p.purpose == Purpose::Axis),
            unordered: has(Purpose::Axis, Kind::Categorical),
            points: bound.iter().any(|(p, _, k)| {
                p.purpose == Purpose::Axis && p.form == Form::Numbers && *k == Some(Kind::Numeric)
            }) && has(Purpose::Measure, Kind::Numeric),
            lone: bound.len() == 1 && bound[0].0.purpose == Purpose::Measure,
            optional: bound.iter().filter(|(p, _, _)| !p.required).count(),
            bound: bound.len(),
            variants: family.variants.len(),
            lineage: family.lineage,
            depth: DEPTHS
                .iter()
                .find(|(kind, _)| *kind == family.kind)
                .map_or(0, |(_, score)| *score),
            sampled: shaper == COLUMNS && rows > ROWS,
        }
    }

    pub fn score(&self) -> i32 {
        RATES.iter().map(|rate| rate(self)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit() -> Fit {
        Fit {
            rows: 100,
            categories: None,
            dated: false,
            ordered: false,
            unordered: false,
            points: false,
            lone: false,
            optional: 0,
            bound: 0,
            variants: 0,
            lineage: 0,
            depth: 0,
            sampled: false,
        }
    }

    #[test]
    fn readable_categories_and_dates_on_an_axis_score_highest() {
        let bars = Fit {
            categories: Some(5),
            ..fit()
        };
        let crowded = Fit {
            categories: Some(400),
            ..fit()
        };
        let trend = Fit {
            dated: true,
            ordered: true,
            ..fit()
        };
        assert!(trend.score() > bars.score() && bars.score() > crowded.score());
        let deep = Fit {
            categories: Some(5),
            depth: -15,
            ..fit()
        };
        assert!(bars.score() > deep.score());
        let lone = Fit {
            lone: true,
            ..fit()
        };
        assert_eq!(lone.score(), 30);
        let sampled = Fit {
            sampled: true,
            ..bars
        };
        assert_eq!(sampled.score(), bars.score() + SAMPLED);
    }
}
