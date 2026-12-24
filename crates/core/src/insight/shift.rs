use super::{
    change::{split, EFFECT},
    words::{number, quoted},
    Detector, Frame, Insight,
};

const ID: &str = "shift";
const JUMP: f64 = 6.0;
const SCALE: f64 = 1.4826;
const LEVEL: f64 = 0.2;

pub struct Jump {
    pub at: usize,
    pub step: f64,
    pub ratio: f64,
}

pub fn jump(values: &[f64]) -> Option<Jump> {
    let steps: Vec<f64> = values.windows(2).map(|w| w[1] - w[0]).collect();

    if steps.len() < 4 {
        return None;
    }

    let mut sizes: Vec<f64> = steps.iter().map(|s| s.abs()).collect();
    sizes.sort_by(f64::total_cmp);
    let typical = SCALE * sizes[sizes.len() / 2];

    let (at, step) = steps
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()).then(b.0.cmp(&a.0)))?;

    let ratio = if typical > 0.0 {
        step.abs() / typical
    } else {
        f64::INFINITY
    };

    Some(Jump {
        at: at + 1,
        step: *step,
        ratio,
    })
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let Some(time) = frame.timeline() else {
        return Vec::new();
    };

    frame
        .series()
        .iter()
        .filter_map(|s| {
            let found = jump(&s.values)?;
            let level = s.values.iter().map(|v| v.abs()).sum::<f64>() / s.values.len() as f64;
            let lasting = split(&s.values).is_some_and(|b| b.at == found.at && b.effect >= EFFECT);

            (found.ratio >= JUMP && found.step.abs() >= level * LEVEL && !lasting).then(|| {
                let ratio = found.ratio.min(999.0);
                let (rows, cited) = time.rows(found.at - 1..found.at + 1);

                Insight::new(
                    ID,
                    &found.at.to_string(),
                    &[&time.column, s.name],
                    (ratio / 12.0).min(1.0) * 0.85,
                )
                .says(format!(
                    "{} {} by {} from {} to {}, {}× the usual move between periods",
                    quoted(s.name),
                    if found.step > 0.0 { "jumps" } else { "drops" },
                    number(found.step.abs()),
                    time.labels[found.at - 1],
                    time.labels[found.at],
                    number(ratio),
                ))
                .tested(
                    "Largest step between periods over the median absolute step",
                    &[
                        ("step", found.step),
                        ("usual step", found.step.abs() / found.ratio),
                        ("ratio", ratio),
                        ("before", s.values[found.at - 1]),
                        ("after", s.values[found.at]),
                    ],
                )
                .cites(rows, cited)
                .charted(time.chart(s))
            })
        })
        .collect()
}

inventory::submit! { Detector(ID, "Sudden shifts", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn flags_a_one_off_jump_against_the_usual_steps() {
        let values: Vec<f64> = (0..24)
            .map(|i| {
                if i == 13 {
                    400.0
                } else {
                    100.0 + (i % 4) as f64 * 3.0
                }
            })
            .collect();

        let found = jump(&values).unwrap();
        assert_eq!(found.at, 13);
        assert!(found.ratio > 20.0);

        let data = table(
            &["day", "visits"],
            (0..24).map(|i| vec![format!("2024-03-{:02}", i + 1), values[i].to_string()]),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);

        assert!(
            found[0]
                .statement
                .starts_with("`visits` jumps by 300 from 2024-03-13 to 2024-03-14"),
            "{}",
            found[0].statement
        );

        assert_eq!(found[0].cited, 2);

        assert_eq!(
            found[0].chart.as_ref().unwrap().grain.as_deref(),
            Some("day")
        );
    }
}
