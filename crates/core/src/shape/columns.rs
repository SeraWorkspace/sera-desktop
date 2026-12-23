use crate::store::Column;

use super::{stride, Request, Series, ShapeError, Shaped, Shaper};

pub const BUDGET: usize = 4_000;

fn series(column: &Column, rows: &[usize]) -> Series {
    match column.numbers() {
        Some(numbers) => Series::Numbers(rows.iter().map(|r| numbers[*r]).collect()),
        None => Series::Labels(rows.iter().map(|r| column.cell(*r).to_string()).collect()),
    }
}

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let columns: Vec<_> = request.bound().collect();
    let rows = columns
        .first()
        .map(|(_, c)| c.len())
        .ok_or_else(|| ShapeError("bind at least one column".into()))?;
    let budget = match request.budget {
        0 => BUDGET,
        budget => budget,
    };
    let kept: Vec<usize> = (0..rows)
        .step_by(stride(rows, budget))
        .filter(|r| columns.iter().all(|(_, c)| c.validity().get(*r)))
        .collect();
    Ok(columns
        .iter()
        .map(|(role, column)| ((*role).to_owned(), series(column, &kept)))
        .collect())
}

inventory::submit! { Shaper("columns", shape) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Table, TableBuilder};

    fn table() -> Table {
        let mut builder = TableBuilder::new(["region", "sales", "day"]);
        builder.push_row(["north", "3", "2024-01-01"]);
        builder.push_row(["south", "", "2024-01-02"]);
        builder.push_row(["east", "7", "2024-01-03"]);
        builder.finish()
    }

    fn request<'a>(
        table: &'a Table,
        bindings: Vec<(&'a str, &'a str)>,
        budget: usize,
    ) -> Request<'a> {
        Request {
            table,
            bindings,
            aggregate: "sum",
            budget,
            detail: Default::default(),
            calendar: Default::default(),
            quick: Default::default(),
        }
    }

    #[test]
    fn keeps_rows_where_every_bound_column_has_a_value() {
        let table = table();
        let shaped = shape(&request(
            &table,
            vec![("labels", "region"), ("values", "sales")],
            0,
        ))
        .unwrap();
        assert_eq!(
            shaped,
            vec![
                (
                    "labels".into(),
                    Series::Labels(vec!["north".into(), "east".into()])
                ),
                ("values".into(), Series::Numbers(vec![3.0, 7.0])),
            ]
        );
    }

    #[test]
    fn writes_dates_as_text_and_strides_to_the_budget() {
        let table = table();
        let shaped = shape(&request(&table, vec![("start", "day")], 2)).unwrap();
        assert_eq!(
            shaped,
            vec![(
                "start".into(),
                Series::Labels(vec!["2024-01-01".into(), "2024-01-03".into()])
            )]
        );
    }

    #[test]
    fn needs_a_bound_column() {
        let table = table();
        assert!(shape(&request(&table, vec![("values", "missing")], 0)).is_err());
    }
}
