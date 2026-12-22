use std::{borrow::Cow, io::Cursor};

use arrow_array::{
    cast::AsArray,
    types::{Float64Type, TimestampMillisecondType},
    Array, ArrayRef, RecordBatch,
};
use arrow_cast::cast;
use arrow_ipc::reader::{FileReader, StreamReader};
use arrow_schema::{ArrowError, DataType, Field, SchemaRef, TimeUnit};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

use crate::store::{Cell, ColumnBuilder, Precision, Table, TableBuilder};

use super::{header, Source, SourceEntry, SourceError, Watch};

pub const BATCH: usize = 64 << 10;

pub type Batches<'a> = Box<dyn Iterator<Item = Result<RecordBatch, ArrowError>> + 'a>;
pub type Opened<'a> = (SchemaRef, usize, Batches<'a>);
pub type Open = for<'a> fn(&'a [u8]) -> Result<Opened<'a>, SourceError>;

pub struct Columnar(pub &'static str, pub &'static [&'static str], pub Open);

#[derive(Clone, Copy)]
enum Lane {
    Number,
    Date(Precision),
    Text,
}

impl Lane {
    fn of(field: &Field) -> Self {
        let stored = field
            .metadata()
            .get(Precision::METADATA)
            .and_then(|label| Precision::from_label(label));
        match (Self::typed(field.data_type()), stored) {
            (Lane::Date(_), Some(precision)) => Lane::Date(precision),
            (lane, _) => lane,
        }
    }

    fn typed(kind: &DataType) -> Self {
        match kind {
            DataType::Date32 | DataType::Date64 => Lane::Date(Precision::Day),
            DataType::Timestamp(TimeUnit::Second, _) => Lane::Date(Precision::Second),
            DataType::Timestamp(..) => Lane::Date(Precision::Milli),
            kind if kind.is_numeric() => Lane::Number,
            _ => Lane::Text,
        }
    }

    fn target(self) -> DataType {
        match self {
            Lane::Number => DataType::Float64,
            Lane::Date(_) => DataType::Timestamp(TimeUnit::Millisecond, None),
            Lane::Text => DataType::Utf8,
        }
    }

    fn push(self, builder: &mut ColumnBuilder, array: &ArrayRef) {
        let Ok(values) = cast(array, &self.target()) else {
            return (0..array.len()).for_each(|_| builder.push(Cell::Empty));
        };
        match self {
            Lane::Number => values.as_primitive::<Float64Type>().iter().for_each(|v| {
                builder.push(
                    v.filter(|n| n.is_finite())
                        .map_or(Cell::Empty, Cell::Number),
                )
            }),
            Lane::Date(precision) => values
                .as_primitive::<TimestampMillisecondType>()
                .iter()
                .for_each(|v| {
                    builder.push(v.map_or(Cell::Empty, |ms| Cell::Date(ms as f64, precision)))
                }),
            Lane::Text => values
                .as_string::<i32>()
                .iter()
                .for_each(|v| builder.push(v.map_or(Cell::Empty, Cell::parse))),
        }
    }
}

fn fault(error: impl ToString) -> SourceError {
    SourceError::Malformed(error.to_string())
}

fn parquet(bytes: &[u8]) -> Result<Opened<'_>, SourceError> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(bytes::Bytes::copy_from_slice(bytes))
        .map_err(fault)?;
    let rows = builder.metadata().file_metadata().num_rows().max(0) as usize;
    let schema = builder.schema().clone();
    let reader = builder.with_batch_size(BATCH).build().map_err(fault)?;
    Ok((schema, rows.div_ceil(BATCH), Box::new(reader)))
}

fn file(bytes: &[u8]) -> Result<Opened<'_>, SourceError> {
    let reader = FileReader::try_new(Cursor::new(bytes), None).map_err(fault)?;
    Ok((reader.schema(), reader.num_batches(), Box::new(reader)))
}

fn stream(bytes: &[u8]) -> Result<Opened<'_>, SourceError> {
    let reader = StreamReader::try_new(Cursor::new(bytes), None).map_err(fault)?;
    Ok((reader.schema(), 0, Box::new(reader)))
}

impl Source for Columnar {
    fn id(&self) -> &'static str {
        self.0
    }

    fn extensions(&self) -> &'static [&'static str] {
        self.1
    }

    fn read(&self, bytes: &[u8]) -> Result<Table, SourceError> {
        self.stream(bytes, &Watch::default())
    }

    fn stream(&self, bytes: &[u8], watch: &Watch) -> Result<Table, SourceError> {
        let (schema, total, batches) = (self.2)(bytes)?;
        watch.begin(total);
        let header: Vec<Cow<'_, str>> = schema
            .fields()
            .iter()
            .map(|field| Cow::Borrowed(field.name().as_str()))
            .collect();
        if header.is_empty() {
            return Err(SourceError::Empty);
        }
        let lanes: Vec<Lane> = schema.fields().iter().map(|f| Lane::of(f)).collect();
        let mut builders: Vec<ColumnBuilder> =
            lanes.iter().map(|_| ColumnBuilder::default()).collect();
        let mut rows = 0;
        for batch in batches {
            let batch = batch.map_err(fault)?;
            lanes
                .iter()
                .zip(&mut builders)
                .zip(batch.columns())
                .for_each(|((lane, builder), array)| lane.push(builder, array));
            rows += batch.num_rows();
            watch.advance(1)?;
            if rows >= watch.rows() {
                break;
            }
        }
        watch.finish();
        Ok(watch.head(TableBuilder::from_columns(header::names(&header), builders).finish()))
    }
}

