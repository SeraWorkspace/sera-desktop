use std::io::{self, Write};

use super::{difference, settled, Entry, Report, Status, Total};
use crate::{
    sink::{workbook, Formats, Sheet},
    store::{Cell, Column, ColumnBuilder, Table},
};

const LEFT: usize = 0;
const RIGHT: usize = 1;

struct Book {
    names: Vec<String>,
    columns: Vec<Column>,
}

impl Book {
    fn new() -> Self {
        Self {
            names: Vec::new(),
            columns: Vec::new(),
        }
    }

    fn put<'a>(&mut self, name: impl Into<String>, cells: impl Iterator<Item = Cell<'a>>) {
        let mut builder = ColumnBuilder::default();

        cells.for_each(|cell| builder.push(cell));

        self.names.push(name.into());
        self.columns.push(builder.finish());
    }

    fn finish(self) -> Table {
        Table::from_parts(self.names, self.columns)
    }
}

fn number(value: Option<f64>) -> Cell<'static> {
    value.map_or(Cell::Empty, Cell::Number)
}

pub fn listing(
    report: &Report,
    tables: [&Table; 2],
    names: [&str; 2],
    wanted: &[Status],
    limit: usize,
) -> Table {
    let shown: Vec<&Entry> = report
        .entries
        .iter()
        .filter(|entry| wanted.contains(&entry.status))
        .take(limit)
        .collect();
    let mut book = Book::new();

    book.put("status", shown.iter().map(|e| Cell::Text(e.status.label())));

    for pair in &report.plan.keys {
        let columns = [tables[LEFT].column(&pair.0), tables[RIGHT].column(&pair.1)];
        let cell = |entry: &&Entry| {
            let left = entry.left.map(|at| (LEFT, report.left.first[at]));
            let right = entry.right.map(|at| (RIGHT, report.right.first[at]));

            left.or(right)
                .and_then(|(side, row)| Some(columns[side]?.cell(row as usize)))
                .unwrap_or(Cell::Empty)
        };

        book.put(pair.title(), shown.iter().map(cell));
    }

    for (at, pair) in report.plan.values.iter().enumerate() {
        let clean = |sum: f64| settled(sum, sum.abs());
        let left = |entry: &Entry| entry.left.map(|key| clean(report.left.sums[at][key]));
        let right = |entry: &Entry| entry.right.map(|key| clean(report.right.sums[at][key]));
        let gap = |entry: &Entry| {
            difference(
                left(entry).unwrap_or_default(),
                right(entry).unwrap_or_default(),
            )
        };

        book.put(
            format!("{} ({})", pair.0, names[LEFT]),
            shown.iter().map(|entry| number(left(entry))),
        );
        book.put(
            format!("{} ({})", pair.1, names[RIGHT]),
            shown.iter().map(|entry| number(right(entry))),
        );
        book.put(
            format!("{} difference", pair.title()),
            shown.iter().map(|entry| Cell::Number(gap(entry))),
        );
    }

    book.finish()
}

fn totals(report: &Report, names: [&str; 2]) -> Table {
    let whole = report.totals.iter().map(|total| (total, "All rows"));
    let split = report.groups.iter().zip(&report.totals);
    let parts = split.flat_map(|(group, total)| {
        group
            .iter()
            .map(move |part| (part, total.label.as_str()))
            .collect::<Vec<_>>()
    });

    let rows: Vec<(&str, &str, &Total)> = whole
        .map(|(total, label)| (total.label.as_str(), label, total))
        .chain(parts.map(|(part, value)| (value, part.label.as_str(), part)))
        .collect();
    let by = report
        .plan
        .by
        .as_ref()
        .map_or_else(|| "part".to_owned(), |by| by.title());
    let mut book = Book::new();

    book.put("value", rows.iter().map(|row| Cell::Text(row.0)));
    book.put(by, rows.iter().map(|row| Cell::Text(row.1)));
    book.put(names[LEFT], rows.iter().map(|row| Cell::Number(row.2.left)));
    book.put(
        names[RIGHT],
        rows.iter().map(|row| Cell::Number(row.2.right)),
    );
    book.put("difference", rows.iter().map(|row| Cell::Number(row.2.gap)));
    book.put(
        "within tolerance",
        rows.iter().map(|row| match row.2.agrees {
            true => Cell::Text("yes"),
            false => Cell::Text("no"),
        }),
    );

    book.finish()
}

