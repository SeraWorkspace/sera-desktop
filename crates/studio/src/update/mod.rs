pub mod package;
pub mod version;

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, OnceLock,
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    download::{self, Transfer},
    settings::Settings,
    Fault,
};

pub use package::Package;
pub use version::Version;

pub const RELEASES: &str =
    "https://api.github.com/repos/SeraWorkspace/sera-desktop/releases?per_page=20";
pub const SOURCE: &str = "SERA_DESKTOP_RELEASES";
pub const FOLDER: &str = "updates";
pub const PRERELEASES: &str = "updates.prerelease";
pub const AUTOMATIC: &str = "updates.automatic";
pub const CHECKED: &str = "updates.checked";
const SCHEMES: [&str; 2] = ["https://", "http://"];

#[derive(Clone, Debug, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Release {
    pub version: String,
    pub name: String,
    pub notes: String,
    pub page: String,
    pub published: String,
    pub prerelease: bool,
    pub asset: Option<Asset>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(tag = "stage", rename_all = "lowercase")]
pub enum Stage {
    #[default]
    Unknown,
    Latest,
    Available {
        release: Release,
    },
    Downloading {
        release: Release,
    },
    Ready {
        release: Release,
        path: PathBuf,
    },
    Failed {
        message: String,
        release: Option<Release>,
    },
}

type Quit = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct Updates {
    stage: Mutex<Stage>,
    transfer: Mutex<Option<Arc<Transfer>>>,
    quit: OnceLock<Quit>,
    relaunch: AtomicBool,
}

fn fault(error: impl ToString) -> Fault {
    Fault::new(error.to_string())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn remote(location: &str) -> bool {
    SCHEMES.iter().any(|scheme| location.starts_with(scheme))
}

pub fn source() -> String {
    std::env::var(SOURCE).unwrap_or_else(|_| RELEASES.to_owned())
}

pub fn releases(location: &str) -> Result<Value, Fault> {
    let body = match remote(location) {
        true => {
            let mut response = download::request(location)?;
            let mut body = String::new();
            response
                .body_mut()
                .as_reader()
                .read_to_string(&mut body)
                .map_err(fault)?;
            body
        }
        false => fs::read_to_string(location).map_err(fault)?,
    };
    serde_json::from_str(&body).map_err(|error| Fault::new(format!("unreadable releases: {error}")))
}

fn asset(release: &Value, package: Option<&Package>) -> Option<Asset> {
    let package = package?;
    release["assets"]
        .as_array()?
        .iter()
        .find(|asset| package.matches(asset["name"].as_str().unwrap_or_default()))
        .map(|asset| Asset {
            name: text(&asset["name"]),
            url: text(&asset["browser_download_url"]),
            size: asset["size"].as_u64().unwrap_or_default(),
            digest: asset["digest"].as_str().map(str::to_owned),
        })
}

pub fn pick(
    releases: &Value,
    current: &Version,
    prerelease: bool,
    package: Option<&Package>,
) -> Option<Release> {
    releases
        .as_array()?
        .iter()
        .filter(|release| release["draft"] != true)
        .filter(|release| prerelease || release["prerelease"] != true)
        .filter_map(|release| {
            Version::parse(release["tag_name"].as_str()?).map(|version| (version, release))
        })
        .filter(|(version, _)| version > current)
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(version, release)| Release {
            version: version.to_string(),
            name: text(&release["name"]),
            notes: text(&release["body"]),
            page: text(&release["html_url"]),
            published: text(&release["published_at"]),
            prerelease: release["prerelease"] == true,
            asset: asset(release, package),
        })
}

fn sha256(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            read => hasher.update(&buffer[..read]),
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn verify(path: &Path, asset: &Asset) -> Result<(), Fault> {
    let size = fs::metadata(path).map_err(fault)?.len();
    if asset.size > 0 && size != asset.size {
        return Err(Fault::new(format!(
            "the download has {size} bytes instead of {}",
            asset.size
        )));
    }
    match asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
    {
        Some(expected) if sha256(path).map_err(fault)? != expected.to_ascii_lowercase() => Err(
            Fault::new("the download does not match the checksum published with the release"),
        ),
        _ => Ok(()),
    }
}

fn prune(folder: &Path, current: &Version) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    entries
        .flatten()
        .filter(|entry| {
            Version::parse(&entry.file_name().to_string_lossy())
                .is_some_and(|version| &version <= current)
        })
        .for_each(|entry| drop(fs::remove_dir_all(entry.path())));
}

pub fn prerelease(settings: &Settings) -> bool {
    settings
        .get(PRERELEASES)
        .and_then(|value| value.as_bool())
        .unwrap_or_else(|| Version::current().prerelease())
}

