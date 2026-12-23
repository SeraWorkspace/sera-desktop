use std::collections::HashMap;

use rhai::{Array, Dynamic, Engine, Map};

use super::{
    frame::{column, value, Fallible, Frame},
    verb::{fail, indices, listed, text, Verb},
    Shared,
};
use crate::shape::{Aggregate, Bucket, Measure};
use crate::store::{Cell, Column, Table};

type Fold = fn(&[Cell<'_>]) -> Dynamic;

fn count(cells: &[Cell<'_>]) -> Dynamic {
    Dynamic::from_float(cells.iter().filter(|c| **c != Cell::Empty).count() as f64)
}

fn distinct(cells: &[Cell<'_>]) -> Dynamic {
    let mut seen: Vec<String> = cells
        .iter()
        .filter(|c| **c != Cell::Empty)
        .map(Cell::to_string)
        .collect();
    seen.sort_unstable();
    seen.dedup();
    Dynamic::from_float(seen.len() as f64)
}

fn first(cells: &[Cell<'_>]) -> Dynamic {
    cells
        .iter()
        .find(|c| **c != Cell::Empty)
        .map_or(Dynamic::UNIT, |c| value(c.clone()))
}

fn last(cells: &[Cell<'_>]) -> Dynamic {
    cells
        .iter()
        .rev()
        .find(|c| **c != Cell::Empty)
        .map_or(Dynamic::UNIT, |c| value(c.clone()))
}

const CELLS: [(&str, Fold); 4] = [
    ("count", count),
    ("distinct", distinct),
    ("first", first),
    ("last", last),
];

#[derive(Clone, Copy)]
enum Rule {
    Cells(Fold),
    Numbers(Measure),
}

fn rule(name: &str) -> Fallible<Rule> {
    CELLS
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, fold)| Rule::Cells(*fold))
        .or_else(|| Aggregate::lookup(name).map(Rule::Numbers))
        .ok_or_else(|| {
            let mut known: Vec<_> = Aggregate::all().iter().map(|a| a.id()).collect();
            known.extend(CELLS.iter().map(|(id, _)| *id));
            known.sort_unstable();
            known.dedup();
            format!(
                "no aggregate named {name}, use {} or p<n>",
                known.join(", ")
            )
            .into()
        })
}

fn number(cell: Cell<'_>) -> Option<f64> {
    match cell {
        Cell::Number(n) | Cell::Date(n, _) => Some(n),
        _ => None,
    }
}

struct Measured<'a> {
    source: &'a Column,
    weight: Option<&'a Column>,
    total: f64,
}

impl<'a> Measured<'a> {
    fn new(source: &'a Column, weight: Option<&'a Column>) -> Self {
        let total = (0..source.len())
            .filter_map(|r| number(source.cell(r)))
            .sum();
        Self {
            source,
            weight,
            total,
        }
    }

    fn fold(&self, rule: Rule, rows: impl Iterator<Item = u32>) -> Dynamic {
        match rule {
            Rule::Cells(fold) => {
                let cells: Vec<Cell<'_>> = rows.map(|r| self.source.cell(r as usize)).collect();
                fold(&cells)
            }
            Rule::Numbers(measure) => {
                let mut bucket = Bucket::default();
                rows.for_each(|r| {
                    let weight = self
                        .weight
                        .map_or(Some(1.0), |w| number(w.cell(r as usize)));
                    bucket.record(
                        number(self.source.cell(r as usize)),
                        weight.unwrap_or(f64::NAN),
                        measure.need(),
                    )
                });
                measure
                    .fold(&mut bucket, self.total)
                    .map_or(Dynamic::UNIT, Dynamic::from_float)
            }
        }
    }
}

fn key(columns: &[&Column], row: usize) -> Vec<String> {
    columns.iter().map(|c| c.cell(row).to_string()).collect()
}

fn groups(columns: &[&Column], rows: usize) -> Vec<Vec<u32>> {
    let mut found: HashMap<Vec<String>, usize> = HashMap::new();
    let mut members: Vec<Vec<u32>> = Vec::new();
    (0..rows).for_each(|row| {
        let slot = *found.entry(key(columns, row)).or_insert_with(|| {
            members.push(Vec::new());
            members.len() - 1
        });
        members[slot].push(row as u32);
    });
    members
}

fn picked<'a>(table: &'a Table, found: &[usize]) -> Vec<&'a Column> {
    let all: Vec<&Column> = table.columns().map(|(_, c)| c).collect();
    found.iter().map(|i| all[*i]).collect()
}

fn group(frame: &mut Frame, by: Dynamic, spec: Map) -> Fallible<()> {
    let keys = indices(frame, &listed(by))?;
    let table = frame.table();
    let members = groups(&picked(table, &keys), frame.rows());
    let firsts: Vec<u32> = members.iter().map(|rows| rows[0]).collect();
    let mut names: Vec<String> = keys.iter().map(|i| table.names()[*i].clone()).collect();
    let mut columns: Vec<Column> = picked(table, &keys)
        .iter()
        .map(|c| c.gather(&firsts))
        .collect();
    for (name, how) in spec {
        let how = text(&how);
        let (how, by) = match how.split_once(" by ") {
            Some((how, by)) => (how.to_owned(), Some(by.trim().to_owned())),
            None => (how, None),
        };
        let mut words = how.split_whitespace();
        let rule = rule(words.next().unwrap_or_default())?;
        let rest = words.collect::<Vec<_>>().join(" ");
        let from = if rest.is_empty() {
            name.as_str()
        } else {
            rest.as_str()
        };
        let weight = by.as_deref().map(|by| frame.source(by)).transpose()?;
        let measured = Measured::new(frame.source(from)?, weight);
        let values: Vec<Dynamic> = members
            .iter()
            .map(|rows| measured.fold(rule, rows.iter().copied()))
            .collect();
        columns.push(column(&values));
        names.push(name.to_string());
    }
    frame.replace(names, columns);
    Ok(())
}

fn pivot(frame: &mut Frame, index: &str, across: &str, values: &str, how: &str) -> Fallible<()> {
    let rule = rule(how)?;
    let (rows, spread) = (frame.source(index)?, frame.source(across)?);
    let measured = Measured::new(frame.source(values)?, None);
    let members = groups(&[rows], frame.rows());
    let heads = groups(&[spread], frame.rows());
    let firsts: Vec<u32> = members.iter().map(|m| m[0]).collect();
    let mut names = vec![index.to_owned()];
    let mut columns = vec![rows.gather(&firsts)];
    for head in &heads {
        let wanted = spread.cell(head[0] as usize).to_string();
        let cells: Vec<Dynamic> = members
            .iter()
            .map(|group| {
                let mut picked = group
                    .iter()
                    .copied()
                    .filter(|r| spread.cell(*r as usize).to_string() == wanted)
                    .peekable();
                match picked.peek().is_none() {
                    true => Dynamic::UNIT,
                    false => measured.fold(rule, picked),
                }
            })
            .collect();
        names.push(if wanted.is_empty() {
            "(empty)".into()
        } else {
            wanted
        });
        columns.push(column(&cells));
    }
    frame.replace(names, columns);
    Ok(())
}

fn melt(frame: &mut Frame, ids: Dynamic, name: &str, measure: &str) -> Fallible<()> {
    let kept = indices(frame, &listed(ids))?;
    let table = frame.table();
    let width = table.shape().1;
    let melted: Vec<usize> = (0..width).filter(|i| !kept.contains(i)).collect();
    let all = picked(table, &(0..width).collect::<Vec<_>>());
    let rows: Vec<u32> = (0..frame.rows() as u32)
        .flat_map(|row| std::iter::repeat(row).take(melted.len()))
        .collect();
    let labels: Vec<Dynamic> = rows
        .iter()
        .enumerate()
        .map(|(i, _)| table.names()[melted[i % melted.len()]].as_str().into())
        .collect();
    let cells: Vec<Dynamic> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| value(all[melted[i % melted.len()]].cell(*row as usize)))
        .collect();
    let mut names: Vec<String> = kept.iter().map(|i| table.names()[*i].clone()).collect();
    let mut columns: Vec<Column> = kept.iter().map(|i| all[*i].gather(&rows)).collect();
    names.extend([name.to_owned(), measure.to_owned()]);
    columns.extend([column(&labels), column(&cells)]);
    frame.replace(names, columns);
    Ok(())
}

