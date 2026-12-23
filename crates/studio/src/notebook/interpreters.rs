use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::{python, Settings};

pub const SETTING: &str = "notebookInterpreters";

const NAMES: [&str; 2] = ["python3", "python"];
const ENVIRONMENTS: [&str; 4] = [".venv", "venv", "env", ".env"];
const DISTRIBUTIONS: [&str; 4] = ["anaconda3", "miniconda3", "miniforge3", "mambaforge"];
const ACTIVE: [(&str, &str); 2] = [("VIRTUAL_ENV", "venv"), ("CONDA_PREFIX", "conda")];
const ANCESTORS: usize = 3;
const PROBE: Duration = Duration::from_secs(5);
const INSTALL: Duration = Duration::from_secs(600);
const POLL: Duration = Duration::from_millis(20);
const PIP: [&str; 4] = ["-m", "pip", "install", "--disable-pip-version-check"];
const SPECIFIERS: &str = "._-[],<>=!~";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Interpreter {
    pub path: String,
    pub kind: &'static str,
    pub label: String,
    pub version: String,
}

fn binary(prefix: &Path) -> PathBuf {
    match cfg!(windows) {
        true => prefix.join("python.exe"),
        false => prefix.join("bin").join("python"),
    }
}

fn scripts(prefix: &Path) -> PathBuf {
    match cfg!(windows) {
        true => prefix.join("Scripts").join("python.exe"),
        false => prefix.join("bin").join("python"),
    }
}

fn named(
    path: PathBuf,
    kind: &'static str,
    label: impl Into<String>,
) -> (PathBuf, &'static str, String) {
    (path, kind, label.into())
}

