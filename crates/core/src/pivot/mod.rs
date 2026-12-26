mod axis;
mod code;
mod grid;
mod show;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    shape::{Aggregate, Bucket, Measure, Source},
    store::Table,
};

pub use axis::{Axis, EMPTY};
pub use code::pandas;
pub use grid::{Header, Pivot};
pub use show::{all as shows, Show};

const ROWS: usize = 5_000;
const COLUMNS: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    pub column: String,
    pub grain: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Value {
    pub column: String,
    pub aggregate: String,
    pub show: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub column: String,
    pub values: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spec {
    pub rows: Vec<Field>,
    pub columns: Vec<Field>,
    pub values: Vec<Value>,
    pub filters: Vec<Filter>,
    pub totals: bool,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            columns: Vec::new(),
            values: Vec::new(),
            filters: Vec::new(),
            totals: true,
        }
    }
}

pub type Key = (u64, u64);

pub struct Coded {
    pub rows: Vec<Axis>,
    pub columns: Vec<Axis>,
    pub kept: Vec<bool>,
}

fn axes(table: &Table, fields: &[Field]) -> Result<Vec<Axis>, String> {
    fields
        .iter()
        .map(|field| match table.column(&field.column) {
            Some(column) => Ok(Axis::of(column, &field.grain)),
            None => Err(format!("no column named {}", field.column)),
        })
        .collect()
}

fn kept(table: &Table, filters: &[Filter]) -> Result<Vec<bool>, String> {
    let mut kept = vec![true; table.shape().0];

    for filter in filters.iter().filter(|f| !f.values.is_empty()) {
        let column = table
            .column(&filter.column)
            .ok_or_else(|| format!("no column named {}", filter.column))?;

        for (row, keep) in kept.iter_mut().enumerate() {
            let text = column.cell(row).to_string();
            *keep &= filter.values.contains(&text);
        }
    }

    Ok(kept)
}

impl Coded {
    pub fn of(table: &Table, spec: &Spec) -> Result<Self, String> {
        Ok(Self {
            rows: axes(table, &spec.rows)?,
            columns: axes(table, &spec.columns)?,
            kept: kept(table, &spec.filters)?,
        })
    }

    fn counted(&self, row: usize) -> bool {
        let present = |axes: &[Axis]| axes.iter().all(|axis| axis.codes[row] != EMPTY);

        self.kept[row] && present(&self.rows) && present(&self.columns)
    }

    fn codes(axes: &[Axis], row: usize, into: &mut [u32]) {
        for (code, axis) in into.iter_mut().zip(axes) {
            *code = axis.codes[row];
        }
    }
}

pub struct Radix(Vec<u64>);

impl Radix {
    pub fn of(axes: &[Axis]) -> Result<Self, String> {
        let mut strides = Vec::with_capacity(axes.len());
        let mut stride: u64 = 1;

        for axis in axes.iter().rev() {
            strides.push(stride);

            stride = stride
                .checked_mul(axis.size() + 1)
                .ok_or("the pivot has too many combinations")?;
        }

        strides.reverse();

        Ok(Self(strides))
    }

    pub fn key(&self, axes: &[Axis], level: usize, codes: &[u32]) -> u64 {
        codes
            .iter()
            .zip(axes)
            .zip(&self.0)
            .enumerate()
            .map(|(at, ((code, axis), stride))| {
                let digit = if at < level {
                    u64::from(*code)
                } else {
                    axis.size()
                };
                digit * stride
            })
            .sum()
    }

    pub fn split(&self, axes: &[Axis], key: u64) -> Vec<u32> {
        self.0
            .iter()
            .zip(axes)
            .map(|(stride, axis)| ((key / stride) % (axis.size() + 1)) as u32)
            .collect()
    }
}

pub struct Groups {
    pub buckets: HashMap<Key, Vec<Bucket>>,
    pub measures: Vec<Measure>,
}

