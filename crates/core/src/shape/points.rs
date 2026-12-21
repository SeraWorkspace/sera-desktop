use super::{stride, Request, Series, ShapeError, Shaped, Shaper};

pub const BUDGET: usize = 4_000;

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let columns: Vec<_> = request
        .bound()
        .filter(|(_, column)| column.numbers().is_some())
        .collect();
    let rows = columns
        .first()
        .map(|(_, c)| c.len())
        .ok_or_else(|| ShapeError("bind at least one numeric column".into()))?;
    let budget = if request.budget == 0 {
        BUDGET
    } else {
        request.budget
    };
    let step = stride(rows, budget);
    let kept: Vec<usize> = (0..rows)
        .step_by(step)
        .filter(|r| columns.iter().all(|(_, c)| c.validity().get(*r)))
        .collect();
    Ok(columns
        .iter()
        .map(|(role, column)| {
            let numbers = column.numbers().unwrap_or_default();
            (
                (*role).to_owned(),
                Series::Numbers(kept.iter().map(|r| numbers[*r]).collect()),
            )
        })
        .collect())
}

inventory::submit! { Shaper("points", shape) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn strides_to_the_budget_and_drops_incomplete_rows() {
        let mut builder = TableBuilder::new(["a", "b"]);
        (0..10_000).for_each(|i| {
            builder.push_row([
                i.to_string(),
                if i == 10 {
                    String::new()
                } else {
                    (i * 2).to_string()
                },
            ])
        });
        let table = builder.finish();
        let request = Request {
            table: &table,
            bindings: vec![("x", "a"), ("y", "b")],
            aggregate: "sum",
            budget: 1_000,
            detail: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        let Series::Numbers(x) = &shaped[0].1 else {
            panic!()
        };
        assert_eq!(x.len(), 999);
        assert_eq!(&x[..2], &[0.0, 20.0]);
        assert_eq!(shaped[1].0, "y");
    }
}
