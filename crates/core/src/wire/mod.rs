mod frame;

pub use frame::{Frame, Tag};

use crate::store::{Column, Validity};

pub const HEADER: usize = 16;

pub fn encode(column: &Column) -> Vec<u8> {
    match column {
        Column::Numeric(values, validity) => {
            let mut frame = Frame::new(Tag::Numeric, values.len(), 0);
            frame.extend(values.iter().map(|v| v.to_le_bytes()));
            frame.validity(validity);
            frame.finish()
        }
        Column::Text(codes, dictionary, validity) => {
            let mut frame = Frame::new(Tag::Text, codes.len(), dictionary.len());
            frame.extend(codes.iter().map(|c| c.to_le_bytes()));
            frame.align();
            frame.validity(validity);
            dictionary.values().for_each(|value| frame.text(value));
            frame.finish()
        }
    }
}

pub fn words(validity: &Validity) -> impl Iterator<Item = [u8; 8]> + '_ {
    validity.words().iter().map(|w| w.to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, ColumnBuilder};

    fn column(raw: &[&str]) -> Column {
        let mut builder = ColumnBuilder::default();
        raw.iter().for_each(|r| builder.push(Cell::parse(r)));
        builder.finish()
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn numeric_frames_hold_raw_doubles_then_validity_words() {
        let bytes = encode(&column(&["1.5", "", "-2"]));
        assert_eq!(bytes[0], Tag::Numeric as u8);
        assert_eq!(u64::from_le_bytes(bytes[8..16].try_into().unwrap()), 3);
        let value = |i: usize| {
            f64::from_le_bytes(
                bytes[HEADER + i * 8..HEADER + i * 8 + 8]
                    .try_into()
                    .unwrap(),
            )
        };
        assert_eq!((value(0), value(2)), (1.5, -2.0));
        assert_eq!(bytes[HEADER + 24], 0b101);
        assert_eq!(bytes.len(), HEADER + 24 + 8);
    }

    #[test]
    fn text_frames_hold_codes_validity_and_the_dictionary() {
        let bytes = encode(&column(&["north", "south", "", "north"]));
        assert_eq!(bytes[0], Tag::Text as u8);
        assert_eq!(u32_at(&bytes, 4), 2);
        let codes: Vec<_> = (0..4).map(|i| u32_at(&bytes, HEADER + i * 4)).collect();
        assert_eq!(codes, vec![0, 1, 0, 0]);
        let validity = HEADER + 16;
        assert_eq!(bytes[validity], 0b1011);
        let dictionary = validity + 8;
        assert_eq!(u32_at(&bytes, dictionary), 5);
        assert_eq!(&bytes[dictionary + 4..dictionary + 9], b"north");
        assert_eq!(&bytes[dictionary + 13..dictionary + 18], b"south");
    }

    #[test]
    fn doubles_start_on_an_eight_byte_boundary() {
        assert_eq!(HEADER % 8, 0);
        let bytes = encode(&column(&["a", "b", "c"]));
        assert_eq!((HEADER + 12).next_multiple_of(8), HEADER + 16);
        assert_eq!(bytes[HEADER + 16], 0b111);
    }
}