fn measures(spec: &Spec) -> Result<Vec<Measure>, String> {
    spec.values
        .iter()
        .map(|value| {
            Aggregate::lookup(&value.aggregate)
                .ok_or_else(|| format!("no aggregate named {}", value.aggregate))
        })
        .collect()
}

fn sources<'t>(
    table: &'t Table,
    spec: &Spec,
    measures: &[Measure],
) -> Result<Vec<Source<'t>>, String> {
    spec.values
        .iter()
        .zip(measures)
        .map(|(value, measure)| match table.column(&value.column) {
            Some(column) => Ok(Source::new(Some(column), None, *measure)),
            None => Err(format!("no column named {}", value.column)),
        })
        .collect()
}

impl Groups {
    fn leaves(table: &Table, spec: &Spec, coded: &Coded) -> Result<Self, String> {
        let measures = measures(spec)?;
        let sources = sources(table, spec, &measures)?;

        let rows = Radix::of(&coded.rows)?;
        let columns = Radix::of(&coded.columns)?;
        let (depth, width) = (coded.rows.len(), coded.columns.len());

        let mut buckets: HashMap<Key, Vec<Bucket>> = HashMap::new();
        let mut row_codes = vec![0u32; depth];
        let mut column_codes = vec![0u32; width];

        for row in (0..table.shape().0).filter(|row| coded.counted(*row)) {
            Coded::codes(&coded.rows, row, &mut row_codes);
            Coded::codes(&coded.columns, row, &mut column_codes);

            let key = (
                rows.key(&coded.rows, depth, &row_codes),
                columns.key(&coded.columns, width, &column_codes),
            );

            let slot = buckets
                .entry(key)
                .or_insert_with(|| vec![Bucket::default(); measures.len()]);

            for ((bucket, source), measure) in slot.iter_mut().zip(&sources).zip(&measures) {
                bucket.record(source.value(row), 1.0, measure.need());
            }
        }

        Ok(Self { buckets, measures })
    }

    fn rolled(self, coded: &Coded) -> Result<Self, String> {
        let rows = Radix::of(&coded.rows)?;
        let columns = Radix::of(&coded.columns)?;
        let mut all: HashMap<Key, Vec<Bucket>> = HashMap::new();

        for ((row_key, column_key), slot) in self.buckets {
            let row_codes = rows.split(&coded.rows, row_key);
            let column_codes = columns.split(&coded.columns, column_key);

            for row_level in 0..=coded.rows.len() {
                for column_level in 0..=coded.columns.len() {
                    let key = (
                        rows.key(&coded.rows, row_level, &row_codes),
                        columns.key(&coded.columns, column_level, &column_codes),
                    );

                    let merged = match all.remove(&key) {
                        Some(existing) => existing
                            .into_iter()
                            .zip(slot.iter().cloned())
                            .map(|(a, b)| a.merge(b))
                            .collect(),
                        None => slot.clone(),
                    };

                    all.insert(key, merged);
                }
            }
        }

        Ok(Self {
            buckets: all,
            measures: self.measures,
        })
    }
}

pub fn compute(table: &Table, spec: &Spec) -> Result<Pivot, String> {
    if spec.values.is_empty() {
        return Err("add a value to the pivot".into());
    }

    let coded = Coded::of(table, spec)?;
    let groups = Groups::leaves(table, spec, &coded)?.rolled(&coded)?;

    Pivot::build(spec, &coded, groups, ROWS, COLUMNS)
}

