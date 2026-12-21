use super::{Column, Dictionary, Precision, Table, Validity};

pub const MAGIC: &[u8; 8] = b"SERATBL1";
const PRECISIONS: [Precision; 5] = [
    Precision::Month,
    Precision::Day,
    Precision::Minute,
    Precision::Second,
    Precision::Milli,
];

pub struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (head, rest) = (self.0.len() >= len).then(|| self.0.split_at(len))?;
        self.0 = rest;
        Some(head)
    }

    fn word(&mut self) -> Option<u64> {
        self.take(8)?.try_into().ok().map(u64::from_le_bytes)
    }

    fn len(&mut self) -> Option<usize> {
        usize::try_from(self.word()?).ok()
    }

    fn words<T, const N: usize>(&mut self, read: fn([u8; N]) -> T) -> Option<Vec<T>> {
        let count = self.len()?;
        let bytes = self.take(count.checked_mul(N)?)?;
        Some(
            bytes
                .chunks_exact(N)
                .map(|chunk| read(chunk.try_into().expect("chunks are exact")))
                .collect(),
        )
    }

    fn text(&mut self) -> Option<&'a str> {
        let len = self.len()?;
        std::str::from_utf8(self.take(len)?).ok()
    }
}

pub trait Codec: Sized {
    fn encode(&self, out: &mut Vec<u8>);
    fn decode(input: &mut Input<'_>) -> Option<Self>;
}

fn word(out: &mut Vec<u8>, value: usize) {
    out.extend_from_slice(&(value as u64).to_le_bytes());
}

fn text(out: &mut Vec<u8>, value: &str) {
    word(out, value.len());
    out.extend_from_slice(value.as_bytes());
}

impl Codec for Vec<f64> {
    fn encode(&self, out: &mut Vec<u8>) {
        word(out, self.len());
        out.reserve(self.len() * 8);
        self.iter()
            .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        input.words(f64::from_le_bytes)
    }
}

impl Codec for Vec<u32> {
    fn encode(&self, out: &mut Vec<u8>) {
        word(out, self.len());
        out.reserve(self.len() * 4);
        self.iter()
            .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        input.words(u32::from_le_bytes)
    }
}

impl Codec for Validity {
    fn encode(&self, out: &mut Vec<u8>) {
        word(out, self.len());
        word(out, self.words().len());
        self.words()
            .iter()
            .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        let len = input.len()?;
        let words = input.words(u64::from_le_bytes)?;
        (words.len() == len.div_ceil(64)).then(|| Validity::from_words(words, len))
    }
}

impl Codec for Dictionary {
    fn encode(&self, out: &mut Vec<u8>) {
        word(out, self.len());
        self.values().for_each(|value| text(out, value));
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        let mut dictionary = Dictionary::default();
        for _ in 0..input.len()? {
            dictionary.intern(input.text()?);
        }
        Some(dictionary)
    }
}

impl Codec for Precision {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(PRECISIONS.iter().position(|p| p == self).unwrap_or(0) as u8);
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        PRECISIONS.get(*input.take(1)?.first()? as usize).copied()
    }
}

impl Codec for Column {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Column::Numeric(values, validity) => {
                out.push(0);
                values.encode(out);
                validity.encode(out);
            }
            Column::Text(codes, dictionary, validity) => {
                out.push(1);
                codes.encode(out);
                dictionary.encode(out);
                validity.encode(out);
            }
            Column::Date(values, validity, precision) => {
                out.push(2);
                values.encode(out);
                validity.encode(out);
                precision.encode(out);
            }
        }
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        match input.take(1)?.first()? {
            0 => Some(Column::Numeric(
                Codec::decode(input)?,
                Codec::decode(input)?,
            )),
            1 => Some(Column::Text(
                Codec::decode(input)?,
                Codec::decode(input)?,
                Codec::decode(input)?,
            )),
            2 => Some(Column::Date(
                Codec::decode(input)?,
                Codec::decode(input)?,
                Codec::decode(input)?,
            )),
            _ => None,
        }
    }
}

impl Codec for Table {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(MAGIC);
        word(out, self.names().len());
        self.columns().for_each(|(name, column)| {
            text(out, name);
            column.encode(out);
        });
    }

    fn decode(input: &mut Input<'_>) -> Option<Self> {
        (input.take(MAGIC.len())? == MAGIC).then_some(())?;
        let width = input.len()?;
        let mut names = Vec::with_capacity(width.min(1 << 16));
        let mut columns = Vec::with_capacity(width.min(1 << 16));
        for _ in 0..width {
            names.push(input.text()?.to_owned());
            columns.push(Column::decode(input)?);
        }
        let rows = columns.first().map_or(0, Column::len);
        columns
            .iter()
            .all(|c| c.len() == rows)
            .then(|| Table::from_parts(names, columns))
    }
}

pub fn encode(table: &Table) -> Vec<u8> {
    let mut out = Vec::with_capacity(table.bytes() + 64);
    table.encode(&mut out);
    out
}

pub fn decode(bytes: &[u8]) -> Option<Table> {
    let mut input = Input::new(bytes);
    let table = Table::decode(&mut input)?;
    input.0.is_empty().then_some(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Kind, TableBuilder};

    #[test]
    fn a_table_survives_the_round_trip_and_rejects_damage() {
        let mut builder = TableBuilder::new(["n", "city", "day", "blank"]);
        (0..130).for_each(|i| {
            builder.push_row([
                match i % 5 {
                    0 => String::new(),
                    _ => format!("{}.25", i),
                },
                ["Paris", "Lyon", ""][i % 3].to_owned(),
                format!("2024-02-{:02}", i % 28 + 1),
                String::new(),
            ])
        });
        let table = builder.finish();
        let bytes = encode(&table);
        let back = decode(&bytes).unwrap();
        assert_eq!(back.names(), table.names());
        assert_eq!(back.shape(), (130, 4));
        let kinds = |t: &Table| t.columns().map(|(_, c)| c.kind()).collect::<Vec<Kind>>();
        assert_eq!(kinds(&back), kinds(&table));
        assert!((0..130).all(|r| back.row(r).eq(table.row(r))));
        assert_eq!(
            back.column("n").unwrap().validity().nulls(),
            table.column("n").unwrap().validity().nulls()
        );
        assert!(decode(&bytes[..bytes.len() - 1]).is_none());
        assert!(decode(b"SERATBL0").is_none());
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(decode(&longer).is_none());
    }
}
