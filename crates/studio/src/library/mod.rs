pub mod install;
mod probe;
pub mod release;
mod worker;

pub use install::Install;
pub use probe::Probed;
pub use worker::{Request, Worker};

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, OnceLock, RwLock,
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use sera_desktop_core::chart::{Beyond, Catalog, Dump};

pub const FOLDER: &str = "library";
pub const EVENT: &str = "catalog";
const STORED: &str = "catalog.json";
const STALE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Device,
    Release,
    Engine,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub origin: Origin,
    pub version: String,
    pub label: String,
    #[serde(default)]
    pub interpreter: String,
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub fingerprint: String,
}

impl Source {
    pub fn engine(version: &str) -> Self {
        Self {
            origin: Origin::Engine,
            version: version.to_owned(),
            label: "bundled engine".into(),
            interpreter: String::new(),
            package: String::new(),
            fingerprint: String::new(),
        }
    }

    pub fn device(install: &Install, version: &str) -> Self {
        Self {
            origin: Origin::Device,
            version: version.to_owned(),
            label: install.label.clone(),
            interpreter: install.interpreter.display().to_string(),
            package: install.package.display().to_string(),
            fingerprint: install.fingerprint().to_string(),
        }
    }

    pub fn release(interpreter: &Path, unpacked: &release::Unpacked) -> Self {
        Self {
            origin: Origin::Release,
            version: unpacked.version.clone(),
            label: "latest release".into(),
            interpreter: interpreter.display().to_string(),
            package: unpacked.site.join(install::PACKAGE).display().to_string(),
            fingerprint: unpacked.wheel.clone(),
        }
    }

    pub fn title(&self) -> String {
        format!("SeraPlot {} · {}", self.version, self.label)
    }
}

#[derive(Serialize, Deserialize)]
struct Stored {
    source: Source,
    dump: Dump,
}

pub struct Active {
    pub source: Source,
    pub catalog: Catalog,
    pub beyond: Beyond,
    pub wire: Value,
}

impl Active {
    pub fn new(source: Source, catalog: Catalog) -> Self {
        let beyond = match source.origin {
            Origin::Engine => Beyond::default(),
            _ => catalog.beyond(Catalog::engine()),
        };
        let mut wire = serde_json::to_value(&catalog).unwrap_or_default();
        if let Some(fields) = wire.as_object_mut() {
            fields.insert("title".into(), json!(source.title()));
            fields.insert("source".into(), json!(source));
            fields.insert("beyond".into(), json!(beyond));
        }
        Self {
            source,
            catalog,
            beyond,
            wire,
        }
    }

    pub fn engine() -> Arc<Active> {
        static ENGINE: OnceLock<Arc<Active>> = OnceLock::new();
        ENGINE
            .get_or_init(|| {
                let catalog = Catalog::engine().clone();
                Arc::new(Active::new(Source::engine(&catalog.version), catalog))
            })
            .clone()
    }
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Status {
    pub busy: bool,
    pub checked: Option<String>,
    pub missing: Option<String>,
    pub error: Option<String>,
    pub installs: Vec<Install>,
}

type Listener = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Inner {
    active: RwLock<Option<Arc<Active>>>,
    folder: Mutex<Option<PathBuf>>,
    busy: AtomicBool,
    checked: Mutex<Option<Instant>>,
    status: Mutex<Status>,
    listeners: Mutex<Vec<Listener>>,
    releases: Mutex<Option<String>>,
    worker: Worker,
}

#[derive(Clone, Default)]
pub struct Library(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn store(folder: &Path, stored: &Stored) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let file = folder.join(STORED);
    let staging = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&staging, serde_json::to_vec(stored)?)?;
    fs::rename(staging, file)
}

fn load(folder: &Path) -> Option<Stored> {
    serde_json::from_slice(&fs::read(folder.join(STORED)).ok()?).ok()
}

impl Library {
    pub fn attach(&self, folder: &Path) {
        *lock(&self.0.folder) = Some(folder.to_owned());
        let restored = load(folder)
            .filter(|stored| !stored.dump.families.is_empty())
            .map(|stored| Arc::new(Active::new(stored.source, Catalog::derive(&stored.dump))));
        *self.0.active.write().unwrap_or_else(|p| p.into_inner()) = restored;
        self.prepare();
    }

    pub fn releases(&self, location: &str) {
        *lock(&self.0.releases) = Some(location.to_owned());
    }

    pub fn listen(&self, listener: impl Fn() + Send + Sync + 'static) {
        lock(&self.0.listeners).push(Box::new(listener));
    }