inventory::submit! { SourceEntry(&Columnar("parquet", &["parquet", "parq", "pq"], parquet)) }
inventory::submit! { SourceEntry(&Columnar("arrow", &["arrow", "feather", "ipc"], file)) }
inventory::submit! { SourceEntry(&Columnar("arrows", &["arrows"], stream)) }

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{
        BooleanArray, Date32Array, Float64Array, Int32Array, StringArray, TimestampMillisecondArray,
    };
    use arrow_ipc::writer::{FileWriter, StreamWriter};
    use arrow_schema::{Field, Schema};
    use parquet::arrow::ArrowWriter;

    use super::*;
    use crate::store::Kind;

    fn batch(from: i32, rows: i32) -> RecordBatch {
        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int32, false),
            Field::new("price", DataType::Float64, true),
            Field::new("city", DataType::Utf8, true),
            Field::new("day", DataType::Date32, true),
            Field::new("at", DataType::Timestamp(TimeUnit::Millisecond, None), true),
            Field::new("ok", DataType::Boolean, true),
        ]));
        let ids: Vec<i32> = (from..from + rows).collect();
        let columns: Vec<ArrayRef> = vec![
            Arc::new(Int32Array::from(ids.clone())),
            Arc::new(Float64Array::from_iter(
                ids.iter().map(|i| (i % 3 != 0).then_some(*i as f64 * 1.5)),
            )),
            Arc::new(StringArray::from_iter(ids.iter().map(|i| {
                (i % 4 != 0).then(|| ["Paris", "Lyon"][*i as usize % 2])
            }))),
            Arc::new(Date32Array::from_iter(ids.iter().map(|i| Some(19_723 + i)))),
            Arc::new(TimestampMillisecondArray::from_iter(
                ids.iter()
                    .map(|i| Some(1_704_067_200_000 + *i as i64 * 60_000)),
            )),
            Arc::new(BooleanArray::from_iter(
                ids.iter().map(|i| Some(i % 2 == 0)),
            )),
        ];
        RecordBatch::try_new(schema, columns).unwrap()
    }

    fn parquet_file(batches: &[RecordBatch]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut writer = ArrowWriter::try_new(&mut bytes, batches[0].schema(), None).unwrap();
        batches.iter().for_each(|b| writer.write(b).unwrap());
        writer.close().unwrap();
        bytes
    }

    fn ipc_file(batches: &[RecordBatch]) -> Vec<u8> {
        let mut writer = FileWriter::try_new(Vec::new(), &batches[0].schema()).unwrap();
        batches.iter().for_each(|b| writer.write(b).unwrap());
        writer.into_inner().unwrap()
    }

    fn ipc_stream(batches: &[RecordBatch]) -> Vec<u8> {
        let mut writer = StreamWriter::try_new(Vec::new(), &batches[0].schema()).unwrap();
        batches.iter().for_each(|b| writer.write(b).unwrap());
        writer.into_inner().unwrap()
    }

    #[test]
    fn reads_every_columnar_format_into_typed_columns() {
        let batches = [batch(0, 6), batch(6, 6)];
        let files = [
            ("parquet", parquet_file(&batches)),
            ("arrow", ipc_file(&batches)),
            ("arrows", ipc_stream(&batches)),
        ];
        for (ext, bytes) in files {
            let table = super::super::for_extension(ext)
                .unwrap()
                .read(&bytes)
                .unwrap();
            assert_eq!(table.shape(), (12, 6), "{ext}");
            let kinds: Vec<Kind> = table.columns().map(|(_, c)| c.kind()).collect();
            assert_eq!(
                kinds,
                [
                    Kind::Numeric,
                    Kind::Numeric,
                    Kind::Categorical,
                    Kind::Date,
                    Kind::Date,
                    Kind::Categorical
                ],
                "{ext}"
            );
            let row = |r: usize| table.row(r).map(|c| c.to_string()).collect::<Vec<_>>();
            assert_eq!(row(0)[..3], ["0", "", ""]);
            assert_eq!(row(7)[..3], ["7", "10.5", "Lyon"]);
            assert_eq!(row(7)[3], "2024-01-08");
            assert_eq!(row(7)[5], "false");
        }
    }

    #[test]
    fn honours_the_row_budget_the_progress_and_cancel() {
        let batches = [batch(0, 5), batch(5, 5), batch(10, 5)];
        let bytes = ipc_file(&batches);
        let source = Columnar("arrow", &["arrow"], file);
        let watch = Watch::new(7);
        assert_eq!(source.stream(&bytes, &watch).unwrap().shape(), (7, 6));
        assert_eq!(watch.progress(), (3, 3));
        let cancelled = Watch::default();
        cancelled.cancel();
        assert_eq!(
            source.stream(&bytes, &cancelled).unwrap_err(),
            SourceError::Cancelled
        );
        assert!(matches!(
            Columnar("parquet", &["parquet"], parquet).read(b"PAR1 nope"),
            Err(SourceError::Malformed(_))
        ));
    }
}
