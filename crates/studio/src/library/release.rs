use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{
    install::{order, PACKAGE},
    probe::Host,
};
use crate::{
    download::{self, Transfer},
    update, Fault,
};

pub const LATEST: &str =
    "https://api.github.com/repos/SeraWorkspace/Sera-workspace/releases/latest";
pub const SOURCE: &str = "SERA_DESKTOP_SERAPLOT_RELEASE";
pub const FOLDER: &str = "release";
const OFF: &str = "off";
const WHEEL: &str = ".whl";
const STAGING: &str = "part";
const SCHEMES: [&str; 2] = ["https://", "http://"];
const SYSTEMS: [(&str, &str); 3] = [
    ("win", "win_"),
    ("linux", "manylinux"),
    ("macosx", "macosx_"),
];
const ARCHES: [(&str, &str, &str); 4] = [
    ("win", "x86_64", "amd64"),
    ("win", "aarch64", "arm64"),
    ("linux", "amd64", "x86_64"),
    ("linux", "arm64", "aarch64"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unpacked {
    pub site: PathBuf,
    pub version: String,
    pub wheel: String,
}

fn fault(error: impl ToString) -> Fault {
    Fault::new(error.to_string())
}

pub fn location() -> Option<String> {
    let chosen = std::env::var(SOURCE).unwrap_or_else(|_| LATEST.to_owned());
    (chosen != OFF && !chosen.is_empty()).then_some(chosen)
}

pub fn tags(host: &Host) -> Option<(String, String, String)> {
    let python = format!("cp{}", host.python.replace('.', ""));
    let mut parts = host.platform.split('-');
    let system = parts.next()?;
    let arch = parts.next_back()?;
    let marker = SYSTEMS
        .iter()
        .find(|(name, _)| *name == system)
        .map(|(_, marker)| *marker)?;
    let arch = ARCHES
        .iter()
        .find(|(os, from, _)| *os == system && *from == arch)
        .map_or(arch, |(_, _, to)| *to);
    (python.len() > 3).then(|| (python, marker.to_owned(), arch.to_owned()))
}

pub fn fits(name: &str, host: &Host) -> bool {
    let Some((python, marker, arch)) = tags(host) else {
        return false;
    };
    let mac = marker == SYSTEMS[2].1;
    name.starts_with(&format!("{PACKAGE}-"))
        && name.ends_with(WHEEL)
        && name.contains(&format!("-{python}-"))
        && name.contains(&marker)
        && (mac || name.ends_with(&format!("_{arch}{WHEEL}")))
}

fn version(name: &str) -> String {
    name.split('-').nth(1).unwrap_or_default().to_owned()
}

pub fn wheel(release: &Value, host: &Host) -> Option<Wheel> {
    release["assets"]
        .as_array()?
        .iter()
        .filter_map(|asset| {
            Some(Wheel {
                name: asset["name"].as_str()?.to_owned(),
                url: asset["browser_download_url"].as_str()?.to_owned(),
            })
        })
        .find(|wheel| fits(&wheel.name, host))
}

pub fn cached(folder: &Path, host: &Host) -> Option<Unpacked> {
    fs::read_dir(folder.join(FOLDER))
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let stem = entry.file_name().to_str()?.to_owned();
            let wheel = format!("{stem}{WHEEL}");
            let site = entry.path();
            (fits(&wheel, host) && site.join(PACKAGE).join("__init__.py").is_file()).then(|| {
                Unpacked {
                    site,
                    version: version(&wheel),
                    wheel,
                }
            })
        })
        .max_by(|a, b| order(&a.version, &b.version))
}

pub fn unpack(archive: &Path, into: &Path) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).map_err(io::Error::other)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(io::Error::other)?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        if !relative.starts_with(PACKAGE) || entry.is_dir() {
            continue;
        }
        let target = into.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut fs::File::create(&target)?)?;
    }
    Ok(())
}

fn bring(url: &str, path: &Path) -> Result<(), Fault> {
    match SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
        true => {
            let mut response = download::request(url)?;
            download::save(&Transfer::default(), response.body_mut(), path)
        }
        false => fs::copy(url, path).map(drop).map_err(fault),
    }
}

