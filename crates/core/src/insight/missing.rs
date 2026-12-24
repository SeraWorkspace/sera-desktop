use std::collections::HashMap;

use super::{
    words::{counted, percent, quoted},
    Detector, Frame, Insight,
};
use crate::{pool, store::Column};

const ID: &str = "missing";
const WIDEST: usize = 64;
const SHARE: f64 = 0.01;
const PATTERNS: usize = 2;
const MINIMUM: usize = 1 << 15;

fn patterns(columns: &[&Column], rows: usize) -> HashMap<u64, usize> {
    let size = rows.div_ceil(pool::threads()).max(MINIMUM);
    let ranges: Vec<usize> = (0..rows).step_by(size).collect();

    pool::map(&ranges, |&start| {
        let mut found: HashMap<u64, usize> = HashMap::new();

        (start..(start + size).min(rows)).for_each(|row| {
            let mask = columns
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.validity().get(row))
                .fold(0u64, |m, (i, _)| m | 1 << i);

            if mask != 0 {
                *found.entry(mask).or_default() += 1;
            }
        });

        found
    })
    .into_iter()
    .fold(HashMap::new(), |mut total, part| {
        part.into_iter()
            .for_each(|(k, v)| *total.entry(k).or_default() += v);
        total
    })
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let gaps: Vec<(&str, &Column)> = frame
        .table
        .columns()
        .filter(|(_, c)| c.validity().nulls() > 0)
        .take(WIDEST)
        .collect();

    if gaps.is_empty() || frame.rows == 0 {
        return Vec::new();
    }

    let columns: Vec<&Column> = gaps.iter().map(|(_, c)| *c).collect();
    let mut found: Vec<(u64, usize)> = patterns(&columns, frame.rows).into_iter().collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let labels: Vec<String> = gaps.iter().map(|(n, _)| n.to_string()).collect();

    let shares: Vec<f64> = columns
        .iter()
        .map(|c| (c.validity().nulls() as f64 / frame.rows as f64 * 1000.0).round() / 10.0)
        .collect();

    found
        .into_iter()
        .filter(|(_, n)| *n as f64 >= frame.rows as f64 * SHARE)
        .take(PATTERNS)
        .map(|(mask, n)| {
            let named: Vec<&str> = (0..gaps.len())
                .filter(|i| mask >> i & 1 == 1)
                .map(|i| gaps[i].0)
                .collect();

            let share = n as f64 / frame.rows as f64;

            let together = match named.len() {
                1 if n == 1 => format!("misses {}", quoted(named[0])),
                1 => format!("miss {}", quoted(named[0])),
                2 => format!(
                    "miss {} and {} together",
                    quoted(named[0]),
                    quoted(named[1])
                ),
                k => format!(
                    "miss {} and {} other columns together",
                    quoted(named[0]),
                    k - 1
                ),
            };

            let rows: Vec<u32> = (0..frame.rows)
                .filter(|&row| {
                    columns
                        .iter()
                        .enumerate()
                        .all(|(i, c)| c.validity().get(row) != (mask >> i & 1 == 1))
                })
                .take(super::ROWS)
                .map(|r| r as u32)
                .collect();

            Insight::new(
                ID,
                &mask.to_string(),
                &named,
                (0.3 + share * 1.5 + named.len() as f64 * 0.05).min(1.0),
            )
            .says(format!(
                "{} ({}) {together}",
                counted(n, "row"),
                percent(share)
            ))
            .tested(
                "Rows grouped by the set of columns they miss",
                &[
                    ("rows with this pattern", n as f64),
                    ("share of rows", share),
                    ("columns in the pattern", named.len() as f64),
                    ("columns with gaps", gaps.len() as f64),
                ],
            )
            .cites(rows, n)
            .drawn("bar", labels.clone(), shares.clone())
        })
        .collect()
}

inventory::submit! { Detector(ID, "Missing-data patterns", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn groups_rows_by_the_columns_they_miss() {
        let data = table(
            &["id", "email", "phone", "note"],
            (0..100).map(|i| {
                let blank = |hit: bool, v: String| if hit { String::new() } else { v };

                vec![
                    i.to_string(),
                    blank(i % 10 == 0, format!("e{i}")),
                    blank(i % 10 == 0, format!("p{i}")),
                    blank(i == 7, "x".into()),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 2);

        assert_eq!(
            found[0].statement,
            "10 rows (10 %) miss `email` and `phone` together"
        );

        assert_eq!(found[0].rows[..3], [0, 10, 20]);
        assert_eq!(found[1].statement, "1 row (1 %) misses `note`");
        let figure = found[0].figure.as_ref().unwrap();
        assert_eq!((figure.labels.len(), figure.values[0]), (3, 10.0));
    }
}
