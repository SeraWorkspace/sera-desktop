use super::{
    words::{number, quoted},
    Chart, Detector, Frame, Insight, Labels, Lane,
};
use crate::pool;

const ID: &str = "segment";
const MOST: usize = 50;
const EFFECT: f64 = 0.2;
const COLUMNS: usize = 4;

struct Split {
    eta: f64,
    code: u32,
    mean: f64,
    rest: f64,
    size: usize,
}

fn split(frame: &Frame, labels: &Labels, lane: &Lane) -> Option<Split> {
    let groups = labels.dictionary.len();
    let mut sums = vec![(0usize, 0.0f64); groups];
    let (mut n, mut total, mut squares) = (0usize, 0.0f64, 0.0f64);

    frame.sample.iter().for_each(|&row| {
        if let (Some(code), Some(v)) = (labels.at(row), lane.at(row)) {
            let slot = &mut sums[code as usize];
            slot.0 += 1;
            slot.1 += v;
            n += 1;
            total += v;
            squares += v * v;
        }
    });

    let mean = total / n as f64;
    let spread = squares - n as f64 * mean * mean;

    if n < 10 || spread <= f64::EPSILON * squares.max(1.0) {
        return None;
    }

    let between: f64 = sums
        .iter()
        .filter(|(c, _)| *c > 0)
        .map(|(c, s)| {
            let m = s / *c as f64;
            *c as f64 * (m - mean) * (m - mean)
        })
        .sum();

    let (code, (size, sum)) = sums
        .iter()
        .enumerate()
        .filter(|(_, (c, _))| *c > 0 && *c < n)
        .max_by(|a, b| {
            let gap = |(c, s): &(usize, f64)| {
                let m = s / *c as f64;
                let rest = (total - s) / (n - c) as f64;
                (m - rest).abs() * (*c as f64).sqrt()
            };

            gap(a.1).total_cmp(&gap(b.1)).then(b.0.cmp(&a.0))
        })?;

    Some(Split {
        eta: (between / spread).clamp(0.0, 1.0),
        code: code as u32,
        mean: sum / *size as f64,
        rest: (total - sum) / (n - size) as f64,
        size: *size,
    })
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let pairs: Vec<(&Labels, &Lane)> = frame
        .labels
        .iter()
        .filter(|l| (2..=MOST).contains(&l.dictionary.len()))
        .flat_map(|l| frame.numbers.iter().map(move |n| (l, n)))
        .collect();

    let mut found: Vec<_> = pool::map(&pairs, |(labels, lane)| {
        split(frame, labels, lane)
            .filter(|s| s.eta >= EFFECT)
            .map(|s| (*labels, *lane, s))
    })
    .into_iter()
    .flatten()
    .collect();

    found.sort_by(|a, b| b.2.eta.total_cmp(&a.2.eta));
    found.truncate(COLUMNS);

    found
        .into_iter()
        .map(|(labels, lane, s)| {
            let segment = labels.label(s.code);

            let ratio = if s.rest.abs() > f64::EPSILON {
                s.mean / s.rest
            } else {
                f64::NAN
            };

            let compared = match ratio.is_finite() && ratio > 0.0 {
                true => format!("{}× the rest", number(ratio)),
                false => format!("against {} for the rest", number(s.rest)),
            };

            let rows: Vec<u32> = frame
                .sample
                .iter()
                .filter(|&&r| labels.at(r) == Some(s.code))
                .take(super::ROWS)
                .map(|&r| r as u32)
                .collect();

            Insight::new(ID, segment, &[labels.name, lane.name], s.eta)
                .says(format!(
                    "{} drives {}: {} = {} averages {}, {} (η² = {})",
                    quoted(labels.name),
                    quoted(lane.name),
                    labels.name,
                    segment,
                    number(s.mean),
                    compared,
                    number(s.eta),
                ))
                .tested(
                    "Correlation ratio η² (one-way ANOVA)",
                    &[
                        ("η²", s.eta),
                        ("segment mean", s.mean),
                        ("rest mean", s.rest),
                        ("segment rows", s.size as f64),
                        ("rows compared", frame.sample.len() as f64),
                    ],
                )
                .cites(rows, s.size)
                .charted(
                    Chart::new(
                        "bar",
                        "basic",
                        &[("labels", labels.name), ("values", lane.name)],
                    )
                    .aggregate("mean"),
                )
        })
        .collect()
}

inventory::submit! { Detector(ID, "Segments that drive a metric", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn names_the_segment_that_moves_a_metric() {
        let data = table(
            &["region", "shuffled", "revenue"],
            (0..400).map(|i| {
                let region = ["north", "south", "east", "west"][i % 4];

                let revenue = if region == "west" {
                    300 + i % 9
                } else {
                    100 + i % 11
                };

                vec![
                    region.into(),
                    format!("s{}", (i / 4) % 3),
                    revenue.to_string(),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].columns, ["region", "revenue"]);

        assert!(
            found[0]
                .statement
                .starts_with("`region` drives `revenue`: region = west averages 30"),
            "{}",
            found[0].statement
        );

        assert!(found[0].score > 0.9);
        assert_eq!(found[0].cited, 100);
        assert_eq!(found[0].chart.as_ref().unwrap().aggregate, "mean");
    }
}
