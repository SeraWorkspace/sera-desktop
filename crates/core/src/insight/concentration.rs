use super::{
    words::{number, percent, quoted},
    Chart, Detector, Frame, Insight, Labels, Lane,
};
use crate::pool;

const ID: &str = "concentration";
const FEWEST: usize = 5;
const MOST: usize = 100_000;
const HOLD: f64 = 0.8;
const SHARE: f64 = 0.2;
const COLUMNS: usize = 3;
const SHOWN: usize = 8;

struct Totals {
    order: Vec<(u32, f64)>,
    total: f64,
}

impl Totals {
    fn of(labels: &Labels, lane: Option<&Lane>, rows: usize) -> Option<Self> {
        let mut sums = vec![0.0; labels.dictionary.len()];

        for row in 0..rows {
            let Some(code) = labels.at(row) else { continue };

            let value = match lane {
                Some(lane) => match lane.at(row) {
                    Some(v) if v < 0.0 => return None,
                    Some(v) => v,
                    None => continue,
                },
                None => 1.0,
            };

            sums[code as usize] += value;
        }

        let total: f64 = sums.iter().sum();

        let mut order: Vec<(u32, f64)> = sums
            .into_iter()
            .enumerate()
            .filter(|(_, s)| *s > 0.0)
            .map(|(c, s)| (c as u32, s))
            .collect();

        order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        (total > 0.0 && order.len() >= FEWEST).then_some(Self { order, total })
    }

    fn head(&self) -> usize {
        let mut held = 0.0;

        self.order
            .iter()
            .position(|(_, s)| {
                held += s;
                held >= self.total * HOLD
            })
            .map_or(self.order.len(), |at| at + 1)
    }
}

fn detect(frame: &Frame) -> Vec<Insight> {
    let candidates: Vec<(&Labels, Option<&Lane>)> = frame
        .labels
        .iter()
        .filter(|l| {
            (FEWEST..=MOST).contains(&l.dictionary.len()) && l.dictionary.len() * 2 <= frame.rows
        })
        .flat_map(|l| {
            std::iter::once(None)
                .chain(frame.numbers.iter().map(Some))
                .map(move |lane| (l, lane))
        })
        .collect();

    let measured = pool::map(&candidates, |&(labels, lane)| {
        let totals = Totals::of(labels, lane, frame.rows)?;
        let head = totals.head();
        let share = head as f64 / totals.order.len() as f64;
        (share <= SHARE).then_some((labels, lane, totals, head, share))
    });

    let mut best: Vec<_> = measured.into_iter().flatten().collect();
    best.sort_by(|a, b| a.4.total_cmp(&b.4));
    let mut seen: Vec<&str> = Vec::new();

    best.retain(|m| {
        let fresh = !seen.contains(&m.0.name);
        fresh.then(|| seen.push(m.0.name));
        fresh
    });

    best.truncate(COLUMNS);

    best.into_iter()
        .map(|(labels, lane, totals, head, share)| {
            let name = labels.name;
            let measure = lane.map_or("rows".to_string(), |l| quoted(l.name));

            let leaders: Vec<&str> = totals
                .order
                .iter()
                .take(3.min(head))
                .map(|(c, _)| labels.label(*c))
                .collect();

            let columns: Vec<&str> = std::iter::once(name).chain(lane.map(|l| l.name)).collect();
            let topic = lane.map_or("rows", |l| l.name);
            let shown = &totals.order[..SHOWN.min(totals.order.len())];
            let rest = totals.total - shown.iter().map(|(_, s)| s).sum::<f64>();

            let bars: Vec<(String, f64)> = shown
                .iter()
                .map(|&(c, s)| (labels.label(c).to_string(), s))
                .chain((rest > 0.0).then(|| ("Other".to_string(), rest)))
                .collect();

            let rows: Vec<u32> = (0..frame.rows)
                .filter(|&r| labels.at(r) == Some(totals.order[0].0))
                .take(super::ROWS)
                .map(|r| r as u32)
                .collect();

            let held: f64 = totals.order[..head].iter().map(|(_, s)| s).sum();

            let insight = Insight::new(ID, topic, &columns, 0.5 + (SHARE - share) / SHARE * 0.5)
                .says(format!(
                    "{} of {} values of {} ({}) hold {} of {}, led by {}",
                    number(head as f64),
                    number(totals.order.len() as f64),
                    quoted(name),
                    percent(share),
                    percent(held / totals.total),
                    measure,
                    leaders.join(", "),
                ))
                .tested(
                    "Pareto concentration, 80 % of the total",
                    &[
                        ("values holding 80 %", head as f64),
                        ("distinct values", totals.order.len() as f64),
                        ("share of values", share),
                        ("total", totals.total),
                        ("top value", totals.order[0].1),
                    ],
                )
                .cites(rows, frame.rows)
                .drawn(
                    "bar",
                    bars.iter().map(|(l, _)| l.clone()).collect(),
                    bars.iter().map(|(_, v)| *v).collect(),
                );

            match lane {
                Some(l) => insight.charted(Chart::new(
                    "bar",
                    "basic",
                    &[("labels", name), ("values", l.name)],
                )),
                None => insight,
            }
        })
        .collect()
}

inventory::submit! { Detector(ID, "Concentration (Pareto)", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn finds_the_few_values_that_hold_most_of_a_total() {
        let data = table(
            &["customer", "revenue", "even"],
            (0..300).map(|i| {
                let customer = if i % 10 < 8 {
                    format!("big{}", i % 2)
                } else {
                    format!("c{}", i % 40)
                };

                vec![customer, "10".into(), format!("e{}", i % 30)]
            }),
        );

        let found = detect(&Frame::new(&data));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].columns[0], "customer");

        assert!(
            found[0].statement.contains("led by big0, big1"),
            "{}",
            found[0].statement
        );

        let figure = found[0].figure.as_ref().unwrap();

        assert_eq!(
            (figure.family.as_str(), figure.labels[0].as_str()),
            ("bar", "big0")
        );

        assert_eq!(figure.labels.len(), 9);
        assert_eq!(figure.labels.last().map(String::as_str), Some("Other"));
        assert_eq!(figure.values.iter().sum::<f64>(), 300.0);
    }
}
