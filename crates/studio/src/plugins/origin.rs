use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use sera_desktop_core::plugin::archive;

use crate::download;

pub type Accepts = fn(&str) -> bool;
pub type Fetch = fn(&str, &Path) -> Result<PathBuf, String>;

pub struct Origin(pub &'static str, pub &'static str, pub Accepts, pub Fetch);

impl Origin {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn accepts(&self, from: &str) -> bool {
        (self.2)(from)
    }

    pub fn fetch(&self, from: &str, into: &Path) -> Result<PathBuf, String> {
        (self.3)(from, into)
    }
}

inventory::collect!(Origin);

pub fn all() -> impl Iterator<Item = &'static Origin> {
    inventory::iter::<Origin>.into_iter()
}

pub fn of(from: &str) -> Option<&'static Origin> {
    all().find(|origin| origin.accepts(from))
}

const WEB: [&str; 2] = ["https://", "http://"];
const ARCHIVES: [&str; 2] = [archive::EXTENSION, "zip"];

fn web(from: &str) -> bool {
    WEB.iter().any(|scheme| from.starts_with(scheme))
}

fn packed(from: &str) -> bool {
    let path = from.split(['?', '#']).next().unwrap_or(from);
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ARCHIVES
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn folder(from: &str) -> bool {
    !web(from) && Path::new(from).is_dir()
}

fn file(from: &str) -> bool {
    !web(from) && packed(from) && Path::new(from).is_file()
}

fn link(from: &str) -> bool {
    web(from) && packed(from)
}

fn repository(from: &str) -> bool {
    from.starts_with("git@") || (web(from) && !packed(from))
}

fn found(into: &Path) -> Result<PathBuf, String> {
    archive::root(into).map_err(|problem| problem.to_string())
}

fn mirror(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    fs::read_dir(from)?.flatten().try_for_each(|entry| {
        let name = entry.file_name();
        let target = to.join(&name);
        match (
            name.to_string_lossy().starts_with('.'),
            entry.path().is_dir(),
        ) {
            (true, _) => Ok(()),
            (false, true) => mirror(&entry.path(), &target),
            (false, false) => fs::copy(entry.path(), target).map(drop),
        }
    })
}

fn copy(from: &str, into: &Path) -> Result<PathBuf, String> {
    let source = archive::root(Path::new(from)).map_err(|problem| problem.to_string())?;
    mirror(&source, into).map_err(|error| error.to_string())?;
    found(into)
}

fn unpack(from: &str, into: &Path) -> Result<PathBuf, String> {
    let bytes = fs::read(from).map_err(|error| format!("{from}: {error}"))?;
    archive::unpack(&bytes, into).map_err(|problem| problem.to_string())
}

fn download(from: &str, into: &Path) -> Result<PathBuf, String> {
    let bytes = download::bytes(from, archive::LIMIT)?;
    archive::unpack(&bytes, into).map_err(|problem| problem.to_string())
}

fn clone(from: &str, into: &Path) -> Result<PathBuf, String> {
    let out = Command::new("git")
        .args(["clone", "--depth", "1", "--quiet", from])
        .arg(into)
        .output()
        .map_err(|error| format!("installing from a repository needs git: {error}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    let _ = fs::remove_dir_all(into.join(".git"));
    found(into)
}

inventory::submit! { Origin("folder", "Folder", folder, copy) }
inventory::submit! { Origin("archive", "Plugin archive", file, unpack) }
inventory::submit! { Origin("download", "Archive on the web", link, download) }
inventory::submit! { Origin("git", "Git repository", repository, clone) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_address_has_exactly_one_origin() {
        let dir = std::env::temp_dir().join(format!("sera-origin-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("tidy.seraplugin");
        fs::write(&archive, b"").unwrap();
        let cases = [
            (dir.to_string_lossy().into_owned(), "folder"),
            (archive.to_string_lossy().into_owned(), "archive"),
            ("https://example.com/tidy-1.0.seraplugin".into(), "download"),
            ("https://example.com/tidy.zip?raw=1".into(), "download"),
            ("https://github.com/ada/tidy".into(), "git"),
            ("git@github.com:ada/tidy.git".into(), "git"),
        ];
        cases.iter().for_each(|(from, expected)| {
            let matched: Vec<_> = all()
                .filter(|origin| origin.accepts(from))
                .map(Origin::id)
                .collect();
            assert_eq!(matched, [*expected], "{from}");
        });
        assert!(of(&dir.join("missing.seraplugin").to_string_lossy()).is_none());
    }

    #[test]
    fn a_folder_is_copied_without_its_hidden_files() {
        let dir = std::env::temp_dir().join(format!("sera-origin-copy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let source = dir.join("source");
        fs::create_dir_all(source.join(".git")).unwrap();
        fs::write(source.join("plugin.json"), "{}").unwrap();
        fs::write(source.join(".git").join("HEAD"), "ref").unwrap();
        let staged = dir.join("staged");
        let root = of(&source.to_string_lossy())
            .unwrap()
            .fetch(&source.to_string_lossy(), &staged)
            .unwrap();
        assert_eq!(root, staged);
        assert!(staged.join("plugin.json").is_file() && !staged.join(".git").exists());
    }
}
