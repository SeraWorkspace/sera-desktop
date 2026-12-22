use crate::{
    pool,
    store::{Column, Table, Validity},
};

pub const BUDGET: usize = 1 << 27;
pub const FLOOR: usize = 1 << 12;
pub const CEILING: usize = 1 << 20;

pub struct Correlations<'a> {
    pub names: Vec<&'a str>,
    pub matrix: Vec<Vec<Option<f64>>>,
    pub sampled: usize,
}

struct Lane<'a>(&'a [f64], &'a Validity);

impl Lane<'_> {
    fn at(&self, row: usize) -> Option<f64> {
        self.1
            .get(row)
            .then(|| self.0[row])
            .filter(|v| v.is_finite())
    }
}

fn pearson(x: &Lane, y: &Lane, rows: &[usize]) -> Option<f64> {
    let pairs: Vec<(f64, f64)> = rows.iter().filter_map(|&r| x.at(r).zip(y.at(r))).collect();
    let n = pairs.len() as f64;
    let (sx, sy) = pairs
        .iter()
        .fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
    let (mx, my) = (sx / n, sy / n);
    let (sxy, sxx, syy) = pairs.iter().fold((0.0, 0.0, 0.0), |(xy, xx, yy), (x, y)| {
        let (dx, dy) = (x - mx, y - my);
        (xy + dx * dy, xx + dx * dx, yy + dy * dy)
    });
    (pairs.len() > 1 && sxx > 0.0 && syy > 0.0).then(|| (sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0))
}

fn sample(rows: usize, pairs: usize) -> Vec<usize> {
    let wanted = (BUDGET / pairs.max(1)).clamp(FLOOR, CEILING);
    (0..rows).step_by(rows.div_ceil(wanted).max(1)).collect()
}

pub fn correlations(table: &Table) -> Correlations<'_> {
    let (names, lanes): (Vec<&str>, Vec<Lane>) = table
        .columns()
        .filter_map(|(name, column)| match column {
            Column::Numeric(values, validity) => Some((name, Lane(values, validity))),
            _ => None,
        })
        .unzip();
    let pairs: Vec<(usize, usize)> = (0..lanes.len())
        .flat_map(|i| (i + 1..lanes.len()).map(move |j| (i, j)))
        .collect();
    let rows = sample(table.shape().0, pairs.len());
    let found = pool::map(&pairs, |&(i, j)| pearson(&lanes[i], &lanes[j], &rows));
    let mut matrix = vec![vec![None; lanes.len()]; lanes.len()];
    (0..lanes.len()).for_each(|i| matrix[i][i] = Some(1.0));
    pairs.iter().zip(found).for_each(|(&(i, j), r)| {
        matrix[i][j] = r;
        matrix[j][i] = r;
    });
    Correlations {
        names,
        matrix,
        sampled: rows.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn measures_linear_relations_between_numeric_columns() {
        let mut builder = TableBuilder::new(["x", "up", "down", "city", "flat"]);
        (0..100).for_each(|i| {
            builder.push_row([
                i.to_string(),
                (2 * i + 1).to_string(),
                (-3 * i).to_string(),
                format!("c{i}"),
                "4".to_string(),
            ])
        });
        let table = builder.finish();
        let found = correlations(&table);
        assert_eq!(found.names, ["x", "up", "down", "flat"]);
        assert_eq!(found.sampled, 100);
        let r = |i: usize, j: usize| found.matrix[i][j].unwrap();
        assert!((r(0, 1) - 1.0).abs() < 1e-12);
        assert!((r(1, 2) + 1.0).abs() < 1e-12);
        assert_eq!(found.matrix[0][3], None);
        assert_eq!(r(3, 3), 1.0);
        assert_eq!(found.matrix[1][0], found.matrix[0][1]);
    }

    #[test]
    fn skips_missing_cells_and_samples_large_tables() {
        let mut builder = TableBuilder::new(["a", "b"]);
        builder.push_row(["1", "2"]);
        builder.push_row(["2", ""]);
        builder.push_row(["3", "6"]);
        builder.push_row(["", "9"]);
        builder.push_row(["5", "10"]);
        let table = builder.finish();
        let found = correlations(&table);
        assert!((found.matrix[0][1].unwrap() - 1.0).abs() < 1e-12);
        assert!(sample(10_000_000, 1).len() <= CEILING);
        assert!(sample(10_000_000, 1_000_000).len() >= FLOOR);
        assert_eq!(sample(10, 5).len(), 10);
    }
}
