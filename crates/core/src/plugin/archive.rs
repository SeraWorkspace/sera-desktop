use std::{
    fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use zip::{write::SimpleFileOptions, CompressionMethod, DateTime, ZipArchive, ZipWriter};

use super::{Problem, MANIFEST};

pub const EXTENSION: &str = "seraplugin";
pub const LIMIT: u64 = 64 * 1024 * 1024;
const NAME: &str = "archive";

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

fn files(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(folder)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !hidden(path))
        .collect();
    entries.sort();
    entries
        .into_iter()
        .try_for_each(|path| match path.is_dir() {
            true => files(&path, found),
            false => {
                found.push(path);
                Ok(())
            }
        })
}

fn named(folder: &Path, path: &Path) -> String {
    path.strip_prefix(folder)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

pub fn pack(folder: &Path) -> io::Result<Vec<u8>> {
    if !folder.join(MANIFEST).is_file() {
        return Err(io::Error::other(format!(
            "{} has no {MANIFEST}",
            folder.display()
        )));
    }
    let mut found = Vec::new();
    files(folder, &mut found)?;
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for path in found {
        writer
            .start_file(named(folder, &path), options)
            .map_err(io::Error::other)?;
        writer.write_all(&fs::read(&path)?)?;
    }
    Ok(writer.finish().map_err(io::Error::other)?.into_inner())
}

fn broken(message: impl ToString) -> Problem {
    Problem::in_file(NAME, message.to_string())
}

pub fn root(folder: &Path) -> Result<PathBuf, Problem> {
    if folder.join(MANIFEST).is_file() {
        return Ok(folder.to_owned());
    }
    let inner: Vec<_> = fs::read_dir(folder)
        .map_err(broken)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(MANIFEST).is_file())
        .collect();
    match inner.as_slice() {
        [only] => Ok(only.clone()),
        [] => Err(broken(format!("no {MANIFEST} inside"))),
        _ => Err(broken(format!("more than one {MANIFEST} inside"))),
    }
}

pub fn unpack(bytes: &[u8], into: &Path) -> Result<PathBuf, Problem> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let mut total = 0u64;
    for at in 0..archive.len() {
        let mut file = archive.by_index(at).map_err(broken)?;
        let name = file.enclosed_name().ok_or_else(|| {
            broken(format!(
                "{} points outside the plugin",
                String::from_utf8_lossy(file.name_raw())
            ))
        })?;
        total = total.saturating_add(file.size());
        if total > LIMIT {
            return Err(broken(format!(
                "holds more than {} MB",
                LIMIT / 1024 / 1024
            )));
        }
        let target = into.join(name);
        if file.is_dir() {
            fs::create_dir_all(&target).map_err(broken)?;
            continue;
        }
        target
            .parent()
            .map(fs::create_dir_all)
            .transpose()
            .map_err(broken)?;
        let mut content = Vec::new();
        file.read_to_end(&mut content).map_err(broken)?;
        fs::write(&target, content).map_err(broken)?;
    }
    root(into)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-archive-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("data")).unwrap();
        folder
    }

    #[test]
    fn packs_the_same_bytes_twice_and_unpacks_them_back() {
        let source = folder("source");
        fs::write(source.join(MANIFEST), r#"{ "name": "Packed" }"#).unwrap();
        fs::write(source.join("main.rhai"), "fn read(text) { text }").unwrap();
        fs::write(source.join("data").join("sample.pipes"), "a|b").unwrap();
        fs::create_dir_all(source.join(".git")).unwrap();
        fs::write(source.join(".git").join("HEAD"), "ref").unwrap();
        let packed = pack(&source).unwrap();
        assert_eq!(sha256(&packed), sha256(&pack(&source).unwrap()));
        assert_eq!(sha256(&packed).len(), 64);
        let target = folder("target");
        let root = unpack(&packed, &target).unwrap();
        assert_eq!(root, target);
        assert_eq!(
            fs::read_to_string(root.join("data").join("sample.pipes")).unwrap(),
            "a|b"
        );
        assert!(!root.join(".git").exists());
    }

    #[test]
    fn finds_a_plugin_one_folder_down_and_refuses_the_rest() {
        let outer = folder("outer");
        fs::create_dir_all(outer.join("inner")).unwrap();
        fs::write(outer.join("inner").join(MANIFEST), "{}").unwrap();
        assert_eq!(root(&outer).unwrap(), outer.join("inner"));
        assert!(root(&outer.join("data"))
            .unwrap_err()
            .to_string()
            .contains("no plugin.json"));
        assert!(unpack(b"not a zip", &outer).is_err());
        assert!(pack(&outer.join("data")).is_err());
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