pub fn fetch(folder: &Path, host: &Host, location: Option<&str>) -> Result<Unpacked, Fault> {
    if let Some(found) = cached(folder, host) {
        return Ok(found);
    }
    let location = location.ok_or_else(|| Fault::new("release downloads are turned off"))?;
    let release = update::releases(location)?;
    let wheel = wheel(&release, host).ok_or_else(|| {
        Fault::new(format!(
            "the latest SeraPlot release has no wheel for Python {} on {}",
            host.python, host.platform
        ))
    })?;
    let root = folder.join(FOLDER);
    fs::create_dir_all(&root).map_err(fault)?;
    let archive = root.join(&wheel.name);
    bring(&wheel.url, &archive)?;
    let stem = wheel.name.trim_end_matches(WHEEL);
    let staging = root.join(format!("{stem}.{STAGING}"));
    let _ = fs::remove_dir_all(&staging);
    let unpacked = unpack(&archive, &staging).map_err(fault);
    let _ = fs::remove_file(&archive);
    unpacked?;
    let site = root.join(stem);
    let _ = fs::remove_dir_all(&site);
    fs::rename(&staging, &site).map_err(fault)?;
    Ok(Unpacked {
        site,
        version: version(&wheel.name),
        wheel: wheel.name,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use super::*;

    fn host(python: &str, platform: &str) -> Host {
        Host {
            python: python.into(),
            platform: platform.into(),
            executable: String::new(),
        }
    }

    pub fn name(host: &Host, version: &str) -> String {
        let (python, marker, arch) = tags(host).unwrap();
        format!("{PACKAGE}-{version}-{python}-{python}-{marker}2014_{arch}{WHEEL}")
    }

    pub fn build(path: &Path, init: &str) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("seraplot/__init__.py", options).unwrap();
        zip.write_all(init.as_bytes()).unwrap();
        zip.start_file("seraplot-9.9.9.dist-info/METADATA", options)
            .unwrap();
        zip.write_all(b"Name: seraplot").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn picks_the_wheel_built_for_the_python_that_asks() {
        let windows = host("3.12", "win-amd64");
        let linux = host("3.11", "linux-x86_64");
        let mac = host("3.12", "macosx-11.0-arm64");
        let names = [
            "seraplot-2.8.9.post5-cp312-cp312-win_amd64.whl",
            "seraplot-2.8.9.post5-cp312-cp312-win_arm64.whl",
            "seraplot-2.8.9.post5-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.whl",
            "seraplot-2.8.9.post5-cp311-cp311-musllinux_1_2_x86_64.whl",
            "seraplot-2.8.9.post5-cp312-cp312-macosx_10_12_universal2.macosx_11_0_arm64.whl",
            "seraplot-2.8.9.post5.tar.gz",
        ];
        let release = serde_json::json!({
            "assets": names.iter().map(|name| serde_json::json!({
                "name": name,
                "browser_download_url": format!("https://example.invalid/{name}"),
            })).collect::<Vec<_>>()
        });
        assert_eq!(wheel(&release, &windows).unwrap().name, names[0]);
        assert_eq!(wheel(&release, &linux).unwrap().name, names[2]);
        assert_eq!(wheel(&release, &mac).unwrap().name, names[4]);
        assert!(wheel(&release, &host("3.8", "win-amd64")).is_none());
        assert_eq!(version(names[0]), "2.8.9.post5");
    }

    #[test]
    fn unpacks_the_package_once_and_reuses_it() {
        let root = std::env::temp_dir().join(format!("sera-release-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let asking = host("3.12", "linux-x86_64");
        let file = name(&asking, "9.9.9");
        let archive = root.join(&file);
        build(&archive, "__version__ = '9.9.9'\n");
        let release = root.join("release.json");
        fs::write(
            &release,
            serde_json::json!({ "assets": [{ "name": file, "browser_download_url": archive.display().to_string() }] })
                .to_string(),
        )
        .unwrap();
        let folder = root.join("library");
        assert!(fetch(&folder, &asking, None).is_err());
        let unpacked = fetch(&folder, &asking, release.to_str()).unwrap();
        assert_eq!(unpacked.version, "9.9.9");
        assert!(unpacked.site.join(PACKAGE).join("__init__.py").is_file());
        assert!(!unpacked.site.join("seraplot-9.9.9.dist-info").exists());
        assert_eq!(cached(&folder, &asking), Some(unpacked));
        assert!(cached(&folder, &host("3.11", "linux-x86_64")).is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
