use super::{
    words::{counted, percent},
    Detector, Frame, Insight,
};
use crate::profile::duplicates;

const ID: &str = "duplicate";

fn detect(frame: &Frame) -> Vec<Insight> {
    let found = duplicates(frame.table);

    if found.rows == 0 {
        return Vec::new();
    }

    let share = found.rows as f64 / frame.rows as f64;

    vec![Insight::new(ID, "", &[], (0.45 + share * 3.0).min(1.0))
        .says(format!(
            "{} ({}) repeat an earlier row exactly, in {}",
            counted(found.rows, "row"),
            percent(share),
            counted(found.groups, "group"),
        ))
        .tested(
            "Every column hashed, then compared value by value",
            &[
                ("repeated rows", found.rows as f64),
                ("groups", found.groups as f64),
                ("share of rows", share),
                ("unique rows", (frame.rows - found.rows) as f64),
            ],
        )
        .cites(found.sample, found.rows)
        .drawn(
            "bar",
            vec!["Unique rows".into(), "Repeated rows".into()],
            vec![(frame.rows - found.rows) as f64, found.rows as f64],
        )]
}

inventory::submit! { Detector(ID, "Duplicate rows", detect) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insight::tests::table;

    #[test]
    fn counts_rows_that_repeat_an_earlier_one() {
        let data = table(
            &["a", "b"],
            (0..10).map(|i| vec![(i % 8).to_string(), "x".into()]),
        );

        let found = detect(&Frame::new(&data));

        assert_eq!(
            found[0].statement,
            "2 rows (20 %) repeat an earlier row exactly, in 2 groups"
        );

        assert_eq!(found[0].rows, [8, 9]);
        assert_eq!(found[0].figure.as_ref().unwrap().values, [8.0, 2.0]);
        let unique = table(&["a"], (0..10).map(|i| vec![i.to_string()]));
        assert!(detect(&Frame::new(&unique)).is_empty());
    }
}
