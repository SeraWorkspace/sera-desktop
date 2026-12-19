use crate::store::Validity;

use super::{words, HEADER};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tag {
    Numeric = 1,
    Text = 2,
}

pub struct Frame(Vec<u8>);

impl Frame {
    pub fn new(tag: Tag, rows: usize, entries: usize) -> Self {
        let mut bytes = Vec::with_capacity(HEADER + rows * 8);
        bytes.extend([tag as u8, 0, 0, 0]);
        bytes.extend((entries as u32).to_le_bytes());
        bytes.extend((rows as u64).to_le_bytes());
        Self(bytes)
    }

    pub fn extend<const N: usize, I: IntoIterator<Item = [u8; N]>>(&mut self, chunks: I) {
        chunks.into_iter().for_each(|chunk| self.0.extend(chunk));
    }

    pub fn align(&mut self) {
        let aligned = self.0.len().next_multiple_of(8);
        self.0.resize(aligned, 0);
    }

    pub fn validity(&mut self, validity: &Validity) {
        self.extend(words(validity));
    }

    pub fn text(&mut self, value: &str) {
        self.0.extend((value.len() as u32).to_le_bytes());
        self.0.extend(value.as_bytes());
    }

    pub fn finish(self) -> Vec<u8> {
        self.0
    }
}