fn join(shared: &Shared, frame: &mut Frame, other: &str, on: Dynamic, how: &str) -> Fallible<()> {
    let keep_unmatched = match how {
        "inner" => false,
        "left" | "" => true,
        other => return Err(format!("join must be inner or left, not {other}").into()),
    };
    let right = shared.borrow().table(other)?;
    let wanted = listed(on);
    let mut found = Vec::new();
    for name in &wanted {
        found.push(
            right
                .names()
                .iter()
                .position(|n| n == name)
                .ok_or_else(|| format!("{other} has no column named {name}"))?,
        );
    }
    let left_keys = indices(frame, &wanted)?;
    let mut index: HashMap<Vec<String>, Vec<u32>> = HashMap::new();
    let right_keys = picked(&right, &found);
    (0..right.shape().0).for_each(|row| {
        index
            .entry(key(&right_keys, row))
            .or_default()
            .push(row as u32)
    });
    let table = frame.table();
    let left_columns = picked(table, &left_keys);
    let pairs: Vec<(u32, Option<u32>)> = (0..frame.rows())
        .flat_map(|row| match index.get(&key(&left_columns, row)) {
            Some(hits) => hits.iter().map(|hit| (row as u32, Some(*hit))).collect(),
            None if keep_unmatched => vec![(row as u32, None)],
            None => Vec::new(),
        })
        .collect();
    let rows: Vec<u32> = pairs.iter().map(|(row, _)| *row).collect();
    let width = table.shape().1;
    let mut names = table.names().to_vec();
    let mut columns: Vec<Column> = picked(table, &(0..width).collect::<Vec<_>>())
        .iter()
        .map(|c| c.gather(&rows))
        .collect();
    for (i, (name, source)) in right.columns().enumerate() {
        if found.contains(&i) {
            continue;
        }
        let values: Vec<Dynamic> = pairs
            .iter()
            .map(|(_, hit)| hit.map_or(Dynamic::UNIT, |h| value(source.cell(h as usize))))
            .collect();
        let named = match names.iter().any(|n| n == name) {
            true => format!("{name}_right"),
            false => name.to_owned(),
        };
        names.push(named);
        columns.push(column(&values));
    }
    frame.replace(names, columns);
    Ok(())
}