    pub fn folder(&self) -> PathBuf {
        lock(&self.0.folder)
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("sera-desktop").join(FOLDER))
    }

    pub fn current(&self) -> Arc<Active> {
        self.0
            .active
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
            .unwrap_or_else(Active::engine)
    }

    pub fn status(&self) -> Status {
        Status {
            busy: self.0.busy.load(Ordering::SeqCst),
            ..lock(&self.0.status).clone()
        }
    }

    pub fn draw(&self, request: &Request) -> io::Result<String> {
        self.0
            .worker
            .draw(&self.current().source, &self.folder(), request)
    }

    fn prepare(&self) {
        let active = self.current();
        match active.beyond.is_empty() {
            true => self.0.worker.stop(),
            false => {
                let library = self.clone();
                thread::spawn(move || {
                    let _ = library.0.worker.warm(&active.source, &library.folder());
                });
            }
        }
    }

    fn swap(&self, next: Option<Arc<Active>>) {
        let changed = {
            let mut active = self.0.active.write().unwrap_or_else(|p| p.into_inner());
            let before = active.as_ref().map(|a| a.source.clone());
            let after = next.as_ref().map(|a| a.source.clone());
            *active = next;
            before != after
        };
        if changed {
            self.prepare();
            lock(&self.0.listeners)
                .iter()
                .for_each(|listener| listener());
        }
    }

    pub fn check(&self, chosen: &str, scan: &Path) {
        let moved = lock(&self.0.status).checked.as_deref() != Some(chosen);
        let stale = lock(&self.0.checked).map_or(true, |at| at.elapsed() >= STALE);
        if !(moved || stale) || self.0.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let (library, chosen, scan) = (self.clone(), chosen.to_owned(), scan.to_owned());
        thread::spawn(move || {
            library.revalidate(&chosen, &scan);
            library.0.busy.store(false, Ordering::SeqCst);
        });
    }

    pub fn refresh(&self, chosen: &str, scan: &Path) -> Arc<Active> {
        while self.0.busy.swap(true, Ordering::SeqCst) {
            thread::sleep(std::time::Duration::from_millis(20));
        }
        self.revalidate(chosen, scan);
        self.0.busy.store(false, Ordering::SeqCst);
        self.current()
    }

    fn revalidate(&self, chosen: &str, scan: &Path) {
        let installs = Install::all(chosen, scan);
        let picked = Install::pick(chosen, &installs);
        let outcome = self.resolve(chosen, picked.as_ref());
        *lock(&self.0.checked) = Some(Instant::now());
        let mut installs = installs;
        let current = self.current();
        let listed = installs
            .iter()
            .any(|install| install.package.display().to_string() == current.source.package);
        if current.source.origin == Origin::Device && !listed {
            installs.insert(
                0,
                Install::probed(
                    Path::new(&current.source.interpreter),
                    Path::new(&current.source.package),
                    &current.source.version,
                ),
            );
        }
        let mut status = lock(&self.0.status);
        status.checked = Some(chosen.to_owned());
        status.installs = installs;
        match outcome {
            Ok(missing) => {
                status.missing = missing;
                status.error = None;
            }
            Err(error) => status.error = Some(error.to_string()),
        }
    }

    fn resolve(&self, chosen: &str, picked: Option<&Install>) -> io::Result<Option<String>> {
        let current = self.current();
        let interpreter = picked.map_or_else(|| PathBuf::from(chosen), |i| i.interpreter.clone());
        let same = || {
            let canonical =
                |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
            install::which(chosen).is_some_and(|found| {
                canonical(&found) == canonical(Path::new(&current.source.interpreter))
            })
        };
        let unchanged = match (picked, current.source.origin) {
            (Some(install), Origin::Device) => {
                current.source.fingerprint == install.fingerprint().to_string()
            }
            (None, Origin::Device) => {
                same()
                    && Install::probed(
                        Path::new(&current.source.interpreter),
                        Path::new(&current.source.package),
                        &current.source.version,
                    )
                    .fingerprint()
                    .to_string()
                        == current.source.fingerprint
            }
            (None, Origin::Release) => same(),
            _ => false,
        };
        if unchanged {
            return Ok((current.source.origin == Origin::Release).then(|| {
                format!(
                    "SeraPlot is not installed in this Python, so the charts come from release {}",
                    current.source.version
                )
            }));
        }
        let folder = self.folder();
        let probed = probe::run(&interpreter, &folder, None).inspect_err(|_| self.forget())?;
        match probed {
            Probed::Found {
                dump,
                package,
                host,
            } if !dump.families.is_empty() => {
                let install = picked
                    .cloned()
                    .or_else(|| Install::locate(&interpreter))
                    .unwrap_or_else(|| {
                        let executable = match host.executable.is_empty() {
                            true => interpreter.clone(),
                            false => PathBuf::from(&host.executable),
                        };
                        Install::probed(&executable, &package, &dump.version)
                    });
                self.adopt(&folder, Source::device(&install, &dump.version), *dump)?;
                Ok(None)
            }
            Probed::Found { dump, .. } => {
                self.forget();
                Ok(Some(format!(
                    "SeraPlot {} does not expose its chart registry",
                    dump.version
                )))
            }
            Probed::Missing { reason, host } => {
                let missing = format!("{reason} in Python {}", host.python);
                let executable = match host.executable.is_empty() {
                    true => interpreter.clone(),
                    false => PathBuf::from(&host.executable),
                };
                match self.borrow(&executable, &folder, &host) {
                    Ok(()) => Ok(Some(missing)),
                    Err(error) => {
                        self.forget();
                        Ok(Some(format!("{missing}; {error}")))
                    }
                }
            }
        }
    }

    fn borrow(&self, interpreter: &Path, folder: &Path, host: &probe::Host) -> io::Result<()> {
        let location = lock(&self.0.releases).clone().or_else(release::location);
        let unpacked = release::fetch(folder, host, location.as_deref())
            .map_err(|fault| io::Error::other(fault.to_string()))?;
        match probe::run(interpreter, folder, Some(&unpacked.site))? {
            Probed::Found { dump, .. } if !dump.families.is_empty() => {
                self.adopt(folder, Source::release(interpreter, &unpacked), *dump)
            }
            _ => Err(io::Error::other(format!(
                "SeraPlot {} from the latest release does not load",
                unpacked.version
            ))),
        }
    }

    fn adopt(&self, folder: &Path, source: Source, dump: Dump) -> io::Result<()> {
        let stored = Stored { source, dump };
        let active = Active::new(stored.source.clone(), Catalog::derive(&stored.dump));
        store(folder, &stored)?;
        self.swap(Some(Arc::new(active)));
        Ok(())
    }

    fn forget(&self) {
        let device = self.current().source.origin != Origin::Engine;
        if device {
            let _ = fs::remove_file(self.folder().join(STORED));
            self.swap(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_bundled_engine_until_a_library_is_found() {
        let library = Library::default();
        let active = library.current();
        assert_eq!(active.source.origin, Origin::Engine);
        assert_eq!(
            active.wire["families"].as_array().map(Vec::len),
            Some(active.catalog.families.len())
        );
        assert!(active.wire["title"]
            .as_str()
            .unwrap()
            .starts_with("SeraPlot "));
    }

    #[test]
    fn restores_the_stored_catalog_at_startup() {
        let folder = std::env::temp_dir().join(format!("sera-library-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let dump = Catalog::engine_dump();
        let source = Source {
            origin: Origin::Device,
            label: ".venv".into(),
            ..Source::engine(&dump.version)
        };
        store(&folder, &Stored { source, dump }).unwrap();
        let library = Library::default();
        library.attach(&folder);
        let active = library.current();
        assert_eq!(active.source.origin, Origin::Device);
        assert!(active.source.title().ends_with("· .venv"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn falls_back_to_the_bundled_engine_when_seraplot_is_gone() {
        let folder = std::env::temp_dir().join(format!("sera-library-gone-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let dump = Catalog::engine_dump();
        let source = Source {
            origin: Origin::Device,
            label: ".venv".into(),
            ..Source::engine(&dump.version)
        };
        store(&folder, &Stored { source, dump }).unwrap();
        let library = Library::default();
        library.attach(&folder);
        assert_eq!(library.current().source.origin, Origin::Device);
        assert!(library.resolve("sera-no-such-python", None).is_err());
        let active = library.current();
        assert_eq!(active.source.origin, Origin::Engine);
        assert_eq!(
            active.wire["families"].as_array().map(Vec::len),
            Some(Catalog::engine().families.len())
        );
        assert!(!folder.join(STORED).exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn borrows_the_latest_release_when_python_lacks_seraplot() {
        let Some(python) = probe::tests::python() else {
            return;
        };
        let root =
            std::env::temp_dir().join(format!("sera-library-release-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let broken = root.join("broken").join(install::PACKAGE);
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join("__init__.py"), "raise ImportError('gone')\n").unwrap();
        let Probed::Missing { host, .. } =
            probe::run(&python, &root.join("work"), Some(&root.join("broken"))).unwrap()
        else {
            panic!("the broken library imported")
        };
        let file = release::tests::name(&host, "9.9.9");
        let archive = root.join(&file);
        release::tests::build(&archive, probe::tests::FAKE);
        let releases = root.join("release.json");
        fs::write(
            &releases,
            json!({ "assets": [{ "name": file, "browser_download_url": archive.display().to_string() }] })
                .to_string(),
        )
        .unwrap();
        let library = Library::default();
        library.attach(&root.join("library"));
        library.releases(&releases.display().to_string());
        library.borrow(&python, &library.folder(), &host).unwrap();
        let active = library.current();
        assert_eq!(active.source.origin, Origin::Release);
        assert_eq!(active.source.version, "9.9.9");
        assert_eq!(active.catalog.families.len(), 2);
        assert!(active.source.title().ends_with("· latest release"));
        let _ = library.0.worker.warm(&active.source, &library.folder());
        library.0.worker.stop();
        let _ = fs::remove_dir_all(root);
    }
}
