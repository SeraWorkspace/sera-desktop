use super::{
    words::{number, percent, quoted},
    Detector, Frame, Insight,
};

const ID: &str = "trend";
const FIT: f64 = 0.6;
const MOVE: f64 = 0.1;

pub fn line(values: &[f64]) -> (f64, f64, f64) {
    let n = values.len() as f64;
    let mx = (n - 1.0) / 2.0;
    let my = values.iter().sum::<f64>() / n;

    let (sxy, sxx, syy) =
        values
            .iter()
            .enumerate()
            .fold((0.0, 0.0, 0.0), |(xy, xx, yy), (i, y)| {
                let (dx, dy) = (i as f64 - mx, y - my);
                (xy + dx * dy, xx + dx * dx, yy + dy * dy)
            });

    let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };

    let fit = if syy > 0.0 {
        sxy * sxy / (sxx * syy)
    } else {
        0.0
    };

    (slope, my - slope * mx, fit)
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let Some(time) = frame.timeline() else {
        return Vec::new();
    };

    frame
        .series()
        .iter()
        .filter_map(|s| {
            let (slope, start, fit) = line(&s.values);
            let span = slope * (s.values.len() - 1) as f64;
            let level = s.values.iter().map(|v| v.abs()).sum::<f64>() / s.values.len() as f64;
            let moved = if level > 0.0 { span.abs() / level } else { 0.0 };

            (fit >= FIT && moved >= MOVE).then(|| {
                let per = if start.abs() > f64::EPSILON {
                    slope / start.abs()
                } else {
                    0.0
                };

                Insight::new(ID, "", &[&time.column, s.name], fit * moved.min(1.0).sqrt())
                    .says(format!(
                        "{} {} steadily over {}: {}{} per {} on average, {} in all (R² = {})",
                        quoted(s.name),
                        if slope > 0.0 { "rises" } else { "falls" },
                        quoted(&time.column),
                        if slope > 0.0 { "+" } else { "" },
                        number(slope),
                        time.grain,
                        percent(moved),
                        number(fit),
                    ))
                    .tested(
                        "Least-squares line over the calendar series",
                        &[
                            ("slope per period", slope),
                            ("relative slope", per),
                            ("R²", fit),
                            ("periods", s.values.len() as f64),
                        ],
                    )
                    .cites(Vec::new(), frame.rows)
                    .charted(time.chart(s))
            })
        })
        .collect()
}

inventory::submit! { Detector(ID, "Trends", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn fits_a_line_and_reports_steady_moves_only() {
        let (slope, start, fit) = line(&[1.0, 3.0, 5.0, 7.0]);
        assert_eq!((slope, start, fit), (2.0, 1.0, 1.0));

        let data = table(
            &["month", "growing", "flat"],
            (0..48).map(|i| {
                vec![
                    format!("{}-{:02}-01", 2020 + i / 12, 1 + i % 12),
                    (100 + i * 10 + (i % 3)).to_string(),
                    (50 + (i * 7) % 5).to_string(),
                ]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].columns, ["month", "growing"]);

        assert!(
            found[0]
                .statement
                .starts_with("`growing` rises steadily over `month`: +10 per month"),
            "{}",
            found[0].statement
        );

        let chart = found[0].chart.as_ref().unwrap();

        assert_eq!(
            (chart.family.as_str(), chart.grain.as_deref()),
            ("line", Some("month"))
        );
    }
}
