use std::collections::HashMap;

use crate::shape::{years, Calculation, Frame, Reach};
use crate::store::{Column, Kind, Table, Validity};

use super::{selection::Selection, Process};

pub struct Step<'a> {
    pub calculation: &'static Calculation,
    pub value: &'a Column,
    pub order: Option<&'a Column>,
    pub partition: Vec<&'a Column>,
    pub span: usize,
}

pub fn span(process: &Process) -> Result<usize, String> {
    match process.value.trim() {
        "" => Ok(1),
        text => text
            .parse::<usize>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("{text} is not a number of rows")),
    }
}

pub fn name(process: &Process) -> String {
    let calculation = Calculation::find(&process.operator);
    match calculation.map(Calculation::reach) {
        Some(Reach::Window) => format!(
            "{}_{}_{}",
            process.column,
            process.operator,
            span(process).unwrap_or(1)
        ),
        _ => format!("{}_{}", process.column, process.operator),
    }
}

pub fn order(process: &Process) -> &str {
    process.targets.first().map_or("", String::as_str)
}

pub fn partition(process: &Process) -> &[String] {
    process.targets.get(1..).unwrap_or_default()
}

impl<'a> Step<'a> {
    pub fn read(table: &'a Table, process: &Process) -> Result<Self, String> {
        let column = |name: &str| {
            table
                .column(name)
                .ok_or_else(|| format!("no column named {name}"))
        };
        let calculation = Calculation::find(&process.operator)
            .ok_or_else(|| format!("no calculation named {}", process.operator))?;
        let value = column(&process.column)?;
        if value.numbers().is_none() {
            return Err(format!("{} is not a numeric column", process.column));
        }
        let order = match order(process) {
            "" => None,
            name => Some(column(name)?),
        };
        if calculation.reach() == Reach::Year && order.and_then(Column::precision).is_none() {
            return Err(format!(
                "{} needs a date column to order by",
                calculation.title()
            ));
        }
        Ok(Self {
            calculation,
            value,
            order,
            partition: partition(process)
                .iter()
                .map(|name| column(name))
                .collect::<Result<_, _>>()?,
            span: span(process)?,
        })
    }

    fn groups(&self, rows: &[u32]) -> Vec<Vec<usize>> {
        let codes: Vec<Column> = self
            .partition
            .iter()
            .map(|column| match column.dictionary() {
                Some(_) => (*column).clone(),
                None => column.cast(Kind::Categorical),
            })
            .collect();
        let mut index: HashMap<Vec<u32>, usize> = HashMap::new();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        rows.iter().enumerate().for_each(|(at, row)| {
            let key: Vec<u32> = codes
                .iter()
                .map(|column| match column {
                    Column::Text(codes, _, validity) if validity.get(*row as usize) => {
                        codes[*row as usize]
                    }
                    _ => u32::MAX,
                })
                .collect();
            let next = groups.len();
            let group = *index.entry(key).or_insert(next);
            if group == next {
                groups.push(Vec::new());
            }
            groups[group].push(at);
        });
        groups
    }

    pub fn column(&self, rows: &[u32]) -> Column {
        let numbers = self.value.numbers().unwrap_or_default();
        let validity = self.value.validity();
        let ordinals = self.order.and_then(Column::ordinals);
        let present = self.order.map(Column::validity);
        let moment = |at: usize| {
            let row = rows[at] as usize;
            match (ordinals, present) {
                (Some(values), Some(valid)) if valid.get(row) => values[row],
                (Some(_), _) => f64::INFINITY,
                _ => at as f64,
            }
        };
        let mut out = vec![None; rows.len()];
        self.groups(rows).into_iter().for_each(|mut group| {
            group.sort_by(|a, b| moment(*a).total_cmp(&moment(*b)));
            let values: Vec<Option<f64>> = group
                .iter()
                .map(|at| {
                    let row = rows[*at] as usize;
                    validity.get(row).then(|| numbers[row])
                })
                .collect();
            let year = match self.calculation.reach() {
                Reach::Year => years(
                    &group.iter().map(|at| moment(*at)).collect::<Vec<_>>(),
                    None,
                ),
                _ => Vec::new(),
            };
            let computed = self.calculation.compute(&Frame {
                values: &values,
                span: self.span,
                year: &year,
            });
            group
                .iter()
                .zip(computed)
                .for_each(|(at, value)| out[*at] = value);
        });
        let mut validity = Validity::with_capacity(out.len());
        out.iter().for_each(|v| validity.push(v.is_some()));
        Column::Numeric(out.iter().map(|v| v.unwrap_or(0.0)).collect(), validity)
    }
}

