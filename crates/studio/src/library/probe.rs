use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use sera_desktop_core::chart::Dump;

pub const SCRIPT: &str = include_str!("probe.py");
const FILE: &str = "probe.py";
const OUTPUT: &str = "probe.json";
const ERRORS: &str = "probe.txt";
const LIMIT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(15);
const PATH: &str = "PYTHONPATH";

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Host {
    #[serde(default)]
    pub python: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub executable: String,
}

#[derive(Debug, Default, Deserialize)]
struct Head {
    #[serde(default)]
    missing: Option<String>,
    #[serde(default)]
    host: Host,
    #[serde(default)]
    package: Option<String>,
}

#[derive(Debug)]
pub enum Probed {
    Found {
        dump: Box<Dump>,
        package: PathBuf,
        host: Host,
    },
    Missing {
        host: Host,
        reason: String,
    },
}

pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

pub fn written(folder: &Path, file: &str, source: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let script = folder.join(file);
    let current = fs::read_to_string(&script).unwrap_or_default();
    (current != source)
        .then(|| fs::write(&script, source))
        .transpose()?;
    Ok(script)
}

pub fn run(interpreter: &Path, folder: &Path, extra: Option<&Path>) -> io::Result<Probed> {
    let script = written(folder, FILE, SCRIPT)?;
    let (output, errors) = (folder.join(OUTPUT), folder.join(ERRORS));
    let mut command = Command::new(interpreter);
    command
        .arg(&script)
        .current_dir(folder)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(fs::File::create(&output)?)
        .stderr(fs::File::create(&errors)?);
    if let Some(extra) = extra {
        let joined = std::env::join_paths(
            std::iter::once(extra.to_owned()).chain(std::env::var_os(PATH).map(PathBuf::from)),
        )
        .map_err(io::Error::other)?;
        command.env(PATH, joined);
    }
    let mut child = quiet(&mut command).spawn()?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the SeraPlot probe took too long",
            ));
        }
        thread::sleep(POLL);
    };
    let text = fs::read_to_string(&output)?;
    let _ = fs::remove_file(&output);
    let complaint = fs::read_to_string(&errors).unwrap_or_default();
    let _ = fs::remove_file(&errors);
    if !status.success() || text.trim().is_empty() {
        return Err(io::Error::other(format!(
            "the SeraPlot probe failed: {}",
            complaint.lines().last().unwrap_or("no output")
        )));
    }
    let head: Head = serde_json::from_str(&text).map_err(io::Error::other)?;
    match head.missing {
        Some(reason) => Ok(Probed::Missing {
            host: head.host,
            reason,
        }),
        None => Ok(Probed::Found {
            dump: Box::new(Dump::parse(&text).map_err(io::Error::other)?),
            package: head.package.map(PathBuf::from).unwrap_or_default(),
            host: head.host,
        }),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const FAKE: &str = include_str!("fixture.py");

    pub fn python() -> Option<PathBuf> {
        let name = crate::python::interpreter();
        Command::new(name)
            .arg("--version")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|_| PathBuf::from(name))
    }

    pub fn library(root: &Path) -> PathBuf {
        let package = root.join("site").join("seraplot");
        fs::create_dir_all(&package).unwrap();
        fs::write(package.join("__init__.py"), FAKE).unwrap();
        root.join("site")
    }

    #[test]
    fn reads_the_registries_of_the_library_it_finds() {
        let Some(python) = python() else { return };
        let root = std::env::temp_dir().join(format!("sera-probe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let site = library(&root);
        let probed = run(&python, &root.join("work"), Some(&site)).unwrap();
        let Probed::Found { dump, package, .. } = probed else {
            panic!("the fake library was not found")
        };
        assert_eq!(dump.version, "9.9.9");
        assert_eq!(dump.families.len(), 2);
        assert!(dump
            .demo("bar", "horizontal")
            .unwrap()
            .contains("variant=\"horizontal\""));
        assert_eq!(dump.required("bar", "basic"), ["labels", "values"]);
        assert_eq!(
            dump.signatures["highlight"],
            "($self, /, index, color=None)"
        );
        assert!(package.ends_with("seraplot"));
        let broken = root.join("broken").join("seraplot");
        fs::create_dir_all(&broken).unwrap();
        fs::write(
            broken.join("__init__.py"),
            "raise ImportError('no seraplot here')\n",
        )
        .unwrap();
        let missing = run(&python, &root.join("work"), Some(&root.join("broken"))).unwrap();
        assert!(matches!(missing, Probed::Missing { .. }));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_catalog_lists_everything_the_installed_seraplot_registers() {
        let Some(python) = python() else { return };
        let work = std::env::temp_dir().join(format!("sera-parity-{}", std::process::id()));
        let Ok(Probed::Found { dump, .. }) = run(&python, &work, None) else {
            return;
        };
        let _ = fs::remove_dir_all(&work);
        let catalog = sera_desktop_core::chart::Catalog::derive(&dump);
        assert_eq!(catalog.families.len(), dump.families.len());
        assert_eq!(catalog.variants, dump.variants());
        let heads = dump
            .docs
            .iter()
            .filter(|doc| doc.category == "chart_method")
            .filter(|doc| {
                std::iter::once(&doc.name)
                    .chain(&doc.aliases)
                    .any(|name| dump.methods.contains(name))
            })
            .count();
        assert_eq!(catalog.methods.len(), heads);
        let named: usize = catalog.methods.iter().map(|m| 1 + m.aliases.len()).sum();
        assert!(named >= dump.methods.len());
        assert_eq!(
            catalog.choices.get("map").map_or(0, Vec::len),
            dump.regions.regions.len()
        );
    }
}
