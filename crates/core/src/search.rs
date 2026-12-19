use crate::store::{Cell, Column, Table};

pub struct Found {
    pub count: usize,
    pub rows: Vec<u32>,
}

fn matches(column: &Column, needle: &str, number: Option<f64>) -> Option<Vec<bool>> {
    let validity = column.validity();
    match column {
        Column::Text(codes, dictionary, _) => {
            let hits: Vec<bool> = dictionary
                .values()
                .map(|value| value.to_lowercase().contains(needle))
                .collect();
            Some(
                codes
                    .iter()
                    .enumerate()
                    .map(|(row, code)| validity.get(row) && hits[*code as usize])
                    .collect(),
            )
        }
        Column::Numeric(values, _) => number.map(|wanted| {
            values
                .iter()
                .enumerate()
                .map(|(row, v)| validity.get(row) && *v == wanted)
                .collect()
        }),
        Column::Date(..) => needle
            .bytes()
            .all(|b| b.is_ascii_digit() || b"-:/. ".contains(&b))
            .then(|| {
                (0..column.len())
                    .map(|row| validity.get(row) && column.cell(row).to_string().contains(needle))
                    .collect()
            }),
    }
}

pub fn search(table: &Table, query: &str, limit: usize) -> Found {
    let needle = query.trim().to_lowercase();
    let (rows, _) = table.shape();
    if needle.is_empty() {
        return Found {
            count: 0,
            rows: Vec::new(),
        };
    }
    let number = match Cell::parse(&needle) {
        Cell::Number(n) => Some(n),
        _ => None,
    };
    let masks: Vec<Vec<bool>> = std::thread::scope(|scope| {
        let handles: Vec<_> = table
            .columns()
            .map(|(_, column)| {
                let needle = needle.as_str();
                scope.spawn(move || matches(column, needle, number))
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().expect("a search thread panicked"))
            .collect()
    });
    let hits = (0..rows).filter(|row| masks.iter().any(|mask| mask[*row]));
    let mut found = Found {
        count: 0,
        rows: Vec::new(),
    };
    hits.for_each(|row| {
        found.count += 1;
        if found.rows.len() < limit {
            found.rows.push(row as u32);
        }
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn finds_text_without_case_numbers_by_value_and_dates_by_prefix() {
        let mut builder = TableBuilder::new(["city", "sales", "day"]);
        [
            ["Paris", "4.5", "2025-01-02"],
            ["Lyon", "12", "2025-02-03"],
            ["Nice", "4.5", ""],
            ["Pau", "", "2025-01-09"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        let table = builder.finish();
        let rows = |query| search(&table, query, 10).rows;
        assert_eq!(rows("pa"), [0, 3]);
        assert_eq!(rows("4.5"), [0, 2]);
        assert_eq!(rows("2025-01"), [0, 3]);
        assert_eq!(rows("  "), Vec::<u32>::new());
        let capped = search(&table, "a", 1);
        assert_eq!((capped.count, capped.rows), (2, vec![0]));
    }
}
