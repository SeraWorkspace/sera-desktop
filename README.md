<p align="center">
  <img src="https://raw.githubusercontent.com/SeraWorkspace/.github/main/profile/assets/banner.png" alt="SeraPlot" width="380">
</p>

<h3 align="center">Sera Desktop — the SeraPlot studio for Windows, macOS and Linux</h3>

<p align="center">
  <a href="https://github.com/SeraWorkspace/sera-desktop/actions/workflows/ci.yml"><img src="https://github.com/SeraWorkspace/sera-desktop/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/SeraWorkspace/sera-desktop/releases"><img src="https://img.shields.io/github/v/release/SeraWorkspace/sera-desktop?include_prereleases&color=2b4aa8" alt="Release"></a>
  <img src="https://img.shields.io/badge/platforms-windows%20%7C%20macOS%20%7C%20linux-c9a46a" alt="Platforms">
  <img src="https://img.shields.io/badge/built%20with-Rust-b7410e?logo=rust&logoColor=white" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-22c55e" alt="MIT"></a>
</p>

Open a dataset, get chart suggestions, style and export — without writing code, fully offline, powered by the same [SeraPlot](https://github.com/SeraWorkspace/Sera-workspace) engine as the Python, JavaScript, C#, C++ and Java libraries.

> **Status: early development.** The core (tables, data sources, chart suggestions, commands) works today from the command line. The windowed studio is being built — see the [roadmap](ROADMAP.md) and [milestones](https://github.com/SeraWorkspace/sera-desktop/milestones).

## Try it

Download a build for your platform from [Releases](https://github.com/SeraWorkspace/sera-desktop/releases), or build it:

```bash
git clone https://github.com/SeraWorkspace/sera-desktop
cd sera-desktop
cargo run --release -- sales.csv
```

```
2 rows × 3 columns
  region                   Categorical
  sales                    Numeric
  margin                   Numeric

Suggested charts
  bar          labels=region, values=sales
  bar_3d       labels=region, values=sales
  line         x=sales, y=margin
  pie          labels=region, values=sales
  scatter      x=sales, y=margin
  histogram    values=sales
```

## What it will do

| | |
|---|---|
| 📂 **Import** | CSV, Excel, JSON, Parquet, SQLite and databases, clipboard, URLs |
| 🧮 **Transform** | Filter, group, pivot, join and computed columns, with undo |
| 📊 **Build** | 400+ SeraPlot chart variants, 3D, maps and live streams, picked by drag and drop |
| 🎨 **Style** | Theme studio, brand kits, dashboards and linked filters |
| 📤 **Export** | PNG, SVG, PDF, interactive HTML, GIF/MP4, and code in five languages |
| 🖥️ **Everywhere** | Signed installers for Windows, macOS and Linux, auto-update |

The full map is in [ROADMAP.md](ROADMAP.md); the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## Contributing

`main` is protected: branch, open a pull request, CI runs on all three platforms. Pick an issue labelled [`good first issue`](https://github.com/SeraWorkspace/sera-desktop/issues?q=is%3Aopen+label%3A%22good+first+issue%22) or comment on an epic to claim a task. See [CONTRIBUTING.md](CONTRIBUTING.md).