fn summary(report: &Report, names: [&str; 2]) -> Table {
    let tolerance = report.plan.tolerance;
    let rows = [
        ("Keys that agree", report.count(Status::Agrees) as f64),
        ("Keys that differ", report.count(Status::Differs) as f64),
        ("Keys only on the left", report.count(Status::Left) as f64),
        ("Keys only on the right", report.count(Status::Right) as f64),
        ("Rows without a key on the left", report.left.unkeyed as f64),
        (
            "Rows without a key on the right",
            report.right.unkeyed as f64,
        ),
        (
            "Keys on several rows on the left",
            report.left.repeated as f64,
        ),
        (
            "Keys on several rows on the right",
            report.right.repeated as f64,
        ),
        ("Tolerance, amount", tolerance.amount),
        ("Tolerance, percent", tolerance.percent),
    ];
    let mut book = Book::new();
    let title = format!("{} (left) and {} (right)", names[LEFT], names[RIGHT]);

    book.put(title, rows.iter().map(|row| Cell::Text(row.0)));
    book.put("count", rows.iter().map(|row| Cell::Number(row.1)));

    book.finish()
}

pub fn export(
    report: &Report,
    tables: [&Table; 2],
    names: [&str; 2],
    out: &mut dyn Write,
) -> io::Result<()> {
    let plain = Formats::new();
    let summary = summary(report, names);
    let totals = totals(report, names);
    let mismatches = listing(report, tables, names, &Status::BROKEN, usize::MAX);

    workbook(
        &[
            Sheet("Summary", &summary, &plain),
            Sheet("Totals", &totals, &plain),
            Sheet("Mismatches", &mismatches, &plain),
        ],
        out,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        reconcile::{reconcile, Pair, Plan},
        source,
        store::TableBuilder,
    };

    fn table(rows: &[[&str; 2]]) -> Table {
        let mut builder = TableBuilder::new(["id", "amount"]);

        rows.iter().for_each(|row| builder.push_row(row));
        builder.finish()
    }

    fn cells(table: &Table, row: usize) -> Vec<String> {
        table.row(row).map(|cell| cell.to_string()).collect()
    }

    #[test]
    fn mismatches_are_listed_and_written_to_a_workbook() {
        let left = table(&[["1", "10"], ["2", "20"], ["3", "30"]]);
        let right = table(&[["1", "10"], ["2", "25"], ["4", "40"]]);
        let pair = |name: &str| Pair(name.into(), name.into());
        let plan = Plan {
            keys: vec![pair("id")],
            values: vec![pair("amount")],
            by: Some(pair("id")),
            ..Plan::default()
        };

        let tables = [&left, &right];
        let names = ["erp", "warehouse"];
        let report = reconcile((names[0], &left), (names[1], &right), &plan).unwrap();
        let listed = listing(&report, tables, names, &Status::BROKEN, 10);

        assert_eq!(
            listed.names(),
            [
                "status",
                "id",
                "amount (erp)",
                "amount (warehouse)",
                "amount difference"
            ]
        );
        assert_eq!(cells(&listed, 0), ["differs", "2", "20", "25", "5"]);
        assert_eq!(
            cells(&listed, 1),
            ["only on the left", "3", "30", "", "-30"]
        );
        assert_eq!(
            cells(&listed, 2),
            ["only on the right", "4", "", "40", "40"]
        );

        let path = std::env::temp_dir().join(format!("sera-reconcile-{}.xlsx", std::process::id()));
        let mut out = Vec::new();

        export(&report, tables, names, &mut out).unwrap();
        std::fs::write(&path, out).unwrap();

        let back = source::open_section(&path, Some("Mismatches")).unwrap();

        assert_eq!(back.shape(), (3, 5));

        std::fs::remove_file(path).ok();
    }
}
