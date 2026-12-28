# Contributing to Sera Desktop

1. Comment on the issue you want to take so nobody duplicates the work.
2. Fork the repository and branch from `main` (`feat/…`, `fix/…`). Anyone can open a pull request, member of the team or not. `main` only changes through pull requests.
   Members with write access can also work here, on a branch named `contrib/<short-description>`. Every other branch belongs to the leaders: only they can create it, push to it or delete it.
3. Follow the registry pattern: a new data source, chart family or command is a type plus one `inventory::submit!` next to it. Never add a `match` over every known source or chart.
4. Keep `sera-desktop-core` free of UI code and cover new behaviour with unit tests.
5. Before pushing:

   ```bash
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test --workspace
   ```

   A change on a hot path (parsing, kernels, shapers, processes) should also keep the Criterion suite inside its budget: `cargo bench -p sera-desktop-core --bench engine -- --save-baseline before` on `main`, the same with `--baseline before` on your branch, then `node scripts/budget.mjs target/criterion 0.25`. CI runs the same comparison and fails above a 25 % slowdown.

6. To try the studio without touching your own settings, point `SERA_DESKTOP_CONFIG` at a scratch folder: the settings, the autosave and the activity journal go there. Two instances with different folders can host and join each other's session on one machine (host for *Only this computer*).
7. The end-to-end tests drive the real interface against the real endpoints in headless Chromium: the `harness` example serves `ui/` with a small stand-in for the Tauri bridge (`e2e/harness.js`) that forwards every call to the same IPC router the app uses, and `e2e/run.mjs` opens `e2e/fixtures/sales.csv` from the *Open* button, builds a bar chart and exports it as PNG, SVG, PDF and HTML. CI runs them on Linux, macOS and Windows; screenshots of each step land in `target/e2e`.

   ```bash
   cargo build --example harness
   npm install --no-save --no-package-lock --prefix e2e playwright@1.49.1
   npx --prefix e2e playwright install chromium
   node e2e/run.mjs
   ```

8. Use [Conventional Commits](https://www.conventionalcommits.org) and keep commits small.

Releases are cut by pushing a `v<version>` tag that matches the version in `Cargo.toml` and `crates/studio/tauri.conf.json`. The release workflow creates a draft release, builds the installers (MSI and NSIS on Windows, a universal DMG on macOS, AppImage, deb and rpm on Linux x64 and ARM64) and the portable archives, attaches a `SHA256SUMS` file and publishes the release. When GitHub has no macOS runner to give, the Windows and Linux files are still published; *Re-run failed jobs* then builds the macOS files, attaches them and refreshes `SHA256SUMS`. Running the workflow by hand (*Actions › Release › Run workflow*) builds the same files into a draft release that stays unpublished, to check a release before tagging it.

### Signing and store secrets

Every secret below is optional: without it the release still builds, unsigned, and the workflow says so in a warning. Add them in *Settings › Secrets and variables › Actions*.

| Secret | Used for |
|---|---|
| `APPLE_CERTIFICATE` | Base64 of the *Developer ID Application* certificate exported as `.p12` (`base64 -i cert.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | Password of that `.p12` |
| `APPLE_SIGNING_IDENTITY` | Its name, such as `Developer ID Application: Name (TEAMID)` |
| `WINDOWS_CERTIFICATE` | Base64 of the code-signing certificate as `.pfx` (`[Convert]::ToBase64String([IO.File]::ReadAllBytes("cert.pfx"))`); the MSI and the NSIS installer are signed and timestamped |
| `WINDOWS_CERTIFICATE_PASSWORD` | Password of that `.pfx` |
| `WINGET_TOKEN` | A classic personal access token with `public_repo`; tagged releases submit the winget manifests to `microsoft/winget-pkgs` with `wingetcreate` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarization: the Apple ID, an app-specific password and the team id; the DMG is notarized and stapled when all three are set with the certificate |

Each release also carries `sera-desktop.rb`, a Homebrew cask filled with the version and the SHA-256 of the universal DMG. Copy it to `Casks/sera-desktop.rb` in a tap repository (for example `SeraWorkspace/homebrew-tap`) so that `brew install --cask seraworkspace/tap/sera-desktop` works, or open a pull request to `Homebrew/homebrew-cask` once the app is notarized.

Each release also carries `winget-manifests.zip`, the three winget manifests of `SeraWorkspace.SeraDesktop` filled with the MSI address and its SHA-256 (templates in `packaging/winget`). Without `WINGET_TOKEN` they can be submitted by hand with `wingetcreate submit <folder>`; once accepted, `winget install SeraWorkspace.SeraDesktop` installs the app.

The Linux job also builds `sera-desktop.flatpak` from the amd64 deb inside the GNOME 47 runtime and attaches `flathub-manifest.tar.gz`: the manifest (`io.github.seraworkspace.desktop.yml`, pointing at the released deb with its SHA-256), the desktop entry and the AppStream metadata, templates in `packaging/flatpak`. To publish on Flathub, open a submission pull request on `flathub/flathub` with those three files; later releases only need the version, the address and the checksum updated in the Flathub repository. The bundle installs locally with `flatpak install --user sera-desktop.flatpak`.
