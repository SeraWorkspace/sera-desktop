use super::{
    trend::line,
    words::{number, quoted},
    Detector, Frame, Insight,
};

const ID: &str = "season";
const STRONG: f64 = 0.5;
const CYCLES: usize = 2;

pub fn autocorrelation(values: &[f64], lag: usize) -> Option<f64> {
    if lag == 0 || values.len() < lag * CYCLES + 1 {
        return None;
    }

    let (slope, start, _) = line(values);

    let rest: Vec<f64> = values
        .iter()
        .enumerate()
        .map(|(i, v)| v - (start + slope * i as f64))
        .collect();

    let spread: f64 = rest.iter().map(|v| v * v).sum();
    let paired: f64 = rest.iter().zip(&rest[lag..]).map(|(a, b)| a * b).sum();
    let n = rest.len() as f64;
    (spread > 0.0).then_some((paired / (n - lag as f64)) / (spread / n))
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let Some(time) = frame.timeline() else {
        return Vec::new();
    };

    frame
        .series()
        .iter()
        .filter_map(|s| {
            let found = autocorrelation(&s.values, time.lag)?;

            (found >= STRONG).then(|| {
                let peak = (0..time.lag)
                    .max_by(|a, b| {
                        let mean = |phase: usize| {
                            let taken: Vec<f64> = s
                                .values
                                .iter()
                                .skip(phase)
                                .step_by(time.lag)
                                .copied()
                                .collect();

                            taken.iter().sum::<f64>() / taken.len() as f64
                        };

                        mean(*a).total_cmp(&mean(*b)).then(b.cmp(a))
                    })
                    .unwrap_or(0);

                Insight::new(ID, "", &[&time.column, s.name], found * 0.95)
                    .says(format!(
                        "{} repeats every {} {}s, peaking around {} (autocorrelation {})",
                        quoted(s.name),
                        time.lag,
                        time.grain,
                        time.labels[peak],
                        number(found),
                    ))
                    .tested(
                        "Autocorrelation of the detrended series at the calendar lag",
                        &[
                            ("autocorrelation", found),
                            ("lag", time.lag as f64),
                            ("cycles", (s.values.len() / time.lag) as f64),
                        ],
                    )
                    .cites(Vec::new(), frame.rows)
                    .charted(time.chart(s))
            })
        })
        .collect()
}

inventory::submit! { Detector(ID, "Seasonality", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn hears_a_yearly_cycle_in_monthly_data() {
        let wave = |i: usize| {
            100.0 + 30.0 * ((i % 12) as f64 / 12.0 * std::f64::consts::TAU).sin() + i as f64
        };

        let values: Vec<f64> = (0..48).map(wave).collect();
        assert!(autocorrelation(&values, 12).unwrap() > 0.8);
        assert!(autocorrelation(&values, 0).is_none());

        let data = table(
            &["month", "sales", "plain"],
            (0..48).map(|i| {
                vec![
                    format!("{}-{:02}-01", 2020 + i / 12, 1 + i % 12),
                    wave(i).to_string(),
                    ((i * 7919) % 31).to_string(),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);

        assert!(
            found[0]
                .statement
                .starts_with("`sales` repeats every 12 months"),
            "{}",
            found[0].statement
        );
    }
}
