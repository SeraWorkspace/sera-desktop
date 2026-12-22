use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

pub type Apply = fn(&Path, bool) -> io::Result<()>;
pub type Usable = fn() -> bool;

pub struct Package(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Apply,
    pub Usable,
);

inventory::collect!(Package);

impl Package {
    pub fn os(&self) -> &'static str {
        self.0
    }

    pub fn arch(&self) -> &'static str {
        self.1
    }

    pub fn suffix(&self) -> &'static str {
        self.2
    }

    pub fn how(&self) -> &'static str {
        self.3
    }

    pub fn matches(&self, asset: &str) -> bool {
        asset.ends_with(self.suffix())
    }

    pub fn apply(&self, installer: &Path, relaunch: bool) -> io::Result<()> {
        (self.4)(installer, relaunch)
    }

    pub fn usable(&self) -> bool {
        (self.5)()
    }
}

fn always() -> bool {
    true
}

fn portable() -> bool {
    std::env::var_os("APPIMAGE").is_some()
}

fn setup(installer: &Path, relaunch: bool) -> io::Result<()> {
    let mut command = Command::new(installer);
    command.arg("/P");
    if relaunch {
        command.arg("/R");
    }
    command.spawn().map(drop)
}

fn disk(installer: &Path, _: bool) -> io::Result<()> {
    Command::new("open").arg(installer).spawn().map(drop)
}

#[cfg(unix)]
fn runnable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn runnable(_: &Path) -> io::Result<()> {
    Ok(())
}

fn image(installer: &Path, relaunch: bool) -> io::Result<()> {
    let target = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::other("this copy was installed by a package manager, update it there")
        })?;
    let staging = target.with_extension("update");
    fs::copy(installer, &staging)?;
    runnable(&staging)?;
    fs::rename(&staging, &target)?;
    match relaunch {
        true => Command::new(&target).spawn().map(drop),
        false => Ok(()),
    }
}

inventory::submit! { Package("windows", "x86_64", "_x64-setup.exe", "The installer runs when you quit and reopens the app if you restart.", setup, always) }
inventory::submit! { Package("windows", "aarch64", "_arm64-setup.exe", "The installer runs when you quit and reopens the app if you restart.", setup, always) }
inventory::submit! { Package("macos", "aarch64", "_universal.dmg", "The disk image opens when you quit: drag Sera Desktop to Applications.", disk, always) }
inventory::submit! { Package("macos", "x86_64", "_universal.dmg", "The disk image opens when you quit: drag Sera Desktop to Applications.", disk, always) }
inventory::submit! { Package("linux", "x86_64", "_amd64.AppImage", "The AppImage is replaced when you quit.", image, portable) }
inventory::submit! { Package("linux", "aarch64", "_aarch64.AppImage", "The AppImage is replaced when you quit.", image, portable) }

pub struct Browser(pub &'static str, pub &'static str);

inventory::collect!(Browser);

inventory::submit! { Browser("windows", "explorer") }
inventory::submit! { Browser("macos", "open") }
inventory::submit! { Browser("linux", "xdg-open") }

pub fn browse(page: &str) -> io::Result<()> {
    let browser = inventory::iter::<Browser>
        .into_iter()
        .find(|browser| browser.0 == std::env::consts::OS)
        .ok_or_else(|| io::Error::other("no browser is known for this system"))?;
    Command::new(browser.1).arg(page).spawn().map(drop)
}

pub fn all() -> impl Iterator<Item = &'static Package> {
    inventory::iter::<Package>.into_iter()
}

pub fn find(os: &str, arch: &str) -> Option<&'static Package> {
    all().find(|package| package.os() == os && package.arch() == arch)
}

pub fn native() -> Option<&'static Package> {
    find(std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_release_target_has_a_package() {
        let names = [
            ("windows", "x86_64", "Sera.Desktop_0.2.0_x64-setup.exe"),
            ("macos", "aarch64", "Sera.Desktop_0.2.0_universal.dmg"),
            ("linux", "x86_64", "Sera.Desktop_0.2.0_amd64.AppImage"),
            ("linux", "aarch64", "Sera.Desktop_0.2.0_aarch64.AppImage"),
        ];
        assert!(names
            .iter()
            .all(|(os, arch, asset)| find(os, arch).is_some_and(|p| p.matches(asset))));
        assert!(!find("windows", "x86_64")
            .unwrap()
            .matches("Sera.Desktop_0.2.0_x64_en-US.msi"));
        assert!(find("plan9", "mips").is_none());
    }
}