pub fn automatic(settings: &Settings) -> bool {
    settings
        .get(AUTOMATIC)
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

impl Updates {
    fn stage(&self) -> MutexGuard<'_, Stage> {
        self.stage
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn transfer(&self) -> MutexGuard<'_, Option<Arc<Transfer>>> {
        self.transfer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn bind(&self, quit: Quit) {
        let _ = self.quit.set(quit);
    }

    pub fn status(&self, settings: &Settings) -> Value {
        let mut status = json!(*self.stage());
        let progress = self.transfer().as_ref().map(|transfer| transfer.progress());
        if let Some((received, total)) = progress {
            status["received"] = json!(received);
            status["total"] = json!(total);
        }
        let native = package::native();
        status["current"] = json!(Version::current().to_string());
        status["supported"] = json!(native.is_some_and(Package::usable));
        status["how"] = json!(native.map(Package::how));
        status["automatic"] = json!(automatic(settings));
        status["prerelease"] = json!(prerelease(settings));
        status["checked"] = settings.get(CHECKED).unwrap_or(Value::Null);
        status
    }

    pub fn check(&self, settings: &Settings) -> Result<Value, Fault> {
        let current = Version::current();
        prune(&settings.directory().join(FOLDER), &current);
        let found = releases(&source())
            .map(|all| pick(&all, &current, prerelease(settings), package::native()));
        settings.set(CHECKED, json!(now()))?;
        let mut stage = self.stage();
        let busy = match &*stage {
            Stage::Downloading { release } | Stage::Ready { release, .. } => {
                Some(release.version.clone())
            }
            _ => None,
        };
        match found {
            Ok(Some(release)) if busy.as_deref() == Some(release.version.as_str()) => {}
            Ok(Some(release)) => *stage = Stage::Available { release },
            Ok(None) => *stage = Stage::Latest,
            Err(error) => {
                *stage = Stage::Failed {
                    message: error.to_string(),
                    release: None,
                }
            }
        }
        drop(stage);
        Ok(self.status(settings))
    }

    pub fn download(self: &Arc<Self>, settings: &Settings) -> Result<Value, Fault> {
        let release = match &*self.stage() {
            Stage::Available { release }
            | Stage::Failed {
                release: Some(release),
                ..
            } => release.clone(),
            Stage::Downloading { .. } | Stage::Ready { .. } => return Ok(self.status(settings)),
            _ => return Err(Fault::new("check for updates first")),
        };
        if !package::native().is_some_and(Package::usable) {
            return Err(Fault::new(
                "this copy updates through its package manager, see the release page",
            ));
        }
        let asset = release.asset.clone().ok_or_else(|| {
            Fault::new(
                "this release has no installer for this computer, get it from the release page",
            )
        })?;
        let folder = settings.directory().join(FOLDER).join(&release.version);
        fs::create_dir_all(&folder).map_err(fault)?;
        let path = folder.join(&asset.name);
        let transfer = Arc::new(Transfer::default());
        *self.transfer() = Some(transfer.clone());
        *self.stage() = Stage::Downloading {
            release: release.clone(),
        };
        let updates = self.clone();
        thread::spawn(move || {
            let outcome = fetch(&transfer, &asset, &path).and_then(|_| verify(&path, &asset));
            *updates.stage() = match outcome {
                Ok(()) => Stage::Ready { release, path },
                Err(error) => {
                    let _ = fs::remove_file(&path);
                    Stage::Failed {
                        message: error.to_string(),
                        release: Some(release),
                    }
                }
            };
            *updates.transfer() = None;
        });
        Ok(self.status(settings))
    }

    pub fn page(&self) -> Result<(), Fault> {
        let page = match &*self.stage() {
            Stage::Available { release }
            | Stage::Downloading { release }
            | Stage::Ready { release, .. }
            | Stage::Failed {
                release: Some(release),
                ..
            } => release.page.clone(),
            _ => return Err(Fault::new("no release to show")),
        };
        if !remote(&page) {
            return Err(Fault::new("the release has no web page"));
        }
        package::browse(&page).map_err(fault)
    }

    pub fn cancel(&self) -> bool {
        self.transfer()
            .as_ref()
            .map(|transfer| transfer.cancel())
            .is_some()
    }

    pub fn install(&self) -> Result<(), Fault> {
        if !matches!(*self.stage(), Stage::Ready { .. }) {
            return Err(Fault::new("the update is not downloaded yet"));
        }
        let quit = self
            .quit
            .get()
            .ok_or_else(|| Fault::new("the app cannot restart itself here"))?;
        self.relaunch.store(true, Ordering::SeqCst);
        quit();
        Ok(())
    }

    pub fn apply(&self) -> Option<std::io::Result<()>> {
        let Stage::Ready { path, .. } = &*self.stage() else {
            return None;
        };
        let relaunch = self.relaunch.load(Ordering::SeqCst);
        package::native().map(|package| package.apply(path, relaunch))
    }
}

fn fetch(transfer: &Transfer, asset: &Asset, path: &Path) -> Result<(), Fault> {
    match remote(&asset.url) {
        true => {
            let mut response = download::request(&asset.url)?;
            download::save(transfer, response.body_mut(), path)
        }
        false => fs::copy(&asset.url, path).map(drop).map_err(fault),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(assets: Value) -> Value {
        json!([
            { "tag_name": "v9.0.0", "draft": true, "prerelease": false, "assets": [] },
            { "tag_name": "v0.3.0-beta.1", "draft": false, "prerelease": true, "name": "Beta", "assets": assets },
            { "tag_name": "v0.2.0", "draft": false, "prerelease": false, "name": "Sera Desktop v0.2.0", "body": "## Changes", "html_url": "https://example.org/v0.2.0", "assets": assets },
            { "tag_name": "v0.1.0", "draft": false, "prerelease": false, "assets": [] },
            { "tag_name": "nightly", "draft": false, "prerelease": false, "assets": [] },
        ])
    }

    #[test]
    fn picks_the_newest_release_for_the_channel_and_this_computer() {
        let package = package::find("windows", "x86_64");
        let assets = json!([
            { "name": "Sera.Desktop_0.2.0_x64_en-US.msi", "browser_download_url": "https://example.org/a.msi", "size": 1 },
            { "name": "Sera.Desktop_0.2.0_x64-setup.exe", "browser_download_url": "https://example.org/a.exe", "size": 7, "digest": "sha256:ab" },
        ]);
        let current = Version::parse("0.1.0").unwrap();
        let stable = pick(&listed(assets.clone()), &current, false, package).unwrap();
        assert_eq!(
            (stable.version.as_str(), stable.notes.as_str()),
            ("0.2.0", "## Changes")
        );
        let asset = stable.asset.unwrap();
        assert_eq!(
            (asset.url.as_str(), asset.size),
            ("https://example.org/a.exe", 7)
        );
        assert_eq!(
            pick(&listed(assets.clone()), &current, true, package)
                .unwrap()
                .version,
            "0.3.0-beta.1"
        );
        assert!(pick(
            &listed(assets.clone()),
            &Version::parse("0.3.0").unwrap(),
            true,
            package
        )
        .is_none());
        assert!(pick(&listed(assets), &current, false, None)
            .unwrap()
            .asset
            .is_none());
    }

    #[test]
    fn checks_downloads_verifies_and_waits_for_the_restart() {
        let dir = std::env::temp_dir().join(format!("sera-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let installer = dir.join("installer.bin");
        fs::write(&installer, b"new build").unwrap();
        let digest = sha256(&installer).unwrap();
        let asset = Asset {
            name: "x".into(),
            url: installer.to_string_lossy().into_owned(),
            size: 9,
            digest: Some(format!("sha256:{digest}")),
        };
        let copy = dir.join("copy.bin");
        fetch(&Transfer::default(), &asset, &copy).unwrap();
        assert!(verify(&copy, &asset).is_ok());
        let tampered = Asset {
            digest: Some("sha256:00".into()),
            ..asset.clone()
        };
        assert!(verify(&copy, &tampered)
            .unwrap_err()
            .to_string()
            .contains("checksum"));
        let short = Asset { size: 3, ..asset };
        assert!(verify(&copy, &short)
            .unwrap_err()
            .to_string()
            .contains("9 bytes"));
        let listing = dir.join("releases.json");
        fs::write(&listing, listed(json!([])).to_string()).unwrap();
        assert_eq!(
            releases(&listing.to_string_lossy())
                .unwrap()
                .as_array()
                .map(Vec::len),
            Some(5)
        );
        assert!(releases(&dir.join("missing.json").to_string_lossy()).is_err());
        let settings = Settings::default();
        settings.attach(&dir.join("settings.json"));
        fs::create_dir_all(dir.join(FOLDER).join("0.0.1")).unwrap();
        let updates = Arc::new(Updates::default());
        assert!(updates.download(&settings).is_err());
        assert!(updates.install().is_err());
        prune(&dir.join(FOLDER), &Version::current());
        assert!(!dir.join(FOLDER).join("0.0.1").exists());
        assert_eq!(updates.status(&settings)["stage"], "unknown");
        let _ = fs::remove_dir_all(&dir);
    }
}
