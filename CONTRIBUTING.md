# Contributing to Sera Desktop

1. Comment on the issue you want to take so nobody duplicates the work.
2. Branch from `main` (`feat/…`, `fix/…`) — `main` only changes through pull requests.
3. Follow the registry pattern: a new data source, chart family or command is a type plus one `inventory::submit!` next to it. Never add a `match` over every known source or chart.
4. Keep `sera-desktop-core` free of UI code and cover new behaviour with unit tests.
5. Before pushing:

   ```bash
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test --workspace
   ```

6. To try the studio without touching your own settings, point `SERA_DESKTOP_CONFIG` at a scratch folder: the settings, the autosave and the activity journal go there. Two instances with different folders can host and join each other's session on one machine (host for *Only this computer*).
7. Use [Conventional Commits](https://www.conventionalcommits.org) and keep commits small.

Releases are cut by pushing a `v<version>` tag that matches the version in `Cargo.toml` and `crates/studio/tauri.conf.json`. The release workflow creates a draft release, builds the installers (MSI and NSIS on Windows, a universal DMG on macOS, AppImage, deb and rpm on Linux x64 and ARM64) and the portable archives, attaches a `SHA256SUMS` file and publishes the release. Running the workflow by hand (*Actions › Release › Run workflow*) builds the same files into a draft release that stays unpublished, to check a release before tagging it.
