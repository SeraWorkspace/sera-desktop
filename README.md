<p align="center">
  <img src="crates/studio/icons/128x128@2x.png" alt="" width="96">
</p>

<h1 align="center">Sera Desktop</h1>

<p align="center">Open a data file, look at its columns, chart it with SeraPlot. Offline, on Windows, macOS and Linux.</p>

<p align="center">
  <a href="https://github.com/SeraWorkspace/sera-desktop/actions/workflows/ci.yml"><img src="https://github.com/SeraWorkspace/sera-desktop/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/SeraWorkspace/sera-desktop/releases"><img src="https://img.shields.io/github/v/release/SeraWorkspace/sera-desktop?include_prereleases&color=555" alt="Release"></a>
  <img src="https://img.shields.io/badge/platforms-windows%20%7C%20macOS%20%7C%20linux-555" alt="Platforms">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-555" alt="MIT"></a>
</p>

<p align="center">
  <img src="docs/screenshots/chart3d-dark.png" alt="Sera Desktop showing retail revenue by region as a 3D bar chart, with the dataset list on the left and the chart settings on the right">
</p>

## What it does today

The [feature guide](docs/FEATURES.md) walks through every feature with screenshots and shortcuts.

- **Opens delimited and JSON files** — `.csv`, `.tsv`, `.txt`, `.dat`, `.psv`, `.ssv`, `.tab`, `.json`, `.ndjson`, `.jsonl` — with the delimiter, the encoding (UTF-8, UTF-16, Windows-1252) and the header row detected for you. Nested JSON objects become dotted columns such as `metrics.latency`. Files over 1 MiB are memory-mapped and large ones are parsed on every core: 2 million rows in 150 ms.
- **Opens spreadsheets** — `.xlsx`, `.xlsm`, `.xlsb`, `.xls`, `.ods` — with the header row detected and dates kept as dates. A workbook with several sheets asks which ones to open; each sheet becomes its own dataset, named `book.xlsx › Sheet`, and keeps its sheet in a saved project.
- **Opens SQLite databases** — `.sqlite`, `.sqlite3`, `.db`, `.db3` — table by table, view by view, or through a SQL query typed in the same picker. The database is read from a private in-memory copy and only queries that read data run, so the file on disk is never touched. Each table or query becomes its own dataset and is kept in a saved project.
- **Opens data from a URL** — *File › Open from URL…* (Ctrl+Shift+O) downloads any supported file over HTTPS with the system's certificates, shows its progress, can be cancelled at any time and remembers recent addresses. Addresses without an extension are named from the server's content type, and every download is recorded in the activity journal.
- **Shows every row** in a virtualized grid that only keeps the visible rows in memory, whatever the file size.
- **Profiles each column**: type, nulls, distinct values, min / mean / max, a histogram for numbers and the most frequent values for text.
- **Suggests charts** from the shape of the data and renders them with the same SeraPlot engine as the Python, JavaScript, C#, C++ and Java libraries: bar, pie, line, scatter, histogram, 3D bar and 3D scatter, with aggregation and themes.
- **Filters with processes**: an ordered list of steps per file — keep or drop rows where a condition holds, hide columns, force columns or rows back in, keep only some columns. Each step can be switched off, reordered or copied to another file, and the list is saved and restored with the file. Hide a row or a column straight from the grid. The grid, the profiles and the charts all follow, in about 25 ms on 2 million rows.
- **Exports** the chart as PNG at any size up to 4× scale, as SVG, as a vector PDF, or as a self-contained interactive HTML file, and copies it to the clipboard as an image.
- **Works in tabs**: every dataset you open gets a tab above the grid and the chart, and *New tab* (<kbd>Ctrl</kbd> <kbd>T</kbd>) opens another view of the same data, so several charts of one file sit side by side. Each tab keeps its own mode and chart; drag tabs to reorder them, close them with the cross, a middle click or <kbd>Ctrl</kbd> <kbd>W</kbd>, and cycle with <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>PageUp</kbd>. Tabs are saved with the project and the autosave.
- **Opens several windows**: *New window* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd>) starts another window with its own project, and any chart can move into a window of its own that stays in sync with its tab and the data.
- **Takes plugins**: a folder with a `plugin.json` and a `main.rhai` adds file formats to open and save, script verbs and commands, sandboxed like scripts. See the [example](docs/plugins/pipe-tables).
- **Bridges to Python**: *Run Python script…* runs your own Python on the current table (`rows`, `df`, `table_path`) and shows the SeraPlot charts it makes, its output and its errors with their line.
- **Runs Jupyter notebooks**: open a `.ipynb`, edit code and Markdown cells, run one, some or all of them and see their outputs, with the file saved back as a standard notebook.
- **Reports problems responsibly**: crashes are kept as reports on your computer, and nothing is sent unless you open one as a GitHub issue yourself.
- **Runs your own scripts on the data**: the **Scripts** panel holds an ordered pipeline of small scripts per file, run before the processes. A script gets the table as `table` and cleans or reshapes it — rename, drop or reorder columns, filter rows with a closure or a process operator, group and aggregate, pivot, melt, join another open file, map, add, fill, trim, replace, cast, sort, dedupe — then can `table.save("clean.csv")` to have the result written to the pipeline's output folder (by default next to the file) as CSV, TSV, JSON or JSON lines. Scripts are written in [Rhai](https://rhai.rs), embedded in the app: nothing to install, the same on every system, and no access to files, the network or other programs, so a script can only change the table and ask the app to save it. A broken script shows its line and message and the others still run; a script that runs too long is stopped. The pipeline runs again when it changes, on *Run*, and when the file changes on disk. Keep scripts you reuse in your personal library and add them to any file; pipelines are saved with the file and in projects, journaled, and in a live session they run on the host, only editors change them, and only the host's own runs write files.
- **Saves projects** as `.sera` files: the open files with paths relative to the project, the bundled samples by name, each file's processes, the chart and the active dataset, in plain versioned JSON that diffs cleanly in git. Open one like any file, or drop it on the window; a file that moved is found again below the project folder, or Sera Desktop asks you to locate it, keeps its processes and updates the project.
- **Never loses a session**: the open files, their processes and the chart are autosaved a few seconds after every change. If Sera Desktop does not close normally, the next launch offers to restore everything; a normal exit leaves nothing behind.
- **Native menus** (File, Edit, Data, Chart, View, Help) are generated from the same command registry as the palette and the shortcuts, and grey out whatever does not apply yet.
- **Hosts live sessions**, like Live Share: *Live › Start hosting this session…* opens a small server on your local network and shows a join code; nothing listens before that, and *Stop hosting* closes it. Whoever joins with the code (*Live › Join a session…*) sees your datasets, grid, profiles, processes and chart through you — the files never leave your computer — and follows what you do, or stops following. Guests are read-only or can edit processes and the chart; change a guest's role or remove them from the **Live session** panel, which also shows who is connected. Removing a guest renews the join code. Traffic is plain HTTP guarded by a random token and per-guest secrets, so host on networks you trust.
- **Keeps an activity journal**: opening or closing a file, changing processes, saving or opening a project, changing, copying or exporting the chart, hosting, joining and leaving sessions are appended, with who did it and when (guests' actions under their own name on the host), to `activity.jsonl` next to the settings. The **Activity** panel (*View › Activity journal*) lists it newest first, filters it by text, kind and person, follows new entries live and exports the whole journal as CSV, JSON or JSON lines.
- **Remembers your workspace**: move panels between the left and right docks, fold them, resize them, reorder the toolbar. The layout and theme are saved and restored on the next launch.

<p align="center">
  <img src="docs/screenshots/processes-dark.png" alt="The processes panel keeping rows whose species is not cirrus, hiding the petal_width column and the first two rows, with the grid showing 118 of 180 rows">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/table-light.png" alt="Data grid with column profiles in the light theme"></td>
    <td width="50%"><img src="docs/screenshots/custom-dark.png" alt="A rearranged workspace with the inspector moved to the left dock and a latency line chart"></td>
  </tr>
  <tr>
    <td align="center"><sub>Data grid and column profiles</sub></td>
    <td align="center"><sub>Inspector dragged to the left, other panels folded</sub></td>
  </tr>
</table>

## Install

Download the installer for your platform from [Releases](https://github.com/SeraWorkspace/sera-desktop/releases):

| Platform | Installer |
| --- | --- |
| Windows 10 and 11 (x64) | `…_x64-setup.exe`, or `…_x64_en-US.msi` for managed deployments |
| macOS 11 or later (Apple silicon and Intel) | `…_universal.dmg` |
| Linux x64 and ARM64 | `.AppImage`, `.deb` or `.rpm` |

Each release also has portable archives with the `sera-studio` window and the `sera-desktop` command line, and a `SHA256SUMS` file. On Windows the WebView2 runtime is already part of the system; the portable Linux archives need `libwebkit2gtk-4.1`. The installers are not code-signed yet, so Windows SmartScreen and macOS Gatekeeper ask for confirmation the first time.

## Build from source

```bash
git clone https://github.com/SeraWorkspace/sera-desktop
git clone --depth 1 https://github.com/SeraWorkspace/Sera-workspace
cd sera-desktop
node scripts/sync-wasm.mjs ../Sera-workspace
cargo run --release -p sera-desktop-studio
```

`sync-wasm` copies the SeraPlot WebAssembly engine into `ui/vendor`. Without it the app still opens files and shows the grid, but cannot draw charts.

Linux needs the Tauri system libraries first:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev
```

## Keyboard

| | |
|---|---|
| <kbd>Ctrl</kbd> <kbd>O</kbd> | Open a file or a project |
| <kbd>Ctrl</kbd> <kbd>S</kbd> | Save the project |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd> | Save the project as… |
| <kbd>Ctrl</kbd> <kbd>E</kbd> | Export the chart |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd> | Copy the chart as an image |
| <kbd>Ctrl</kbd> <kbd>N</kbd> | Switch to the chart builder |
| <kbd>Ctrl</kbd> <kbd>T</kbd> | New tab on the current dataset |
| <kbd>Ctrl</kbd> <kbd>W</kbd> | Close the tab |
| <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>PageUp</kbd> | Next / previous tab |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> | Command palette, including *Reset layout* |

On macOS use <kbd>⌘</kbd> instead of <kbd>Ctrl</kbd>. Every shortcut can be changed or removed in **View › Keyboard shortcuts…**; a key already taken is refused with the name of the command that owns it, and the menus follow at once.

## Command line

The same engine ships as a small CLI for scripts and quick checks:

```console
$ sera-desktop sales.csv
sales.csv — 2 rows × 3 columns, 165 B in memory
  region  categorical  0 nulls  100 B
  sales   numeric      0 nulls  24 B
  margin  numeric      0 nulls  24 B

charts for sales.csv
  bar        labels=region, values=sales
  bar_3d     labels=region, values=sales
  line       x=sales, y=margin
  pie        labels=region, values=sales
  scatter    x=sales, y=margin
  histogram  values=sales
```

`sera-desktop help` lists the other verbs (`describe`, `stats`, `bench`, `formats`, `commands`, `engine`). `bench` times parsing, profiling and chart shaping on your own file.

## How it is built

A Rust core holds each table in columns — numbers as contiguous `f64`, text as dictionary codes, nulls as one bit per row — and computes statistics with AVX or NEON kernels picked at startup. Charts are shaped in Rust — grouped across threads, reduced with LTTB, cached — so only a few thousand values ever reach the Tauri 2 window, where the SeraPlot WebAssembly engine draws them. Readers, chart families, commands, IPC endpoints, panels and toolbar items are all registries: adding one is a single declaration next to its code.

Details are in [ARCHITECTURE.md](ARCHITECTURE.md); what comes next — Excel and Parquet, transforms, dashboards, installers — is in [ROADMAP.md](ROADMAP.md).

## Contributing

`main` is protected: work on a branch and open a pull request; CI lints the Rust and the UI and runs the tests on Windows, macOS and Linux. Issues labelled [`good first issue`](https://github.com/SeraWorkspace/sera-desktop/issues?q=is%3Aopen+label%3A%22good+first+issue%22) are a good place to start. See [CONTRIBUTING.md](CONTRIBUTING.md).
