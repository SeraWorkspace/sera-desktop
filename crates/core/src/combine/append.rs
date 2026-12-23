use std::path::{Path, PathBuf};

use crate::source::{self, SourceError};
use crate::store::{Cell, ColumnBuilder, Table};

pub const SOURCE: &str = "source_file";

pub fn append(parts: &[(String, Table)], source: &str) -> Table {
    let mut names: Vec<String> = Vec::new();
    parts.iter().for_each(|(_, table)| {
        table.names().iter().for_each(|name| {
            if !names.contains(name) && name != source {
                names.push(name.clone());
            }
        })
    });
    let mut builders: Vec<ColumnBuilder> = names.iter().map(|_| ColumnBuilder::default()).collect();
    let mut origin = ColumnBuilder::default();
    parts.iter().for_each(|(label, table)| {
        let rows = table.shape().0;
        names
            .iter()
            .zip(builders.iter_mut())
            .for_each(|(name, builder)| match table.column(name) {
                Some(column) => (0..rows).for_each(|row| builder.push(column.cell(row))),
                None => (0..rows).for_each(|_| builder.push(Cell::Empty)),
            });
        (0..rows).for_each(|_| origin.push(Cell::Text(label)));
    });
    let mut columns: Vec<_> = builders.into_iter().map(ColumnBuilder::finish).collect();
    names.push(source.to_owned());
    columns.push(origin.finish());
    Table::from_parts(names, columns)
}

pub fn files(folder: &Path) -> Result<Vec<PathBuf>, SourceError> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(SourceError::io)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && source::for_path(path).is_ok())
        .collect();
    let extension = |path: &PathBuf| {
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let common = found
        .iter()
        .map(extension)
        .max_by_key(|wanted| found.iter().filter(|p| extension(p) == *wanted).count());
    found.retain(|path| Some(extension(path)) == common);
    found.sort();
    Ok(found)
}

pub fn folder(folder: &Path) -> Result<Table, SourceError> {
    let parts = files(folder)?
        .iter()
        .map(|path| {
            let label = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            source::open(path).map(|table| (label, table))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(append(&parts, SOURCE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Kind, TableBuilder};

    fn table(names: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());
        rows.iter()
            .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    #[test]
    fn aligns_columns_by_name_and_tags_each_row() {
        let january = table(
            &["day", "sales"],
            &[&["2025-01-01", "10"], &["2025-01-02", "12"]],
        );
        let february = table(&["sales", "day", "note"], &[&["7", "2025-02-01", "late"]]);
        let both = append(
            &[("jan.csv".into(), january), ("feb.csv".into(), february)],
            SOURCE,
        );
        assert_eq!(both.names(), ["day", "sales", "note", SOURCE]);
        assert_eq!(both.shape(), (3, 4));
        assert_eq!(both.kind("sales"), Some(Kind::Numeric));
        assert_eq!(both.kind("day"), Some(Kind::Date));
        let note = both.column("note").unwrap();
        assert_eq!(note.validity().nulls(), 2);
        let origin = both.column(SOURCE).unwrap();
        assert_eq!(origin.cell(2), Cell::Text("feb.csv"));
    }

    #[test]
    fn reads_the_most_common_kind_of_file_in_a_folder() {
        let dir = std::env::temp_dir().join(format!("sera-append-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for month in 1..=3 {
            std::fs::write(
                dir.join(format!("2025-{month:02}.csv")),
                format!("region,sales\nNorth,{month}\nSouth,{}\n", month * 10),
            )
            .unwrap();
        }
        std::fs::write(dir.join("notes.json"), "[{\"a\": 1}]").unwrap();
        std::fs::write(dir.join("readme.txt.bak"), "skip").unwrap();
        let table = folder(&dir).unwrap();
        assert_eq!(table.shape(), (6, 3));
        assert_eq!(
            table.column(SOURCE).unwrap().cell(5),
            Cell::Text("2025-03.csv")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
