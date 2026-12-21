use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::{
    source::Bytes,
    store::{codec, Table},
};

use super::Fingerprint;

pub const EXTENSION: &str = "seratable";
pub const DEFAULT_DISK_BUDGET: u64 = 4 << 30;

#[derive(Clone, Debug)]
pub struct Disk(PathBuf, u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stored(pub usize, pub u64);

impl Disk {
    pub fn new(dir: impl Into<PathBuf>, budget: u64) -> Self {
        Self(dir.into(), budget)
    }

    pub fn dir(&self) -> &Path {
        &self.0
    }

    fn file(&self, key: Fingerprint) -> PathBuf {
        self.0.join(format!("{key}.{EXTENSION}"))
    }

    fn entries(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        fs::read_dir(&self.0)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == EXTENSION))
            .filter_map(|path| {
                let meta = fs::metadata(&path).ok()?;
                Some((path, meta.len(), meta.modified().ok()?))
            })
            .collect()
    }

    pub fn load(&self, key: Fingerprint) -> Option<Table> {
        let file = self.file(key);
        let table = Bytes::load(&file)
            .ok()
            .and_then(|bytes| codec::decode(&bytes));
        match &table {
            Some(_) => drop(
                fs::File::options()
                    .append(true)
                    .open(&file)
                    .and_then(|f| f.set_modified(SystemTime::now())),
            ),
            None => drop(fs::remove_file(&file)),
        }
        table
    }

    pub fn store(&self, key: Fingerprint, table: &Table) -> std::io::Result<()> {
        let bytes = codec::encode(table);
        if bytes.len() as u64 > self.1 {
            return Ok(());
        }
        fs::create_dir_all(&self.0)?;
        let file = self.file(key);
        let partial = file.with_extension("partial");
        fs::write(&partial, bytes)?;
        fs::rename(&partial, &file)?;
        self.prune();
        Ok(())
    }

    pub fn prune(&self) {
        let mut entries = self.entries();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.2));
        let mut kept = 0;
        entries.into_iter().for_each(|(path, len, _)| {
            kept += len;
            if kept > self.1 {
                drop(fs::remove_file(path));
            }
        });
    }

    pub fn usage(&self) -> Stored {
        let entries = self.entries();
        Stored(entries.len(), entries.iter().map(|e| e.1).sum())
    }

    pub fn budget(&self) -> u64 {
        self.1
    }

    pub fn clear(&self) -> usize {
        self.entries()
            .into_iter()
            .filter(|(path, ..)| fs::remove_file(path).is_ok())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(rows: usize) -> Table {
        let mut builder = TableBuilder::new(["n", "city"]);
        (0..rows).for_each(|i| builder.push_row([i.to_string(), ["a", "b"][i % 2].to_owned()]));
        builder.finish()
    }

    #[test]
    fn stores_loads_prunes_the_oldest_and_drops_damaged_files() {
        let dir = std::env::temp_dir().join(format!("sera-disk-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        let one = codec::encode(&table(100)).len() as u64;
        let disk = Disk::new(&dir, one * 2 + one / 2);
        assert!(disk.load(Fingerprint(1)).is_none());
        disk.store(Fingerprint(1), &table(100)).unwrap();
        assert_eq!(disk.load(Fingerprint(1)).unwrap().shape(), (100, 2));
        std::thread::sleep(std::time::Duration::from_millis(30));
        disk.store(Fingerprint(2), &table(100)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        disk.store(Fingerprint(3), &table(100)).unwrap();
        assert_eq!(disk.usage(), Stored(2, one * 2));
        assert!(disk.load(Fingerprint(1)).is_none());
        assert!(disk.load(Fingerprint(3)).is_some());
        fs::write(disk.file(Fingerprint(3)), b"SERATBL1 broken").unwrap();
        assert!(disk.load(Fingerprint(3)).is_none());
        assert!(!disk.file(Fingerprint(3)).exists());
        Disk::new(&dir, 1)
            .store(Fingerprint(4), &table(10))
            .unwrap();
        assert!(!disk.file(Fingerprint(4)).exists());
        assert_eq!(disk.clear(), 1);
        assert_eq!(disk.usage(), Stored::default());
        fs::remove_dir_all(dir).unwrap();
    }
}
