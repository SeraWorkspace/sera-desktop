use super::aggregate::{Bucket, Measure, Source};
use super::{Aggregate, Request, Series, ShapeError, Shaped, Shaper};

fn whole(request: &Request<'_>, measure: Measure) -> Result<Option<f64>, ShapeError> {
    let values = request.column("values")?;
    let source = Source::new(Some(values), request.optional("weight"), measure);
    if !source.bound() && !measure.need().has(super::Need::TEXT) {
        return Err(ShapeError("values needs a numeric column".into()));
    }
    let need = measure.need();
    let mut bucket = Bucket::default();
    (0..values.len()).for_each(|row| bucket.record(source.value(row), source.weight(row), need));
    let total = bucket.sum();
    Ok(measure.fold(&mut bucket, total))
}

struct Trend(Vec<String>, Vec<f64>);

fn trend(request: &Request<'_>) -> Result<Option<Trend>, ShapeError> {
    let Some((_, x)) = request
        .bindings
        .iter()
        .find(|(role, c)| *role == "x" && !c.is_empty())
    else {
        return Ok(None);
    };
    let (_, y) = request
        .bindings
        .iter()
        .find(|(role, _)| *role == "values")
        .ok_or_else(|| ShapeError("bind a column to values".into()))?;
    let shaped = super::shape(
        "series",
        &Request {
            table: request.table,
            bindings: vec![("x", x), ("y", y)],
            aggregate: request.aggregate,
            budget: request.budget,
            detail: request.detail,
            calendar: request.calendar,
            quick: Default::default(),
        },
    )?;
    let mut labels = Vec::new();
    let mut values = Vec::new();
    for (role, series) in shaped {
        match (role.as_str(), series) {
            ("labels", Series::Labels(found)) => labels = found,
            ("values", Series::Numbers(found)) => values = found,
            _ => {}
        }
    }
    Ok(Some(Trend(labels, values)))
}

pub fn change(current: f64, previous: f64) -> Option<f64> {
    (previous != 0.0 && current.is_finite() && previous.is_finite())
        .then(|| (current - previous) / previous.abs())
}

fn figure(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let measure = Aggregate::find(request.aggregate);
    let value = whole(request, measure)?.unwrap_or(f64::NAN);
    let mut shaped = vec![("value".to_string(), Series::Numbers(vec![value]))];
    let Some(Trend(labels, values)) = trend(request)? else {
        return Ok(shaped);
    };
    let finite: Vec<usize> = (0..values.len())
        .filter(|i| values[*i].is_finite())
        .collect();
    let last = finite.last().copied();
    let before = finite.iter().rev().nth(1).copied();
    let at = |i: Option<usize>| i.map_or(f64::NAN, |i| values[i]);
    let name = |i: Option<usize>| i.map(|i| labels[i].clone()).unwrap_or_default();
    shaped.extend([
        (
            "current".to_string(),
            Series::Numbers(vec![at(last), at(before)]),
        ),
        (
            "periods".to_string(),
            Series::Labels(vec![name(last), name(before)]),
        ),
        (
            "change".to_string(),
            Series::Numbers(vec![change(at(last), at(before)).unwrap_or(f64::NAN)]),
        ),
        ("labels".to_string(), Series::Labels(labels)),
        ("values".to_string(), Series::Numbers(values)),
    ]);
    Ok(shaped)
}

inventory::submit! { Shaper("figure", figure) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Calendar;
    use crate::store::{date, Table, TableBuilder};

    fn sales() -> Table {
        let mut builder = TableBuilder::new(["day", "region", "sales"]);
        let start = date::days_from_civil(2024, 1, 1);
        (0..731).for_each(|i| {
            let (y, m, d) = date::civil_from_days(start + i);
            ["North", "South"]
                .iter()
                .enumerate()
                .for_each(|(r, region)| {
                    builder.push_row([
                        format!("{y:04}-{m:02}-{d:02}"),
                        region.to_string(),
                        (10 + r * 5 + (i as usize % 7)).to_string(),
                    ]);
                });
        });
        builder.finish()
    }

    fn figure_of(table: &Table, aggregate: &str, x: &str, grain: &str) -> Shaped {
        figure(&Request {
            table,
            bindings: vec![("values", "sales"), ("x", x)],
            aggregate,
            budget: 0,
            detail: Default::default(),
            calendar: Calendar {
                grain,
                fiscal: 1,
                zero: false,
            },
            quick: Default::default(),
        })
        .unwrap()
    }

    fn numbers(shaped: &Shaped, role: &str) -> Vec<f64> {
        match shaped.iter().find(|(r, _)| r == role).map(|(_, s)| s) {
            Some(Series::Numbers(found)) => found.clone(),
            _ => panic!("no {role}"),
        }
    }

    #[test]
    fn totals_every_row_without_a_date() {
        let table = sales();
        let shaped = figure_of(&table, "sum", "", "");
        let expected: f64 = (0..731)
            .map(|i| (10 + i % 7) as f64 + (15 + i % 7) as f64)
            .sum();
        assert_eq!(numbers(&shaped, "value"), vec![expected]);
        assert_eq!(shaped.len(), 1);
        let mean = figure_of(&table, "mean", "", "");
        assert!((numbers(&mean, "value")[0] - expected / 1462.0).abs() < 1e-9);
    }

    #[test]
    fn compares_the_last_month_with_the_one_before() {
        let table = sales();
        let shaped = figure_of(&table, "sum", "day", "month");
        let months = numbers(&shaped, "values");
        assert_eq!(months.len(), 24);
        let current = numbers(&shaped, "current");
        assert_eq!(current, vec![months[23], months[22]]);
        let change = numbers(&shaped, "change")[0];
        assert!((change - (months[23] - months[22]) / months[22]).abs() < 1e-12);
        let Some((_, Series::Labels(periods))) = shaped.iter().find(|(r, _)| r == "periods") else {
            panic!()
        };
        assert_eq!(periods, &vec!["2025-12".to_string(), "2025-11".to_string()]);
    }

    #[test]
    fn counts_text_and_refuses_nothing_bound() {
        let table = sales();
        let shaped = figure(&Request {
            table: &table,
            bindings: vec![("values", "region")],
            aggregate: "distinct",
            budget: 0,
            detail: Default::default(),
            calendar: Default::default(),
            quick: Default::default(),
        })
        .unwrap();
        assert_eq!(numbers(&shaped, "value"), vec![2.0]);
        assert!(figure(&Request {
            table: &table,
            bindings: vec![],
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
            calendar: Default::default(),
            quick: Default::default(),
        })
        .is_err());
        assert_eq!(change(110.0, 100.0), Some(0.1));
        assert_eq!(change(5.0, 0.0), None);
    }
}