fn register_group(engine: &mut Engine, _: &Shared) {
    engine.register_fn("group", group);
}

fn register_pivot(engine: &mut Engine, _: &Shared) {
    engine.register_fn("pivot", pivot);
}

fn table_of(names: Dynamic, rows: Array) -> Fallible<Frame> {
    let names = listed(names);
    if names.is_empty() {
        return fail("a table needs at least one column name");
    }
    let rows: Vec<Array> = rows
        .into_iter()
        .map(|row| match row.is_array() {
            true => row.into_array().unwrap_or_default(),
            false => vec![row],
        })
        .collect();
    let columns = (0..names.len())
        .map(|at| column(rows.iter().map(|row| row.get(at).unwrap_or(&Dynamic::UNIT))))
        .collect();
    Ok(Frame::new(Table::from_parts(names, columns)))
}

fn register_table_of(engine: &mut Engine, _: &Shared) {
    engine.register_fn("table_of", table_of);
}

fn register_melt(engine: &mut Engine, _: &Shared) {
    engine.register_fn("melt", melt);
}

fn register_join(engine: &mut Engine, shared: &Shared) {
    let joining = shared.clone();
    engine.register_fn(
        "join",
        move |frame: &mut Frame, other: &str, on: Dynamic, how: &str| {
            join(&joining, frame, other, on, how)
        },
    );
    let defaulting = shared.clone();
    engine.register_fn(
        "join",
        move |frame: &mut Frame, other: &str, on: Dynamic| {
            join(&defaulting, frame, other, on, "left")
        },
    );
}

