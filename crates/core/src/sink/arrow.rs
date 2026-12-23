use std::{
    io::{self, Write},
    sync::Arc,
};

use arrow_array::RecordBatch;
use arrow_ipc::writer::FileWriter;
use arrow_schema::Schema;

use super::{
    parquet::{failed, field, slice, BATCH},
    Sink,
};
use crate::store::Table;

fn arrow(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    let schema = Arc::new(Schema::new(
        table
            .columns()
            .map(|(name, column)| field(name, column))
            .collect::<Vec<_>>(),
    ));
    let mut writer = FileWriter::try_new(io::BufWriter::new(out), &schema).map_err(failed)?;
    let rows = table.shape().0;
    (0..rows).step_by(BATCH).try_for_each(|start| {
        let range = start..(start + BATCH).min(rows);
        let arrays = table
            .columns()
            .map(|(_, column)| slice(column, range.clone()))
            .collect();
        let batch = RecordBatch::try_new(schema.clone(), arrays).map_err(failed)?;
        writer.write(&batch).map_err(failed)
    })?;
    writer.finish().map_err(failed)?;
    writer.into_inner().map_err(failed)?.flush()
}

inventory::submit! { Sink("arrow", "Apache Arrow IPC", &arrow) }

#[cfg(test)]
mod tests {
    use crate::{sink::find, source::for_extension, store::TableBuilder};

    #[test]
    fn writes_an_arrow_file_that_reads_back_typed() {
        let mut builder = TableBuilder::new(["city", "sales", "day"]);
        (0..70_000).for_each(|i| {
            let sales = match i % 5 {
                0 => String::new(),
                n => n.to_string(),
            };
            builder.push_row([format!("c{}", i % 3), sales, "2024-01-02".to_owned()]);
        });
        let table = builder.finish();
        let written = find("arrow").unwrap().bytes(&table).unwrap();
        let read = for_extension("arrow").unwrap().read(&written).unwrap();
        assert_eq!(read.shape(), (70_000, 3));
        assert_eq!(read.kind("sales"), table.kind("sales"));
        assert_eq!(read.kind("day"), table.kind("day"));
        let row = |r: usize| read.row(r).map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(row(1), ["c1", "1", "2024-01-02"]);
        assert_eq!(row(5)[1], "");
    }
}
