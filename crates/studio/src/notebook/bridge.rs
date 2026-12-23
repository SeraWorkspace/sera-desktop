use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use serde_json::{json, Value};

use sera_desktop_core::{sink, Fingerprint, Table};

use super::{lock, Shared};

const ARROW: &str = "arrow";
const CSV: &str = "csv";
const KEPT: usize = 6;
const STAGING: &str = "partial";

static STAMP: AtomicU64 = AtomicU64::new(0);

pub struct Parcel<'a>(pub &'a Table, pub Fingerprint);

pub fn root() -> PathBuf {
    std::env::temp_dir()
        .join("sera-bridge")
        .join(std::process::id().to_string())
}

pub fn outbox(notebook: &Path) -> PathBuf {
    root().join(Fingerprint::of(&notebook).to_string())
}

fn inbox() -> PathBuf {
    root().join("datasets")
}

fn age(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn prune(folder: &Path) {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    files.sort_by_key(|path| std::cmp::Reverse(age(path)));
    files
        .iter()
        .skip(KEPT)
        .for_each(|path| drop(fs::remove_file(path)));
}

impl Parcel<'_> {
    fn staged(&self, extension: &str) -> io::Result<PathBuf> {
        let folder = inbox();
        let file = folder.join(format!("{}.{extension}", self.1));
        if file.is_file() {
            return Ok(file);
        }
        fs::create_dir_all(&folder)?;
        let writer = sink::find(extension)
            .ok_or_else(|| io::Error::other(format!("no {extension} writer")))?;
        let partial = file.with_extension(STAGING);
        let mut out = fs::File::create(&partial)?;
        writer.write(self.0, &mut out)?;
        drop(out);
        fs::rename(&partial, &file)?;
        prune(&folder);
        Ok(file)
    }

    pub fn send(&self, kernel: &Shared, name: &str, library: &str) -> io::Result<Value> {
        let arrow = self.staged(ARROW)?;
        let reply = lock(kernel).load(name, &arrow, library, ARROW)?;
        let (mut reply, format) = match reply["missing"].is_string() {
            true => {
                let csv = self.staged(CSV)?;
                (lock(kernel).load(name, &csv, library, CSV)?, CSV)
            }
            false => (reply, ARROW),
        };
        reply["format"] = json!(format);
        Ok(reply)
    }
}

pub fn dump(kernel: &Shared, notebook: &Path, names: Option<&[String]>) -> io::Result<Value> {
    let folder = outbox(notebook);
    fs::create_dir_all(&folder)?;
    lock(kernel).dump(names, &folder, STAMP.fetch_add(1, Ordering::SeqCst))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notebook::{run, Kernels};
    use sera_desktop_core::TableBuilder;

    fn table(rows: usize) -> Table {
        let mut builder = TableBuilder::new(["region", "sales"]);
        (0..rows)
            .for_each(|i| builder.push_row([["North", "South"][i % 2].to_owned(), i.to_string()]));
        builder.finish()
    }

    #[test]
    fn a_table_goes_to_the_kernel_and_frames_come_back_as_files() {
        let python = crate::python::interpreter();
        let kernels = Kernels::default();
        let path = std::env::temp_dir().join(format!("sera-bridge-{}.ipynb", std::process::id()));
        let Ok(kernel) = kernels.get(&path, python) else {
            return;
        };
        if !run(&kernel, "import pandas")
            .map(|r| r["ok"] == true)
            .unwrap_or(false)
        {
            kernels.stop(&path);
            return;
        }
        let rows = table(1000);
        let sent = Parcel(&rows, Fingerprint(42))
            .send(&kernel, "sales", "pandas")
            .unwrap();
        assert_eq!(sent["loaded"], "sales");
        assert_eq!(sent["table"]["total"], 1000);
        assert_eq!(sent["table"]["columns"], json!(["region", "sales"]));
        let shown = run(&kernel, "best = sales[sales['sales'] > 989]\nlen(best)").unwrap();
        assert_eq!(shown["outputs"][0]["data"]["text/plain"], "10");
        let names = vec!["best".to_owned(), "missing".to_owned()];
        let dumped = dump(&kernel, &path, Some(&names)).unwrap();
        assert_eq!(dumped["alive"], json!(["best", "sales"]));
        let frame = &dumped["frames"][0];
        assert_eq!(
            (frame["name"].as_str(), frame["rows"].as_u64()),
            (Some("best"), Some(10))
        );
        let file = PathBuf::from(frame["file"].as_str().unwrap());
        let back = sera_desktop_core::source::open(&file).unwrap();
        assert_eq!(back.shape(), (10, 2));
        assert_eq!(back.row(0).next().unwrap().to_string(), "North");
        kernels.stop(&path);
    }
}
