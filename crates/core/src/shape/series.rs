use super::{lttb, Request, Series, ShapeError, Shaped, Shaper};

pub const BUDGET: usize = 1_500;

fn label(x: f64) -> String {
    match x.fract() == 0.0 && x.abs() < 1e15 {
        true => format!("{}", x as i64),
        false => format!("{}", (x * 1e4).round() / 1e4),
    }
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let (x, y) = (request.numbers("x")?, request.numbers("y")?);
    let (xs, ys) = (
        x.numbers().unwrap_or_default(),
        y.numbers().unwrap_or_default(),
    );
    let mut points: Vec<(f64, f64)> = (0..xs.len())
        .filter(|r| x.validity().get(*r) && y.validity().get(*r))
        .map(|r| (xs[r], ys[r]))
        .collect();
    if points.windows(2).any(|w| w[0].0 > w[1].0) {
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let budget = if request.budget == 0 {
        BUDGET
    } else {
        request.budget
    };
    let reduced = lttb(&points, budget);
    Ok(vec![
        (
            "labels".into(),
            Series::Labels(reduced.iter().map(|p| label(p.0)).collect()),
        ),
        (
            "values".into(),
            Series::Numbers(reduced.iter().map(|p| p.1).collect()),
        ),
    ])
}

inventory::submit! { Shaper("series", shape) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn sorts_by_x_skips_nulls_and_formats_labels() {
        let mut builder = TableBuilder::new(["t", "v"]);
        [["3", "30"], ["1", "10"], ["2", ""], ["1.5", "15"]]
            .iter()
            .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let request = Request {
            table: &table,
            bindings: vec![("x", "t"), ("y", "v")],
            aggregate: "sum",
            budget: 0,
        };
        let shaped = shape(&request).unwrap();
        assert_eq!(
            shaped[0].1,
            Series::Labels(vec!["1".into(), "1.5".into(), "3".into()])
        );
        assert_eq!(shaped[1].1, Series::Numbers(vec![10.0, 15.0, 30.0]));
    }
}