pub fn matching(
    table: &Table,
    spec: &Spec,
    row: &[u32],
    column: &[u32],
) -> Result<Vec<u32>, String> {
    let coded = Coded::of(table, spec)?;

    let hits = |codes: &[u32], axes: &[Axis], at: usize| {
        codes
            .iter()
            .zip(axes)
            .all(|(code, axis)| u64::from(*code) == axis.size() || axis.codes[at] == *code)
    };

    let rows = (0..table.shape().0)
        .filter(|at| coded.counted(*at))
        .filter(|at| hits(row, &coded.rows, *at) && hits(column, &coded.columns, *at))
        .map(|at| at as u32)
        .collect();

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn sales() -> Table {
        let mut builder = TableBuilder::new(["region", "channel", "day", "sales"]);

        [
            ["North", "Web", "2024-01-05", "10"],
            ["North", "Store", "2024-01-20", "20"],
            ["North", "Web", "2024-02-03", "30"],
            ["South", "Web", "2024-01-07", "5"],
            ["South", "Store", "2024-02-11", "15"],
            ["South", "Store", "2024-02-12", "25"],
            ["", "Web", "2024-02-14", "100"],
        ]
        .iter()
        .for_each(|row| builder.push_row(row.iter().copied()));

        builder.finish()
    }

    fn field(column: &str, grain: &str) -> Field {
        Field {
            column: column.into(),
            grain: grain.into(),
        }
    }

    fn value(column: &str, aggregate: &str, show: &str) -> Value {
        Value {
            column: column.into(),
            aggregate: aggregate.into(),
            show: show.into(),
        }
    }

    fn spec(rows: Vec<Field>, columns: Vec<Field>, values: Vec<Value>) -> Spec {
        Spec {
            rows,
            columns,
            values,
            ..Spec::default()
        }
    }

    fn labels(headers: &[Header]) -> Vec<String> {
        headers.iter().map(|h| h.labels.join("/")).collect()
    }

    #[test]
    fn totals_follow_rows_and_columns_like_pandas_margins() {
        let asked = spec(
            vec![field("region", "")],
            vec![field("channel", "")],
            vec![value("sales", "sum", "")],
        );

        let pivot = compute(&sales(), &asked).unwrap();

        assert_eq!(labels(&pivot.rows), ["North", "South", ""]);
        assert_eq!(labels(&pivot.columns), ["Store", "Web", ""]);
        assert!(pivot.rows[2].total && pivot.columns[2].total);
        assert_eq!(pivot.values, ["Sum of sales"]);

        let numbers: Vec<Vec<f64>> = pivot
            .cells
            .iter()
            .map(|line| line.iter().map(|c| c.unwrap_or(f64::NAN)).collect())
            .collect();

        assert_eq!(numbers[0], [20.0, 40.0, 60.0]);
        assert_eq!(numbers[1], [40.0, 5.0, 45.0]);
        assert_eq!(numbers[2], [60.0, 45.0, 105.0]);
    }

    #[test]
    fn dates_group_by_grain_and_medians_stay_exact_in_subtotals() {
        let asked = spec(
            vec![field("region", ""), field("day", "month")],
            Vec::new(),
            vec![
                value("sales", "median", ""),
                value("channel", "distinct", ""),
            ],
        );

        let pivot = compute(&sales(), &asked).unwrap();

        assert_eq!(
            labels(&pivot.rows),
            [
                "North/2024-01",
                "North/2024-02",
                "North",
                "South/2024-01",
                "South/2024-02",
                "South",
                ""
            ]
        );

        let medians: Vec<Option<f64>> = pivot.cells.iter().map(|line| line[0]).collect();

        assert_eq!(
            medians,
            [
                Some(15.0),
                Some(30.0),
                Some(20.0),
                Some(5.0),
                Some(20.0),
                Some(15.0),
                Some(17.5)
            ]
        );

        assert_eq!(pivot.cells[2][1], Some(2.0));
        assert_eq!(pivot.rows[2].level, 1);
    }

    #[test]
    fn values_show_as_shares_and_differences() {
        let asked = spec(
            vec![field("region", "")],
            vec![field("day", "month")],
            vec![
                value("sales", "sum", "total"),
                value("sales", "sum", "row"),
                value("sales", "sum", "previous"),
            ],
        );

        let pivot = compute(&sales(), &asked).unwrap();
        let north = &pivot.cells[0];

        assert_eq!(labels(&pivot.columns), ["2024-01", "2024-02", ""]);
        assert_eq!(north[0], Some(30.0 / 105.0));
        assert_eq!(north[1], Some(0.5));
        assert_eq!(north[2], None);
        assert_eq!(north[5], Some(0.0));
        assert_eq!(pivot.cells[1][5], Some(35.0));
    }

    #[test]
    fn totals_can_be_left_out_and_filters_narrow_the_rows() {
        let mut asked = spec(
            vec![field("region", "")],
            vec![field("channel", "")],
            vec![value("sales", "count", "")],
        );

        asked.totals = false;
        asked.filters = vec![Filter {
            column: "channel".into(),
            values: vec!["Store".into()],
        }];

        let pivot = compute(&sales(), &asked).unwrap();

        assert_eq!(labels(&pivot.rows), ["North", "South"]);
        assert_eq!(labels(&pivot.columns), ["Store"]);
        assert_eq!(pivot.cells, [[Some(1.0)], [Some(2.0)]]);
    }

    #[test]
    fn a_cell_drills_down_to_its_rows() {
        let asked = spec(
            vec![field("region", "")],
            vec![field("channel", "")],
            vec![value("sales", "sum", "")],
        );

        let table = sales();
        let pivot = compute(&table, &asked).unwrap();

        let rows = matching(
            &table,
            &asked,
            &pivot.rows[1].codes,
            &pivot.columns[0].codes,
        )
        .unwrap();
        assert_eq!(rows, [4, 5]);

        let everything = matching(
            &table,
            &asked,
            &pivot.rows[2].codes,
            &pivot.columns[2].codes,
        );
        assert_eq!(everything.unwrap(), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn the_pivot_becomes_a_pandas_pivot_table() {
        let mut asked = spec(
            vec![field("region", ""), field("day", "month")],
            vec![field("channel", "")],
            vec![
                value("sales", "sum", ""),
                value("sales", "p90", ""),
                value("channel", "distinct", ""),
            ],
        );

        asked.filters = vec![Filter {
            column: "channel".into(),
            values: vec!["Store".into(), "Web".into()],
        }];

        let code = pandas(&asked);

        assert_eq!(
            code.lines().collect::<Vec<_>>(),
            [
                r#"df = df[df["channel"].astype(str).isin(["Store", "Web"])]"#,
                r#"df["day (month)"] = df["day"].dt.to_period("M").astype(str)"#,
                "pivot = pd.pivot_table(",
                "    df,",
                r#"    index=["region", "day (month)"],"#,
                r#"    columns=["channel"],"#,
                r#"    values=["sales", "channel"],"#,
                concat!(
                    r#"    aggfunc={"channel": ["nunique"], "#,
                    r#""sales": ["sum", lambda s: s.quantile(0.9)]},"#,
                ),
                "    margins=True,",
                r#"    margins_name="Total","#,
                ")",
            ]
        );
    }

    #[test]
    fn mistakes_are_named() {
        let table = sales();
        let fault = |asked: Spec| compute(&table, &asked).err();

        assert_eq!(
            fault(spec(vec![field("region", "")], Vec::new(), Vec::new())),
            Some("add a value to the pivot".into())
        );

        assert_eq!(
            fault(spec(
                vec![field("city", "")],
                Vec::new(),
                vec![value("sales", "sum", "")]
            )),
            Some("no column named city".into())
        );

        assert_eq!(
            fault(spec(
                Vec::new(),
                Vec::new(),
                vec![value("sales", "teleport", "")]
            )),
            Some("no aggregate named teleport".into())
        );

        assert_eq!(
            fault(spec(
                Vec::new(),
                Vec::new(),
                vec![value("sales", "sum", "sideways")]
            )),
            Some("no way to show sideways".into())
        );
    }
}
