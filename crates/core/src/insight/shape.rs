use super::{
    words::{number, quoted},
    Chart, Detector, Frame, Insight, Lane,
};

const ID: &str = "shape";
const SKEW: f64 = 2.0;
const FEWEST: usize = 20;

fn moments(frame: &Frame, lane: &Lane) -> Option<(f64, f64, f64, usize)> {
    let values: Vec<f64> = frame.sample.iter().filter_map(|&r| lane.at(r)).collect();
    let n = values.len();

    if n < FEWEST {
        return None;
    }

    let mean = values.iter().sum::<f64>() / n as f64;

    let (m2, m3) = values.iter().fold((0.0, 0.0), |(a, b), v| {
        let d = v - mean;
        (a + d * d, b + d * d * d)
    });

    let (m2, m3) = (m2 / n as f64, m3 / n as f64);
    let mut sorted = values;
    let at = n / 2;
    let median = *sorted.select_nth_unstable_by(at, f64::total_cmp).1;
    (m2 > 0.0).then(|| (m3 / m2.powf(1.5), mean, median, n))
}

fn constant(frame: &Frame) -> Vec<Insight> {
    let numbers = frame.numbers.iter().filter_map(|lane| {
        let mut present = (0..frame.rows).filter_map(|r| lane.at(r));
        let first = present.next()?;

        present
            .all(|v| v == first)
            .then(|| (lane.name, number(first)))
    });

    let labels = frame
        .labels
        .iter()
        .filter(|l| l.dictionary.len() == 1)
        .map(|l| (l.name, l.label(0).to_string()));

    numbers
        .chain(labels)
        .filter(|_| frame.rows > 1)
        .map(|(name, value)| {
            Insight::new(ID, "constant", &[name], 0.55)
                .says(format!(
                    "{} holds a single value, {value}, in every filled row",
                    quoted(name)
                ))
                .tested("Distinct values", &[("distinct values", 1.0)])
                .cites(Vec::new(), frame.rows)
        })
        .collect()
}

fn skewed(frame: &Frame) -> Vec<Insight> {
    frame
        .numbers
        .iter()
        .filter_map(|lane| Some((lane, moments(frame, lane)?)))
        .filter(|(_, (skew, ..))| skew.abs() >= SKEW)
        .map(|(lane, (skew, mean, median, n))| {
            Insight::new(ID, "skew", &[lane.name], (0.3 + skew.abs() / 12.0).min(0.8))
                .says(format!(
                    "{} is {}-skewed: the median {} sits far {} the mean {} (skewness {})",
                    quoted(lane.name),
                    if skew > 0.0 { "right" } else { "left" },
                    number(median),
                    if skew > 0.0 { "below" } else { "above" },
                    number(mean),
                    number(skew),
                ))
                .tested(
                    "Sample skewness",
                    &[
                        ("skewness", skew),
                        ("mean", mean),
                        ("median", median),
                        ("rows compared", n as f64),
                    ],
                )
                .cites(Vec::new(), n)
                .charted(Chart::new("histogram", "basic", &[("values", lane.name)]))
        })
        .collect()
}

fn detect(frame: &Frame) -> Vec<Insight> {
    constant(frame).into_iter().chain(skewed(frame)).collect()
}

inventory::submit! { Detector(ID, "Skewed or constant columns", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn spots_constant_and_lopsided_columns() {
        let data = table(
            &["country", "fee", "income", "even"],
            (0..200).map(|i| {
                vec![
                    "FR".into(),
                    "5".into(),
                    if i % 20 == 0 {
                        (10_000 + i).to_string()
                    } else {
                        (20 + i % 7).to_string()
                    },
                    (i % 50).to_string(),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        let said: Vec<&str> = found.iter().map(|i| i.statement.as_str()).collect();

        assert!(
            said.contains(&"`fee` holds a single value, 5, in every filled row"),
            "{said:?}"
        );

        assert!(said.contains(&"`country` holds a single value, FR, in every filled row"));

        assert!(said
            .iter()
            .any(|s| s.starts_with("`income` is right-skewed")));

        assert_eq!(found.len(), 3);
    }
}
