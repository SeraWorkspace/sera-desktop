use super::{
    trend::line,
    words::{number, quoted},
    Detector, Frame, Insight,
};

const ID: &str = "change";
const EDGE: usize = 3;
pub const EFFECT: f64 = 2.0;
const BETTER: f64 = 0.7;

pub struct Break {
    pub at: usize,
    pub before: f64,
    pub after: f64,
    pub effect: f64,
    pub error: f64,
}

fn moments(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    (mean, values.iter().map(|v| (v - mean) * (v - mean)).sum())
}

pub fn split(values: &[f64]) -> Option<Break> {
    let n = values.len();

    (EDGE..=n.checked_sub(EDGE)?)
        .map(|at| {
            let (before, left) = moments(&values[..at]);
            let (after, right) = moments(&values[at..]);
            let error = left + right;
            let pooled = (error / (n - 2) as f64).sqrt();

            let effect = if pooled > 0.0 {
                (after - before).abs() / pooled
            } else {
                f64::INFINITY
            };

            Break {
                at,
                before,
                after,
                effect,
                error,
            }
        })
        .min_by(|a, b| a.error.total_cmp(&b.error).then(a.at.cmp(&b.at)))
}

fn residual(values: &[f64]) -> f64 {
    let (slope, start, _) = line(values);

    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let e = v - (start + slope * i as f64);
            e * e
        })
        .sum()
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let Some(time) = frame.timeline() else {
        return Vec::new();
    };

    frame
        .series()
        .iter()
        .filter_map(|s| {
            let found = split(&s.values)?;

            (found.effect >= EFFECT && found.error < residual(&s.values) * BETTER).then(|| {
                let (rows, cited) = time.rows(found.at..s.values.len());
                let effect = found.effect.min(99.0);

                Insight::new(
                    ID,
                    "",
                    &[&time.column, s.name],
                    (effect / 6.0).min(1.0) * 0.9,
                )
                .says(format!(
                    "{} changes level from {}: {} per {} before, {} after ({} deviations apart)",
                    quoted(s.name),
                    time.labels[found.at],
                    number(found.before),
                    time.grain,
                    number(found.after),
                    number(effect),
                ))
                .tested(
                    "Best single split of the series, mean shift over pooled deviation",
                    &[
                        ("mean before", found.before),
                        ("mean after", found.after),
                        ("shift in deviations", effect),
                        ("periods before", found.at as f64),
                        ("periods after", (s.values.len() - found.at) as f64),
                    ],
                )
                .cites(rows, cited)
                .charted(time.chart(s))
            })
        })
        .collect()
}

inventory::submit! { Detector(ID, "Change points", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn finds_where_the_level_moves_but_not_a_steady_line() {
        let stepped: Vec<f64> = (0..20)
            .map(|i| {
                if i < 12 {
                    10.0 + (i % 3) as f64
                } else {
                    40.0 + (i % 2) as f64
                }
            })
            .collect();

        let found = split(&stepped).unwrap();
        assert_eq!(found.at, 12);
        assert!(found.effect > 10.0);

        let data = table(
            &["month", "stepped", "steady"],
            (0..20).map(|i| {
                vec![
                    format!("{}-{:02}-01", 2022 + i / 12, 1 + i % 12),
                    stepped[i].to_string(),
                    (i * 5).to_string(),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);

        assert!(
            found[0].statement.starts_with(
                "`stepped` changes level from 2023-01: 11 per month before, 40.5 after"
            ),
            "{}",
            found[0].statement
        );

        assert_eq!(found[0].cited, 8);
    }
}
