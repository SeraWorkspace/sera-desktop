use std::{
    collections::HashMap,
    io::{self, Write},
    sync::Arc,
};

use arrow_array::{ArrayRef, Float64Array, RecordBatch, StringArray, TimestampMillisecondArray};
use arrow_schema::{DataType, Field, Schema, TimeUnit};
use parquet::{
    arrow::ArrowWriter,
    basic::{Compression, ZstdLevel},
    file::properties::WriterProperties,
};

use super::Sink;
use crate::store::{Column, Precision, Table};

pub(super) const BATCH: usize = 1 << 16;

fn kind(column: &Column) -> DataType {
    match column {
        Column::Numeric(..) => DataType::Float64,
        Column::Date(..) => DataType::Timestamp(TimeUnit::Millisecond, None),
        Column::Text(..) => DataType::Utf8,
    }
}

pub(super) fn field(name: &str, column: &Column) -> Field {
    let field = Field::new(name, kind(column), true);
    match column.precision() {
        Some(precision) => field.with_metadata(HashMap::from([(
            Precision::METADATA.to_owned(),
            precision.label().to_owned(),
        )])),
        None => field,
    }
}

pub(super) fn slice(column: &Column, rows: std::ops::Range<usize>) -> ArrayRef {
    let valid = column.validity();
    match column {
        Column::Numeric(values, _) => Arc::new(Float64Array::from_iter(
            rows.map(|r| valid.get(r).then_some(values[r])),
        )),
        Column::Date(values, _, _) => Arc::new(TimestampMillisecondArray::from_iter(
            rows.map(|r| valid.get(r).then_some(values[r] as i64)),
        )),
        Column::Text(codes, dictionary, _) => {
            Arc::new(StringArray::from_iter(rows.map(|r| {
                valid.get(r).then(|| dictionary.get(codes[r])).flatten()
            })))
        }
    }
}

pub(super) fn failed(error: impl std::error::Error + Send + Sync + 'static) -> io::Error {
    io::Error::other(error)
}

fn drain(writer: &mut ArrowWriter<Vec<u8>>, out: &mut dyn Write) -> io::Result<()> {
    let buffered = std::mem::take(writer.inner_mut());
    out.write_all(&buffered)
}

fn parquet(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    let schema = Arc::new(Schema::new(
        table
            .columns()
            .map(|(name, column)| field(name, column))
            .collect::<Vec<_>>(),
    ));
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .build();
    let mut writer =
        ArrowWriter::try_new(Vec::new(), schema.clone(), Some(properties)).map_err(failed)?;
    let rows = table.shape().0;
    (0..rows).step_by(BATCH).try_for_each(|start| {
        let range = start..(start + BATCH).min(rows);
        let arrays = table
            .columns()
            .map(|(_, column)| slice(column, range.clone()))
            .collect();
        let batch = RecordBatch::try_new(schema.clone(), arrays).map_err(failed)?;
        writer.write(&batch).map_err(failed)?;
        drain(&mut writer, out)
    })?;
    out.write_all(&writer.into_inner().map_err(failed)?)
}

inventory::submit! { Sink("parquet", "Apache Parquet", &parquet) }

#[cfg(test)]
mod tests {
    use arrow_schema::{DataType, TimeUnit};
    use bytes::Bytes;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

    use crate::{sink::find, store::TableBuilder};

    #[test]
    fn writes_typed_nullable_columns_that_read_back() {
        let mut builder = TableBuilder::new(["city", "sales", "day"]);
        (0..70_000).for_each(|i| {
            let sales = match i % 7 {
                0 => String::new(),
                n => n.to_string(),
            };
            builder.push_row([
                format!("c{}", i % 3),
                sales,
                format!("2024-01-0{}", 1 + i % 9),
            ]);
        });
        let written = find("PARQUET").unwrap().bytes(&builder.finish()).unwrap();
        let batches: Vec<_> = ParquetRecordBatchReaderBuilder::try_new(Bytes::from(written))
            .unwrap()
            .build()
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let schema = batches[0].schema();
        assert_eq!(batches.iter().map(|b| b.num_rows()).sum::<usize>(), 70_000);
        assert_eq!(
            batches
                .iter()
                .map(|b| b.column(1).null_count())
                .sum::<usize>(),
            10_000
        );
        assert_eq!(schema.field(0).data_type(), &DataType::Utf8);
        assert_eq!(schema.field(1).data_type(), &DataType::Float64);
        assert_eq!(
            schema.field(2).data_type(),
            &DataType::Timestamp(TimeUnit::Millisecond, None)
        );
    }
    #[test]
    fn keeps_the_precision_of_dates_through_a_round_trip() {
        let mut builder = TableBuilder::new(["month", "n"]);
        builder.push_row(["2025-01", "1"]);
        builder.push_row(["2025-02", "2"]);
        let written = find("parquet").unwrap().bytes(&builder.finish()).unwrap();
        let table = crate::source::for_extension("parquet")
            .unwrap()
            .read(&written)
            .unwrap();
        assert_eq!(table.row(1).next().unwrap().to_string(), "2025-02");
    }
}