pub fn check(table: &Table, process: &Process, selection: &mut Selection) -> Result<(), String> {
    Step::read(table, process)?;
    selection.derived.push(process.clone());
    Ok(())
}

pub fn extend(source: &Table, view: Table, rows: &[u32], derived: &[Process]) -> Table {
    let (mut names, mut columns) = view.into_parts();
    derived.iter().for_each(|process| {
        let Ok(step) = Step::read(source, process) else {
            return;
        };
        let column = step.column(rows);
        let named = name(process);
        match names.iter().position(|n| *n == named) {
            Some(at) => columns[at] = column,
            None => {
                names.push(named);
                columns.push(column);
            }
        }
    });
    Table::from_parts(names, columns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn sales() -> Table {
        let mut builder = TableBuilder::new(["day", "region", "sales"]);
        [
            ["2024-01-03", "North", "10"],
            ["2024-01-01", "North", "4"],
            ["2024-01-02", "South", "7"],
            ["2024-01-02", "North", ""],
            ["2024-01-01", "South", "3"],
            ["2025-01-01", "North", "8"],
        ]
        .iter()
        .for_each(|r| builder.push_row(r.iter().copied()));
        builder.finish()
    }

    fn step(operator: &str, value: &str, targets: &[&str]) -> Process {
        Process {
            action: "calculate".into(),
            enabled: true,
            column: "sales".into(),
            operator: operator.into(),
            value: value.into(),
            targets: targets.iter().map(|t| t.to_string()).collect(),
            ..Process::default()
        }
    }

    fn computed(process: &Process) -> Vec<Option<f64>> {
        let table = sales();
        let rows: Vec<u32> = (0..6).collect();
        let column = Step::read(&table, process).unwrap().column(&rows);
        let numbers = column.numbers().unwrap();
        (0..6)
            .map(|r| column.validity().get(r).then(|| numbers[r]))
            .collect()
    }

    #[test]
    fn running_totals_follow_the_order_inside_each_partition() {
        assert_eq!(
            computed(&step("running_total", "", &["day", "region"])),
            [
                Some(14.0),
                Some(4.0),
                Some(10.0),
                None,
                Some(3.0),
                Some(22.0)
            ]
        );
        assert_eq!(
            computed(&step("difference", "", &["day", "region"])),
            [None, None, Some(4.0), None, None, Some(-2.0)]
        );
    }

    #[test]
    fn rolling_rank_and_last_year_by_row() {
        assert_eq!(
            computed(&step("rolling_sum", "2", &["day"])),
            [None, None, Some(10.0), None, Some(7.0), Some(18.0)]
        );
        assert_eq!(
            computed(&step("rank", "", &["", "region"])),
            [Some(1.0), Some(3.0), Some(1.0), None, Some(2.0), Some(2.0)]
        );
        assert_eq!(
            computed(&step("last_year", "", &["day", "region"])),
            [None, None, None, None, None, Some(4.0)]
        );
    }

    #[test]
    fn faults_name_what_is_wrong() {
        let table = sales();
        assert!(Step::read(&table, &step("yoy", "", &[])).is_err());
        assert!(Step::read(&table, &step("rolling_mean", "zero", &["day"])).is_err());
        assert!(Step::read(&table, &step("teleport", "", &[])).is_err());
        let mut text = step("rank", "", &[]);
        text.column = "region".into();
        assert!(Step::read(&table, &text).is_err());
        assert_eq!(
            name(&step("rolling_mean", "7", &[])),
            "sales_rolling_mean_7"
        );
        assert_eq!(name(&step("yoy", "", &[])), "sales_yoy");
    }
}
