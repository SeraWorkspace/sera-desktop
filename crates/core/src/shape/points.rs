use crate::store::Column;

use super::pivot::Codes;
use super::{stride, Request, Series, ShapeError, Shaped, Shaper};

const COLOR: &str = "color";

fn colored(column: &Column, kept: &[usize]) -> (String, Series) {
    match column.numbers() {
        Some(numbers) => (
            "color_values".into(),
            Series::Numbers(kept.iter().map(|r| numbers[*r]).collect()),
        ),
        None => {
            let codes = Codes::of(column);
            let names = codes.names();
            (
                "categories".into(),
                Series::Labels(
                    kept.iter()
                        .map(|r| codes.code(*r).map(|c| names[c].clone()).unwrap_or_default())
                        .collect(),
                ),
            )
        }
    }
}

pub const BUDGET: usize = 4_000;

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let columns: Vec<_> = request
        .bound()
        .filter(|(role, column)| *role != COLOR && column.numbers().is_some())
        .collect();
    let color = request.optional(COLOR);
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
        .filter(|r| color.map_or(true, |c| c.validity().get(*r)))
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
        .chain(color.map(|column| colored(column, &kept)))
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
            calendar: Default::default(),
            quick: Default::default(),
        };
        let shaped = shape(&request).unwrap();
        let Series::Numbers(x) = &shaped[0].1 else {
            panic!()
        };
        assert_eq!(x.len(), 999);
        assert_eq!(&x[..2], &[0.0, 20.0]);
        assert_eq!(shaped[1].0, "y");
    }

    #[test]
    fn colors_points_by_category_or_number() {
        let mut builder = TableBuilder::new(["a", "b", "c"]);
        builder.push_row(["1".to_string(), "web".to_string(), "10".to_string()]);
        builder.push_row(["2".to_string(), "shop".to_string(), "20".to_string()]);
        let table = builder.finish();
        let colored = |color: &'static str| {
            let request = Request {
                table: &table,
                bindings: vec![("x", "a"), ("y", "c"), ("color", color)],
                aggregate: "sum",
                budget: 0,
                detail: Default::default(),
                calendar: Default::default(),
                quick: Default::default(),
            };
            shape(&request).unwrap()
        };
        let by_text = colored("b");
        assert_eq!(by_text.len(), 3);
        assert_eq!(by_text[2].0, "categories");
        assert_eq!(
            by_text[2].1,
            Series::Labels(vec!["web".into(), "shop".into()])
        );
        assert_eq!(colored("c")[2].0, "color_values");
    }
}
