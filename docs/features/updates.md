# Updates

[Feature guide](../FEATURES.md) › Updates

Sera Desktop keeps itself up to date from its GitHub releases: it checks when it starts, downloads the new version in the background while you work, checks the file against the published checksum and installs it when you restart.

![Checking for updates, downloading the 0.2.0 installer and seeing it checked and ready to run on restart](../gifs/updates.gif)

![The Updates dialog: Sera Desktop 0.2.0 is available as a pre-release, with its installer name and size, the release notes, the boxes to check at startup and to include pre-releases, and the Release page and Download buttons](../screenshots/features/42-updates.png)

## What you can do

- Know when a new version is out, without leaving the app.
- Read what changed before you update.
- Download it in the background and install it on the next restart.
- Choose whether to check at startup and whether to get pre-releases.

## How to

### Check for updates

*Help › Check for updates…* opens the **Updates** dialog. When the app starts, it checks once a day on its own; turn that off with *Check for updates when the app starts*. The dialog shows when it last checked and which version is running.

When a newer version exists, the status bar shows *Update 0.2.0 available*; click it to open the dialog. The dialog gives the version, whether it is a pre-release, its date, the installer that fits this computer with its size, and the release notes. **Release page** opens the release on GitHub.

### Download and install

![The Updates dialog after the download: the installer was downloaded and checked and runs when you quit, with the Restart now button; the status bar reads Restart to update to 0.2.0](../screenshots/features/43-updates-ready.png)

**Download** fetches the installer in the background, with its progress; **Cancel** stops it. Once it is complete, Sera Desktop checks its size and, when the release publishes one, its SHA-256 checksum. A file that does not match is deleted and never run.

The update installs when you quit, or right away with **Restart now**:

| System | Installer | What happens |
| --- | --- | --- |
| Windows | `_x64-setup.exe` | The installer runs without questions when you quit, and opens the new version if you chose *Restart now*. |
| macOS | `_universal.dmg` | The disk image opens when you quit; drag Sera Desktop to Applications. |
| Linux | `_amd64.AppImage`, `_aarch64.AppImage` | The AppImage you run is replaced when you quit, and starts again after *Restart now*. |

Installed with a package manager (`.deb`, `.rpm`, winget, Homebrew)? Update with it instead: on Linux outside an AppImage the dialog tells you a new version exists and links to its page, without a *Download* button.

### Pre-releases

While Sera Desktop is in `0.x`, every release is a pre-release, so *Include pre-releases* is on by default. Turn it off to wait for stable versions. Drafts are never offered.

## Good to know

Downloads go to the `updates` folder next to the app's settings, and older ones are removed once you run a newer version. Sera Desktop only asks GitHub for the list of releases and, when you click **Download**, for the installer. Set `SERA_DESKTOP_RELEASES` to a URL or a file with the same JSON as GitHub's releases list to test updates against your own builds.

## See also

- [Projects and recovery](projects-and-recovery.md) for what happens to your work when the app restarts
