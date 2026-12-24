use super::{
    words::{counted, number, percent, quoted},
    Chart, Detector, Frame, Insight,
};
use crate::{profile::spread, store::Column};

const ID: &str = "outlier";
const DRAWN: usize = 4_000;
const SHARE: f64 = 0.05;
const COLUMNS: usize = 4;

fn drawn(column: &Column, outliers: &[u32]) -> Vec<f64> {
    let values = column.numbers().unwrap_or_default();
    let validity = column.validity();
    let step = (values.len() / DRAWN).max(1);

    (0..values.len())
        .step_by(step)
        .chain(outliers.iter().map(|&r| r as usize))
        .filter(|&r| validity.get(r))
        .map(|r| values[r])
        .collect()
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let mut found: Vec<Insight> = frame
        .table
        .columns()
        .filter(|(_, column)| column.numbers().is_some())
        .filter_map(|(name, column)| Some((name, column, spread(column)?)))
        .filter_map(|(name, column, s)| {
            let [q1, median, q3] = s.quartiles;
            let range = q3 - q1;
            let share = s.outliers as f64 / s.count as f64;

            if s.outliers == 0 || range <= 0.0 || share > SHARE {
                return None;
            }

            let reach = ((s.max - q3).max(q1 - s.min) / range).max(0.0);
            let score = ((1.0 + reach).log10() / 2.0).clamp(0.0, 1.0) * (1.0 - share * 4.0);
            let extreme = if s.max - q3 >= q1 - s.min {
                s.max
            } else {
                s.min
            };

            Some(
                Insight::new(ID, "", &[name], score)
                    .says(format!(
                        concat!(
                            "{} has {} ({}), the farthest at {} ",
                            "where most values sit between {} and {}",
                        ),
                        quoted(name),
                        counted(s.outliers, "outlier"),
                        percent(share),
                        number(extreme),
                        number(q1),
                        number(q3),
                    ))
                    .tested(
                        "Tukey fences, 1.5 × IQR",
                        &[
                            ("outliers", s.outliers as f64),
                            ("lower fence", s.fences.0),
                            ("upper fence", s.fences.1),
                            ("median", median),
                            ("farthest", extreme),
                            ("IQRs out", reach),
                        ],
                    )
                    .cites(s.sample.clone(), s.outliers)
                    .charted(Chart::new("histogram", "basic", &[("values", name)]))
                    .drawn("boxplot", Vec::new(), drawn(column, &s.sample)),
            )
        })
        .collect();

    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    found.truncate(COLUMNS);
    found
}

inventory::submit! { Detector(ID, "Outliers", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn reports_far_values_and_skips_heavy_tails() {
        let data = table(
            &["calm", "spike", "wide"],
            (0..200).map(|i| {
                vec![
                    (i % 10).to_string(),
                    if i == 50 {
                        "5000".into()
                    } else {
                        (i % 10).to_string()
                    },
                    if i % 3 == 0 {
                        "900".into()
                    } else {
                        (i % 10).to_string()
                    },
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);
        let spike = &found[0];
        assert_eq!(spike.columns, ["spike"]);
        assert_eq!((spike.rows.clone(), spike.cited), (vec![50], 1));

        assert!(spike
            .statement
            .starts_with("`spike` has 1 outlier (0.5 %), the farthest at 5,000"));

        assert!(spike.score > 0.5);
        assert_eq!(spike.chart.as_ref().unwrap().family, "histogram");
        let figure = spike.figure.as_ref().unwrap();
        assert_eq!(figure.family, "boxplot");
        assert!(figure.values.contains(&5000.0));
    }
}
