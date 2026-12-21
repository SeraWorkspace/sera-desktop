mod disk;
mod fingerprint;
mod lru;

pub use disk::{Disk, Stored, DEFAULT_DISK_BUDGET, EXTENSION};
pub use fingerprint::{Fingerprint, Fnv};
pub use lru::{Cache, Usage, Weigh};

impl Weigh for crate::store::Table {
    fn weight(&self) -> usize {
        self.bytes()
    }
}