inventory::submit! { Verb("group", "table.group([\"region\"], #{ revenue: \"sum\", orders: \"count revenue\", basket: \"median revenue\" })", "Groups rows by columns and aggregates: sum, mean, median, min, max, count, distinct, first, last, std, var, p25, p75, p90 or any p<n>, share, and wmean <column> by <weight>", register_group) }
inventory::submit! { Verb("pivot", "table.pivot(\"region\", \"month\", \"revenue\", \"sum\")", "One row per index value and one column per value of another column", register_pivot) }
inventory::submit! { Verb("melt", "table.melt([\"region\"], \"month\", \"revenue\")", "Turns every other column into name and value rows", register_melt) }
inventory::submit! { Verb("table_of", "table_of([\"region\", \"revenue\"], [[\"north\", 120], [\"south\", 80]])", "Builds a new table from column names and rows, for plugins that read their own formats", register_table_of) }
inventory::submit! { Verb("join", "table.join(\"other.csv\", \"id\") or table.join(\"other.csv\", [\"a\", \"b\"], \"inner\")", "Adds the columns of another open dataset where the keys match (left or inner)", register_join) }

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use crate::{
        script::{run_with, Limits, Script},
        store::{Table, TableBuilder},
    };

    fn table(names: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn sales() -> Table {
        table(
            &["region", "month", "revenue"],
            &[
                &["north", "jan", "10"],
                &["south", "jan", "4"],
                &["north", "feb", "6"],
                &["north", "jan", "2"],
            ],
        )
    }

    fn after(code: &str) -> Table {
        let managers = table(
            &["region", "manager"],
            &[&["north", "ada"], &["east", "bob"]],
        );
        let outcome = run_with(
            &sales(),
            &[Script {
                name: "t".into(),
                code: code.into(),
                enabled: true,
            }],
            Limits {
                time: Duration::from_secs(5),
                ..Limits::default()
            },
            vec![("managers.csv".into(), Arc::new(managers))],
        );
        assert!(outcome.faults.is_empty(), "{:?}", outcome.faults);
        outcome.table.unwrap()
    }

    fn cells(table: &Table, name: &str) -> Vec<String> {
        let column = table.column(name).unwrap();
        (0..column.len())
            .map(|r| column.cell(r).to_string())
            .collect()
    }

    #[test]
    fn groups_and_aggregates() {
        let grouped = after(
            r#"table.group("region", #{ revenue: "sum", orders: "count revenue", top: "max revenue" });"#,
        );
        assert_eq!(grouped.names(), ["region", "orders", "revenue", "top"]);
        assert_eq!(cells(&grouped, "region"), ["north", "south"]);
        assert_eq!(cells(&grouped, "revenue"), ["18", "4"]);
        assert_eq!(cells(&grouped, "orders"), ["3", "1"]);
        assert_eq!(cells(&grouped, "top"), ["10", "4"]);
    }

    #[test]
    fn groups_with_the_shared_aggregates() {
        let grouped = after(
            r#"table.group("region", #{ mid: "median revenue", p90: "p90 revenue", part: "share revenue", heavy: "wmean revenue by revenue", spread: "std revenue" });"#,
        );
        assert_eq!(cells(&grouped, "mid"), ["6", "4"]);
        assert_eq!(cells(&grouped, "p90"), ["9.2", "4"]);
        let part = grouped.column("part").unwrap().numbers().unwrap();
        assert!((part[0] - 18.0 / 22.0).abs() < 1e-12);
        let heavy = grouped.column("heavy").unwrap().numbers().unwrap();
        assert!((heavy[0] - 140.0 / 18.0).abs() < 1e-12);
        assert_eq!(cells(&grouped, "spread")[1], "");
        let fault = run_with(
            &sales(),
            &[Script {
                name: "t".into(),
                code: r#"table.group("region", #{ x: "mode revenue" });"#.into(),
                enabled: true,
            }],
            Limits::default(),
            Vec::new(),
        );
        assert!(fault.faults[0].message.contains("median"));
    }

    #[test]
    fn pivots_and_melts_back() {
        let wide = after(r#"table.pivot("region", "month", "revenue", "sum");"#);
        assert_eq!(wide.names(), ["region", "jan", "feb"]);
        assert_eq!(cells(&wide, "jan"), ["12", "4"]);
        assert_eq!(cells(&wide, "feb"), ["6", ""]);
        let long = after(
            r#"table.pivot("region", "month", "revenue", "sum"); table.melt(["region"], "month", "revenue"); table.drop_empty("revenue");"#,
        );
        assert_eq!(long.names(), ["region", "month", "revenue"]);
        assert_eq!(cells(&long, "month"), ["jan", "feb", "jan"]);
        assert_eq!(cells(&long, "revenue"), ["12", "6", "4"]);
    }

    #[test]
    fn joins_another_open_dataset() {
        let left = after(r#"table.join("managers.csv", "region");"#);
        assert_eq!(left.names(), ["region", "month", "revenue", "manager"]);
        assert_eq!(cells(&left, "manager"), ["ada", "", "ada", "ada"]);
        let inner = after(r#"table.join("managers.csv", ["region"], "inner");"#);
        assert_eq!(inner.shape(), (3, 4));
        let faulty = run_with(
            &sales(),
            &[Script {
                name: "t".into(),
                code: "table.join(\"nope.csv\", \"region\");".into(),
                enabled: true,
            }],
            Limits::default(),
            Vec::new(),
        );
        assert!(faulty.faults[0]
            .message
            .contains("no open dataset named nope.csv"));
    }
}
