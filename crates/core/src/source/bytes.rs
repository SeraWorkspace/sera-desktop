use std::{borrow::Cow, fs::File, ops::Deref, path::Path};

use memmap2::Mmap;

use super::SourceError;

pub const MAP_THRESHOLD: u64 = 1 << 20;

pub enum Bytes {
    Owned(Vec<u8>),
    Mapped(Mmap),
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Owned(bytes) => bytes,
            Bytes::Mapped(map) => map,
        }
    }
}

impl Bytes {
    pub fn load(path: &Path) -> Result<Self, SourceError> {
        let file = File::open(path).map_err(SourceError::io)?;
        let len = file.metadata().map_err(SourceError::io)?.len();
        match len >= MAP_THRESHOLD {
            true => unsafe { Mmap::map(&file) }
                .map(Bytes::Mapped)
                .map_err(SourceError::io),
            false => std::fs::read(path)
                .map(Bytes::Owned)
                .map_err(SourceError::io),
        }
    }

    pub fn is_mapped(&self) -> bool {
        matches!(self, Bytes::Mapped(_))
    }

    pub fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_large_files_and_reads_small_ones() {
        let dir = std::env::temp_dir().join(format!("sera-bytes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (small, large) = (dir.join("small.csv"), dir.join("large.csv"));
        std::fs::write(&small, "a\n1\n").unwrap();
        std::fs::write(&large, vec![b'7'; MAP_THRESHOLD as usize]).unwrap();
        let (small, large) = (Bytes::load(&small).unwrap(), Bytes::load(&large).unwrap());
        assert!(!small.is_mapped() && large.is_mapped());
        assert_eq!(&*small.text(), "a\n1\n");
        assert_eq!(large.len(), MAP_THRESHOLD as usize);
        drop((small, large));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