fn home() -> Option<PathBuf> {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

fn system(_: &Path) -> Vec<(PathBuf, &'static str, String)> {
    let folders: Vec<PathBuf> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();
    NAMES
        .iter()
        .flat_map(|name| {
            let file = format!("{name}{}", env::consts::EXE_SUFFIX);
            folders.iter().map(move |folder| folder.join(&file))
        })
        .filter(|path| path.is_file() && !path.to_string_lossy().contains("WindowsApps"))
        .map(|path| named(path, "system", "System Python"))
        .collect()
}

fn environments(folder: &Path) -> Vec<(PathBuf, &'static str, String)> {
    let local = folder.ancestors().take(ANCESTORS).flat_map(|base| {
        ENVIRONMENTS.iter().map(move |name| {
            let label = base.join(name).display().to_string();
            named(scripts(&base.join(name)), "venv", label)
        })
    });
    let active = ACTIVE.iter().filter_map(|(variable, kind)| {
        let prefix = PathBuf::from(env::var_os(variable)?);
        let path = if *kind == "venv" {
            scripts(&prefix)
        } else {
            binary(&prefix)
        };
        Some(named(
            path,
            kind,
            format!("Active {kind} {}", prefix.display()),
        ))
    });
    local.chain(active).collect()
}

fn conda(_: &Path) -> Vec<(PathBuf, &'static str, String)> {
    let Some(home) = home() else {
        return Vec::new();
    };
    DISTRIBUTIONS
        .iter()
        .map(|name| home.join(name))
        .filter(|base| base.is_dir())
        .flat_map(|base| {
            let envs = fs::read_dir(base.join("envs"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path());
            std::iter::once(base.clone())
                .chain(envs)
                .map(|prefix| {
                    let label = format!(
                        "Conda {}",
                        prefix.file_name().unwrap_or_default().to_string_lossy()
                    );
                    named(binary(&prefix), "conda", label)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn kernel_folders() -> Vec<PathBuf> {
    let home = home().unwrap_or_default();
    let roaming = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let shared = env::var_os("PROGRAMDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    [
        roaming.join("jupyter"),
        shared.join("jupyter"),
        home.join(".local").join("share").join("jupyter"),
        home.join("Library").join("Jupyter"),
        PathBuf::from("/usr/local/share/jupyter"),
        PathBuf::from("/usr/share/jupyter"),
    ]
    .into_iter()
    .map(|base| base.join("kernels"))
    .collect()
}

fn specs(folder: &Path) -> Vec<(PathBuf, &'static str, String)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let spec: Value =
                serde_json::from_str(&fs::read_to_string(entry.path().join("kernel.json")).ok()?)
                    .ok()?;
            let python = spec["language"]
                .as_str()
                .is_some_and(|l| l.eq_ignore_ascii_case("python"));
            let program = spec["argv"][0].as_str().filter(|_| python)?;
            Some(named(
                PathBuf::from(program),
                "kernel",
                spec["display_name"].as_str().unwrap_or("Jupyter kernel"),
            ))
        })
        .collect()
}

fn kernels(_: &Path) -> Vec<(PathBuf, &'static str, String)> {
    kernel_folders()
        .iter()
        .flat_map(|folder| specs(folder))
        .collect()
}

type Source = fn(&Path) -> Vec<(PathBuf, &'static str, String)>;

const SOURCES: [Source; 4] = [environments, kernels, conda, system];

fn launch<I: AsRef<std::ffi::OsStr>>(
    program: &Path,
    args: impl IntoIterator<Item = I>,
) -> std::io::Result<Child> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

fn wait(mut child: Child, limit: Duration) -> Option<Output> {
    let started = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if started.elapsed() > limit {
            let _ = child.kill();
            return None;
        }
        thread::sleep(POLL);
    }
    child.wait_with_output().ok()
}

fn version(path: &Path) -> Option<String> {
    let out = wait(launch(path, ["--version"]).ok()?, PROBE)?;
    let text = [out.stdout, out.stderr].concat();
    let text = String::from_utf8_lossy(&text).trim().to_owned();
    (out.status.success() && text.starts_with("Python")).then_some(text)
}

pub fn candidates(folder: &Path) -> Vec<(PathBuf, &'static str, String)> {
    let mut seen = HashSet::new();
    SOURCES
        .iter()
        .flat_map(|source| source(folder))
        .filter(|(path, _, _)| path.is_file() || path.components().count() == 1)
        .filter(|(path, _, _)| seen.insert(fs::canonicalize(path).unwrap_or_else(|_| path.clone())))
        .collect()
}

pub fn discover(folder: &Path) -> Vec<Interpreter> {
    let unique = candidates(folder);
    thread::scope(|scope| {
        let probes: Vec<_> = unique
            .iter()
            .map(|(path, kind, label)| {
                scope.spawn(move || version(path).map(|version| (path, *kind, label, version)))
            })
            .collect();
        probes
            .into_iter()
            .filter_map(|probe| probe.join().ok().flatten())
            .map(|(path, kind, label, version)| Interpreter {
                path: path.display().to_string(),
                kind,
                label: label.clone(),
                version,
            })
            .collect()
    })
}

#[derive(Debug, Serialize)]
pub struct Installed {
    pub ok: bool,
    pub output: String,
}

pub fn requirement(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || SPECIFIERS.contains(c))
}

pub fn install(interpreter: &str, packages: &[String]) -> Result<Installed, String> {
    match packages.iter().find(|name| !requirement(name)) {
        Some(name) => return Err(format!("{name} is not a package name")),
        None if packages.is_empty() => return Err("name at least one package to install".into()),
        None => {}
    }
    let child = launch(
        Path::new(interpreter),
        PIP.iter()
            .copied()
            .chain(packages.iter().map(String::as_str)),
    )
    .map_err(|error| format!("could not start {interpreter}: {error}"))?;
    let out =
        wait(child, INSTALL).ok_or("the install took more than ten minutes and was stopped")?;
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    Ok(Installed {
        ok: out.status.success(),
        output: python::clip(text),
    })
}

fn saved(settings: &Settings) -> Map<String, Value> {
    settings
        .get(SETTING)
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

pub fn chosen(settings: &Settings, notebook: &Path, asked: Option<&str>) -> String {
    let key = notebook.display().to_string();
    let remembered = saved(settings)
        .get(&key)
        .and_then(Value::as_str)
        .map(str::to_owned);
    python::chosen(settings, asked.or(remembered.as_deref()))
}

pub fn choose(settings: &Settings, notebook: &Path, interpreter: &str) -> std::io::Result<()> {
    let mut all = saved(settings);
    let key = notebook.display().to_string();
    match interpreter.trim() {
        "" => all.remove(&key),
        picked => all.insert(key, json!(picked)),
    };
    settings.set(SETTING, Value::Object(all))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_virtual_environment_beside_the_notebook() {
        let folder = env::temp_dir().join(format!("sera-venv-{}", std::process::id()));
        let found = environments(&folder.join("notebooks"));
        assert!(found
            .iter()
            .any(|(path, kind, _)| *kind == "venv" && path.starts_with(folder.join(".venv"))));
    }

    #[test]
    fn accepts_package_names_and_refuses_options() {
        assert!([
            "pandas",
            "scikit-learn==1.5",
            "requests[socks]>=2",
            "numpy~=2.0"
        ]
        .iter()
        .all(|name| requirement(name)));
        assert!(["--index-url=http://x", "-e", "a b", "", "x;rm"]
            .iter()
            .all(|name| !requirement(name)));
        assert!(install("python", &[]).is_err());
    }

    #[test]
    fn reads_python_kernelspecs_only() {
        let folder = env::temp_dir().join(format!("sera-kernels-{}", std::process::id()));
        let spec = |name: &str, language: &str| {
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::write(
                folder.join(name).join("kernel.json"),
                json!({ "argv": [format!("/opt/{name}/python"), "-m", "ipykernel"], "display_name": name, "language": language })
                    .to_string(),
            )
            .unwrap();
        };
        spec("science", "python");
        spec("ir", "R");
        let found = specs(&folder);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].1, found[0].2.as_str()), ("kernel", "science"));
        assert!(found[0].0.ends_with("python"));
        fs::remove_dir_all(folder).unwrap();
    }
}
