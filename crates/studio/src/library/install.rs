use std::{
    cmp::Ordering,
    env, fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde::Serialize;

use sera_desktop_core::Fingerprint;

use crate::notebook::interpreters;

pub const PACKAGE: &str = "seraplot";
const NATIVE: [&str; 3] = ["pyd", "so", "dylib"];
const DIST: &str = ".dist-info";
const SCRIPTS: [&str; 2] = ["Scripts", "bin"];
const SITES: [(&str, &str); 2] = [("Lib", ""), ("lib", "python")];
const PACKAGES: &str = "site-packages";
const ENTRY: &str = "__init__.py";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Install {
    pub interpreter: PathBuf,
    pub package: PathBuf,
    pub version: String,
    pub native: Option<PathBuf>,
    pub label: String,
}

fn stamp(path: &Path) -> (u64, u128) {
    fs::metadata(path).map_or((0, 0), |meta| {
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_nanos());
        (meta.len(), modified)
    })
}

pub fn which(command: &str) -> Option<PathBuf> {
    let path = PathBuf::from(command);
    if path.components().count() > 1 {
        return path.is_file().then_some(path);
    }
    let file = match Path::new(command).extension() {
        Some(_) => command.to_owned(),
        None => format!("{command}{}", env::consts::EXE_SUFFIX),
    };
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .map(|folder| folder.join(&file))
        .find(|candidate| {
            candidate.is_file() && !candidate.to_string_lossy().contains("WindowsApps")
        })
}

pub fn prefix(interpreter: &Path) -> Option<PathBuf> {
    let parent = interpreter.parent()?;
    let named = parent
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SCRIPTS.contains(&name));
    match named {
        true => parent.parent().map(Path::to_owned),
        false => Some(parent.to_owned()),
    }
}

fn sites(prefix: &Path) -> Vec<PathBuf> {
    SITES
        .iter()
        .flat_map(|(folder, versioned)| match versioned.is_empty() {
            true => vec![prefix.join(folder).join(PACKAGES)],
            false => fs::read_dir(prefix.join(folder))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with(versioned))
                .map(|entry| entry.path().join(PACKAGES))
                .collect(),
        })
        .filter(|site| site.join(PACKAGE).join(ENTRY).is_file())
        .collect()
}

fn version(site: &Path) -> Option<String> {
    let start = format!("{PACKAGE}-");
    fs::read_dir(site)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .find_map(|name| {
            name.strip_prefix(&start)?
                .strip_suffix(DIST)
                .map(str::to_owned)
        })
}

fn native(package: &Path) -> Option<PathBuf> {
    fs::read_dir(package)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| NATIVE.contains(&e))
        })
        .max_by_key(|path| stamp(path).0)
}

pub fn label(interpreter: &Path) -> String {
    prefix(interpreter)
        .and_then(|folder| folder.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| interpreter.display().to_string())
}

pub fn order(a: &str, b: &str) -> Ordering {
    let parts = |v: &str| -> Vec<u64> {
        v.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse().ok())
            .collect()
    };
    parts(a).cmp(&parts(b))
}

impl Install {
    pub fn locate(interpreter: &Path) -> Option<Install> {
        let interpreter = which(&interpreter.to_string_lossy())?;
        let site = sites(&prefix(&interpreter)?).into_iter().next()?;
        let package = site.join(PACKAGE);
        Some(Install {
            label: label(&interpreter),
            version: version(&site).unwrap_or_default(),
            native: native(&package),
            interpreter,
            package,
        })
    }

    pub fn probed(interpreter: &Path, package: &Path, version: &str) -> Install {
        Install {
            interpreter: interpreter.to_owned(),
            label: label(interpreter),
            version: version.to_owned(),
            native: native(package),
            package: package.to_owned(),
        }
    }

    pub fn fingerprint(&self) -> Fingerprint {
        let files: Vec<(u64, u128)> = [
            Some(&self.interpreter),
            Some(&self.package.join(ENTRY)),
            self.native.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(|path| stamp(path))
        .collect();
        Fingerprint::of(&(
            self.interpreter.display().to_string(),
            self.package.display().to_string(),
            &self.version,
            files,
        ))
    }

    pub fn present(&self) -> bool {
        self.package.join(ENTRY).is_file()
    }

    pub fn all(chosen: &str, folder: &Path) -> Vec<Install> {
        let mut seen = Vec::new();
        std::iter::once(PathBuf::from(chosen))
            .chain(
                interpreters::candidates(folder)
                    .into_iter()
                    .map(|(path, _, _)| path),
            )
            .filter_map(|path| Install::locate(&path))
            .filter(|install| {
                let key =
                    fs::canonicalize(&install.package).unwrap_or_else(|_| install.package.clone());
                let fresh = !seen.contains(&key);
                seen.push(key);
                fresh
            })
            .collect()
    }

    pub fn pick(chosen: &str, installs: &[Install]) -> Option<Install> {
        let wanted = which(chosen);
        installs
            .iter()
            .find(|install| Some(&install.interpreter) == wanted.as_ref())
            .or_else(|| installs.iter().max_by(|a, b| order(&a.version, &b.version)))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn fake(root: &Path, version: &str) -> PathBuf {
        let (scripts, site) = match cfg!(windows) {
            true => (root.join("Scripts"), root.join("Lib").join(PACKAGES)),
            false => (
                root.join("bin"),
                root.join("lib").join("python3.12").join(PACKAGES),
            ),
        };
        let interpreter = scripts.join(format!("python{}", env::consts::EXE_SUFFIX));
        fs::create_dir_all(&scripts).unwrap();
        fs::create_dir_all(site.join(PACKAGE)).unwrap();
        fs::create_dir_all(site.join(format!("{PACKAGE}-{version}{DIST}"))).unwrap();
        fs::write(&interpreter, b"").unwrap();
        fs::write(site.join(PACKAGE).join(ENTRY), b"").unwrap();
        fs::write(site.join(PACKAGE).join("seraplot.pyd"), vec![0; 64]).unwrap();
        interpreter
    }

    #[test]
    fn finds_the_package_beside_an_interpreter_by_file_system_only() {
        let root = env::temp_dir().join(format!("sera-install-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let interpreter = fake(&root.join(".venv"), "2.8.9");
        let install = Install::locate(&interpreter).unwrap();
        assert_eq!(
            (install.version.as_str(), install.label.as_str()),
            ("2.8.9", ".venv")
        );
        assert!(install.native.is_some() && install.present());
        let before = install.fingerprint();
        fs::write(install.native.as_ref().unwrap(), vec![0; 128]).unwrap();
        assert_ne!(before, install.fingerprint());
        assert!(Install::locate(&root.join("nope").join("python")).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn prefers_the_chosen_interpreter_then_the_newest_version() {
        let root = env::temp_dir().join(format!("sera-pick-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let old = Install::locate(&fake(&root.join("old"), "2.7.5")).unwrap();
        let new = Install::locate(&fake(&root.join("new"), "2.10.0")).unwrap();
        let both = [old.clone(), new.clone()];
        assert_eq!(Install::pick("python-none", &both), Some(new));
        let chosen = old.interpreter.display().to_string();
        assert_eq!(Install::pick(&chosen, &both), Some(old));
        assert_eq!(order("2.8.9.post5", "2.8.10"), Ordering::Less);
        fs::remove_dir_all(root).unwrap();
    }
}
