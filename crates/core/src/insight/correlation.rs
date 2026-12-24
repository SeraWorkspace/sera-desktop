use super::{
    words::{number, quoted},
    Chart, Detector, Frame, Insight,
};
use crate::profile::correlations;

const ID: &str = "correlation";
const STRONG: f64 = 0.7;
const PAIRS: usize = 5;

fn detect(frame: &Frame) -> Vec<Insight> {
    if frame.numbers.len() < 2 {
        return Vec::new();
    }

    let found = correlations(frame.table);

    let mut pairs: Vec<(usize, usize, f64)> = (0..found.names.len())
        .flat_map(|i| (i + 1..found.names.len()).map(move |j| (i, j)))
        .filter_map(|(i, j)| Some((i, j, found.matrix[i][j]?)))
        .filter(|(_, _, r)| r.abs() >= STRONG)
        .collect();

    pairs.sort_by(|a, b| {
        b.2.abs()
            .total_cmp(&a.2.abs())
            .then((a.0, a.1).cmp(&(b.0, b.1)))
    });

    pairs.truncate(PAIRS);

    pairs
        .into_iter()
        .map(|(i, j, r)| {
            let (a, b) = (found.names[i], found.names[j]);

            let how = match (r >= 0.0, r.abs() >= 0.9) {
                (true, true) => "rise and fall together",
                (true, false) => "tend to rise together",
                (false, true) => "move in opposite directions",
                (false, false) => "tend to move in opposite directions",
            };

            Insight::new(ID, "", &[a, b], r.abs())
                .says(format!(
                    "{} and {} {how} (r = {})",
                    quoted(a),
                    quoted(b),
                    number(r)
                ))
                .tested(
                    "Pearson correlation",
                    &[
                        ("r", r),
                        ("r²", r * r),
                        ("rows compared", found.sampled as f64),
                    ],
                )
                .cites(Vec::new(), found.sampled)
                .charted(Chart::new("scatter", "basic", &[("x", a), ("y", b)]))
        })
        .collect()
}

inventory::submit! { Detector(ID, "Strong correlations", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn keeps_only_strong_pairs_strongest_first() {
        let data = table(
            &["x", "double", "inverse", "noise"],
            (0..100).map(|i| {
                vec![
                    i.to_string(),
                    (2 * i + (i % 7) * 9).to_string(),
                    (-i).to_string(),
                    ((i * 7919) % 13).to_string(),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found[0].columns, ["x", "inverse"]);

        assert_eq!(
            found[0].statement,
            "`x` and `inverse` move in opposite directions (r = -1)"
        );

        assert!(found
            .iter()
            .all(|i| !i.columns.contains(&"noise".to_string())));

        assert_eq!(found[0].chart.as_ref().unwrap().bindings["y"], "inverse");
    }
}
