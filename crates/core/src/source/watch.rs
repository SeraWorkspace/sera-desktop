use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::store::Table;

use super::SourceError;

pub const STEP: usize = 1 << 16;

#[derive(Debug)]
pub struct Watch(AtomicUsize, AtomicUsize, AtomicBool, usize);

impl Default for Watch {
    fn default() -> Self {
        Self::new(usize::MAX)
    }
}

impl Watch {
    pub fn new(rows: usize) -> Self {
        Self(
            AtomicUsize::new(0),
            AtomicUsize::new(0),
            AtomicBool::new(false),
            rows,
        )
    }

    pub fn rows(&self) -> usize {
        self.3
    }

    pub fn budgeted(&self) -> bool {
        self.3 != usize::MAX
    }

    pub fn begin(&self, total: usize) {
        self.0.store(0, Ordering::Relaxed);
        self.1.store(total, Ordering::Relaxed);
    }

    pub fn advance(&self, bytes: usize) -> Result<(), SourceError> {
        self.0.fetch_add(bytes, Ordering::Relaxed);
        self.check()
    }

    pub fn finish(&self) {
        self.0
            .store(self.1.load(Ordering::Relaxed), Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.2.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.2.load(Ordering::Relaxed)
    }

    pub fn check(&self) -> Result<(), SourceError> {
        match self.cancelled() {
            true => Err(SourceError::Cancelled),
            false => Ok(()),
        }
    }

    pub fn progress(&self) -> (usize, usize) {
        let total = self.1.load(Ordering::Relaxed);
        (self.0.load(Ordering::Relaxed).min(total), total)
    }

    pub fn fraction(&self) -> f64 {
        match self.progress() {
            (_, 0) => 0.0,
            (read, total) => read as f64 / total as f64,
        }
    }

    pub fn head(&self, table: Table) -> Table {
        let (rows, width) = table.shape();
        match rows > self.3 {
            true => {
                let kept: Vec<u32> = (0..self.3 as u32).collect();
                table.select(Some(&kept), &(0..width).collect::<Vec<_>>())
            }
            false => table,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn reports_progress_cancels_and_cuts_to_the_budget() {
        let watch = Watch::new(2);
        watch.begin(10);
        assert_eq!(watch.fraction(), 0.0);
        watch.advance(4).unwrap();
        assert_eq!(watch.progress(), (4, 10));
        watch.advance(40).unwrap();
        assert_eq!(watch.fraction(), 1.0);
        let mut builder = TableBuilder::new(["n"]);
        (0..5).for_each(|i| builder.push_row([i.to_string()]));
        assert_eq!(watch.head(builder.finish()).shape(), (2, 1));
        assert!(watch.budgeted() && !Watch::default().budgeted());
        watch.cancel();
        assert_eq!(watch.advance(1), Err(SourceError::Cancelled));
        assert_eq!(watch.check(), Err(SourceError::Cancelled));
    }
}
