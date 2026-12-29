<p align="center">
  <img src="crates/studio/icons/128x128@2x.png" alt="" width="96">
</p>

<h1 align="center">Sera Desktop</h1>

<p align="center">Open a data file, look at its columns, chart it with SeraPlot. Offline, on Windows, macOS and Linux.</p>

<p align="center">
  <a href="https://github.com/SeraWorkspace/sera-desktop/actions/workflows/ci.yml"><img src="https://github.com/SeraWorkspace/sera-desktop/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/SeraWorkspace/sera-desktop/releases"><img src="https://seraworkspace.github.io/badges/desktop.svg" alt="Release"></a>
  <img src="https://seraworkspace.github.io/badges/platforms.svg" alt="Platforms">
  <a href="LICENSE"><img src="https://seraworkspace.github.io/badges/license.svg" alt="MIT"></a>
</p>

<p align="center">
  <a href="https://seraworkspace.github.io/Sera-workspace/tooling/desktop.html"><b>Guide</b></a> ·
  <a href="https://seraworkspace.github.io/Sera-workspace/">SeraPlot site</a> ·
  <a href="https://seraworkspace.github.io/Sera-workspace/showcase.html">Chart catalog</a> ·
  <a href="https://seraworkspace.github.io/Sera-workspace/getting-started/chart-methods.html">Chart methods</a> ·
  <a href="https://github.com/SeraWorkspace/notebook-sera">Notebooks</a> ·
  <a href="https://seraworkspace.github.io/Sera-workspace/tooling/vscode.html">VS Code extension</a> ·
  <a href="https://github.com/SeraWorkspace/Sera-workspace/discussions">Discussions</a>
</p>

<p align="center">
  <img src="docs/screenshots/features/00-hero.png" alt="Sera Desktop in the dark theme showing retail revenue by region as a 3D bar chart, with the datasets, processes and scripts on the left and the chart types on the right">
</p>

## What it does today

<p align="center">
  <b>Offline</b> · <b>no account</b> · <b>2 million rows parsed in 150 ms</b> · <b>Every SeraPlot chart, in 2D, 3D and on maps</b> · <b>Python and Jupyter built in</b>
</p>

<table>
  <tr>
    <td width="33%" valign="top">
      <a href="docs/features/opening-data.md"><img src="docs/screenshots/features/10-sqlite-query.png" alt="Picking the tables of a SQLite database and typing a SQL query"></a><br>
      <b><a href="docs/features/opening-data.md">Open anything</a></b><br>
      <sub>CSV, JSON, GeoJSON, Parquet, Arrow, Excel and SQLite, from disk, a URL or the clipboard, PostgreSQL, MySQL and SQL Server servers, and live streams from a file, a socket or a serial port. Delimiter, encoding, header and dates detected for you.</sub>
    </td>
    <td width="33%" valign="top">
      <a href="docs/features/grid-and-profiles.md"><img src="docs/screenshots/features/02-grid-profiles.png" alt="The data grid with a profile for every column"></a><br>
      <b><a href="docs/features/grid-and-profiles.md">See every row</a></b><br>
      <sub>A virtualized grid that stays smooth on any file size, with sorting, search, cells copied straight into Excel and a profile of every column.</sub>
    </td>
    <td width="33%" valign="top">
      <a href="docs/features/data-explorer.md"><img src="docs/screenshots/features/31-explorer.png" alt="The Data Explorer with missing values, duplicates and a correlation matrix"></a><br>
      <b><a href="docs/features/data-explorer.md">Explore the data</a></b><br>
      <sub>Missing values, duplicates and correlations at a glance, outliers and pandas code from a right click, and the cleaned rows exported to CSV, JSON, Parquet or Excel.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/processes.md"><img src="docs/screenshots/features/03-processes.png" alt="Processes filtering rows and hiding a column"></a><br>
      <b><a href="docs/features/processes.md">Filter without code</a></b><br>
      <sub>Keep or drop rows and columns in steps you can switch off, reorder and undo. The file is never touched.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/scripts.md"><img src="docs/screenshots/features/16-scripts.png" alt="The script editor over a two-step pipeline"></a><br>
      <b><a href="docs/features/scripts.md">Reshape with scripts</a></b><br>
      <sub>Sandboxed pipelines that rename, group, pivot, melt and join, then save the result every time the file changes. Unchanged steps come from a cache, and scripts open from and save to <code>.rhai</code> files.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/charts.md"><img src="docs/screenshots/features/30-chart-methods.png" alt="A bar chart with a subtitle, value labels and a dashed target line"></a><br>
      <b><a href="docs/features/charts.md">Build charts</a></b><br>
      <sub>Every chart, variant and method of the SeraPlot installed with your Python, in a gallery pictured by SeraPlot itself, suggested from the shape of the data, columns dragged onto roles, then zoomed, selected and annotated right on the chart.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/3d-charts.md"><img src="docs/screenshots/features/05-chart-3d.png" alt="A 3D bar chart on a dark stage"></a><br>
      <b><a href="docs/features/3d-charts.md">Go 3D</a></b><br>
      <sub>Real 3D scenes you rotate, zoom and pan with the mouse or a camera pad.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/themes-and-brand-kits.md"><img src="docs/screenshots/features/31-theme-studio.png" alt="The theme studio with a live preview"></a><br>
      <b><a href="docs/features/themes-and-brand-kits.md">Style and brand</a></b><br>
      <sub>A theme studio with live preview, themes saved and shared, and brand kits that put your logo on every chart.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/export.md"><img src="docs/screenshots/features/07-export.png" alt="The export dialog"></a><br>
      <b><a href="docs/features/export.md">Export anywhere</a></b><br>
      <sub>PNG, SVG, PDF, interactive HTML, GIF and MP4, or the code that draws it in Python, JavaScript, C#, C++ or Java. SeraPlot code opens back as a chart.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/notebooks.md"><img src="docs/screenshots/features/22-notebook-execution.png" alt="A notebook with stale cells flagged and run times shown"></a><br>
      <b><a href="docs/features/notebooks.md">Run notebooks</a></b><br>
      <sub>Jupyter notebooks that trade data with the app both ways, with smart re-runs, interactive tables, a variable inspector, a run history to go back to, a memory profiler that catches leaks, and HTML or PDF reports.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/python.md"><img src="docs/screenshots/features/19-python.png" alt="A Python script and the SeraPlot chart it made"></a><br>
      <b><a href="docs/features/python.md">Bring your Python</a></b><br>
      <sub>Run your own Python, typed in or opened from a <code>.py</code> file, on the open table as rows or a DataFrame, see its SeraPlot charts beside it, and get a <code>result</code> DataFrame back as a dataset.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/live-sessions.md"><img src="docs/screenshots/features/13-live-host.png" alt="Starting to host a live session"></a><br>
      <b><a href="docs/features/live-sessions.md">Work together</a></b><br>
      <sub>Host a live session on your network: guests follow along or edit, notebooks included, and the files never leave your computer.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/tabs-and-windows.md"><img src="docs/screenshots/features/17-windows.png" alt="A chart in its own window"></a><br>
      <b><a href="docs/features/tabs-and-windows.md">Tabs and windows</a></b><br>
      <sub>Several charts of one file side by side, a chart on a second screen, two projects at once.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/projects-and-recovery.md"><img src="docs/screenshots/features/14-recovery.png" alt="The dialog offering to restore the last session"></a><br>
      <b><a href="docs/features/projects-and-recovery.md">Never lose work</a></b><br>
      <sub>Projects as plain JSON that diffs in git, autosave with crash recovery, and crash reports that stay on your computer.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/dashboards.md"><img src="docs/screenshots/features/33-linked-selection.png" alt="A dashboard where clicking East on the bar chart highlights it on the pie chart"></a><br>
      <b><a href="docs/features/dashboards.md">Build dashboards</a></b><br>
      <sub>Pin charts to a snapping grid and link them: one click highlights or filters every chart of the dataset. Then <a href="docs/features/presentation.md">present</a> them full screen, slide by slide.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/pipelines.md"><img src="docs/screenshots/features/37-pipeline-flow.png" alt="A Python treatment drawn as a graph of blocks"></a><br>
      <b><a href="docs/features/pipelines.md">Watch the pipeline</a></b><br>
      <sub>A Python treatment played block by block, with a debugger that points at the step that lost rows or brought bad values.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/versions-and-diff.md"><img src="docs/screenshots/features/43-data-diff.png" alt="Two versions of a dataset compared row by row"></a><br>
      <b><a href="docs/features/versions-and-diff.md">Compare versions</a></b><br>
      <sub>Save versions of a dataset, restore them, and diff any two: added, removed and changed rows, types and distributions.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/reproducibility.md"><img src="docs/screenshots/features/46-runs.png" alt="A recorded run replayed with what changed"></a><br>
      <b><a href="docs/features/reproducibility.md">Replay a run</a></b><br>
      <sub>Record the data, steps and versions behind a table, replay them later and see exactly what changed.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/plugins.md"><img src="docs/screenshots/features/47-plugin-catalog.png" alt="The plugin catalog in the plugin manager"></a><br>
      <b><a href="docs/features/plugins.md">Extend with plugins</a></b><br>
      <sub>Install plugins from a catalog, in Rhai or Python, that add file formats, script verbs, column actions, chart presets and themes, reloaded without restarting.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/run-logs.md"><img src="docs/screenshots/features/45-run-metrics.png" alt="Run metrics with duration and memory per step"></a><br>
      <b><a href="docs/features/run-logs.md">Measure every run</a></b><br>
      <sub>Logs and run metrics with the duration, memory, CPU, rows and cache of every step, charted with SeraPlot.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/updates.md"><img src="docs/screenshots/features/43-updates-ready.png" alt="An update downloaded and ready to install"></a><br>
      <b><a href="docs/features/updates.md">Stay up to date</a></b><br>
      <sub>Updates checked at startup from the releases, downloaded in the background and installed on restart.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/appearance.md"><img src="docs/screenshots/features/34-appearance-shell.png" alt="The workspace with a background picture behind the panels and a chart drawn on the app's colors"></a><br>
      <b><a href="docs/features/appearance.md">Make it yours</a></b><br>
      <sub>Presets, accents, surface colors, background pictures and GIFs, fonts and shared app themes, in a <a href="docs/features/workspace.md">movable workspace</a> in English or French.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/shortcuts.md"><img src="docs/screenshots/features/38-keyboard.png" alt="The whole app driven from the keyboard"></a><br>
      <b><a href="docs/features/shortcuts.md">Keyboard first</a></b><br>
      <sub>Rebindable shortcuts for every command, a command palette, and the whole app usable from the keyboard and readable by screen readers.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/activity-journal.md"><img src="docs/screenshots/features/08-tabs-activity.png" alt="The activity journal beside the open tabs"></a><br>
      <b><a href="docs/features/activity-journal.md">Know who did what</a></b><br>
      <sub>An activity journal of every change in the project, with who made it and when, kept on your computer.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/scheduled-runs.md"><img src="docs/screenshots/features/84-schedules.png" alt="The Scheduled runs window with a weekday project refresh, its next runs, its run history and a SeraPlot chart of durations"></a><br>
      <b><a href="docs/features/scheduled-runs.md">Scheduled and headless runs</a></b><br>
      <sub>Projects, pipelines, notebooks and reports refreshed on a schedule or from the command line, with missed runs caught up at start, desktop and webhook notices, and every run kept with its log.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/chart-catalog.md"><img src="docs/screenshots/features/48-catalog-2d.png" alt="The chart catalog with every 2D chart family and the bar variants pictured by SeraPlot"></a><br>
      <b><a href="docs/features/chart-catalog.md">Browse every chart</a></b><br>
      <sub>Every chart family and variant of the installed SeraPlot, in 2D, 3D and on maps, pictured by SeraPlot itself with its name underneath.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/geojson.md"><img src="docs/screenshots/features/53-geojson.png" alt="A GeoJSON file of cities placed on a choropleth and sized by population"></a><br>
      <b><a href="docs/features/geojson.md">Map your GeoJSON</a></b><br>
      <sub>Points at their own coordinates and polygons with their own outlines, coloured or sized by a value, on maps drawn by SeraPlot in the app's colors.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/charts.md#compare-periods-running-totals-and-ranks"><img src="docs/screenshots/features/54-chart-calculations.png" alt="Monthly sales as the percent change from the same month last year"></a><br>
      <b><a href="docs/features/charts.md#compare-periods-running-totals-and-ranks">Compare periods</a></b><br>
      <sub>Change from last month or last year, rolling means, running totals, ranks and Pareto shares on any chart, or as a calculated column per region and channel.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/combining-data.md"><img src="docs/screenshots/features/56-combine.png" alt="Daily sales joined with a regions table, with matched, unmatched and repeated keys counted before applying"></a><br>
      <b><a href="docs/features/combining-data.md">Combine sources</a></b><br>
      <sub>Left, inner, right, full, anti and semi joins with every unmatched row and repeated key counted before you apply, and a folder of monthly exports appended into one table.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/chart-craft.md"><img src="docs/screenshots/features/79-chart-craft.png" alt="The craft panel open on the title of a bar chart"></a><br>
      <b><a href="docs/features/chart-craft.md">Craft the chart</a></b><br>
      <sub>Click a title, an axis, the legend or a bar and change its text, color, size or place right on the chart. Every change is a SeraPlot chart method that reaches the code, with undo and reset.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/canvas.md"><img src="docs/screenshots/features/81-canvas.png" alt="A dataset linked to its script step, its process and two SeraPlot charts on the canvas, with a note"></a><br>
      <b><a href="docs/features/canvas.md">Think on a canvas</a></b><br>
      <sub>Datasets, steps, processes, charts, notebook cells and notes as cards on an infinite canvas, linked by where their data comes from and updated live.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/dashboards.md#add-kpi-text-and-table-tiles"><img src="docs/screenshots/features/59-dashboard-tiles.png" alt="A sales dashboard with KPI tiles comparing the last month with the one before, a note, a table tile and charts"></a><br>
      <b><a href="docs/features/dashboards.md#add-kpi-text-and-table-tiles">KPI and table tiles</a></b><br>
      <sub>KPI tiles with the change from the last period and a SeraPlot sparkline, text and table tiles, one filter bar for every tile, and Refresh all.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/dashboards.md#export-the-dashboard"><img src="docs/screenshots/features/86-dashboard-pdf.png" alt="A sales dashboard exported as a PDF page with the data date and the active filters in the footer"></a><br>
      <b><a href="docs/features/dashboards.md#export-the-dashboard">Export the dashboard</a></b><br>
      <sub>A PDF with a page per screen of tiles, a PNG or one interactive HTML page of SeraPlot charts, dated by its data, also from <code>sera-desktop refresh</code>.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/publishing.md"><img src="docs/screenshots/features/92-publish.png" alt="The Publish dialog with two chart tabs as a site folder, the size drawn by SeraPlot against the budget, and embed snippets"></a><br>
      <b><a href="docs/features/publishing.md">Publish and embed</a></b><br>
      <sub>Charts as one offline HTML file or a site folder that stays SeraPlot-interactive, with a size budget, refresh from a URL and snippets for pages, READMEs and notebooks.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/grid-and-profiles.md#colour-cells-with-conditional-formats"><img src="docs/screenshots/features/62-conditional-formatting.png" alt="The grid with data bars on revenue, a colour scale on orders and the Partner channel highlighted"></a><br>
      <b><a href="docs/features/grid-and-profiles.md#colour-cells-with-conditional-formats">Colour the grid</a></b><br>
      <sub>Colour scales, data bars, thresholds, top rows and text rules in the theme's colors, worked out in Rust over the whole column and saved with the file.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/formulas.md"><img src="docs/screenshots/features/80-formula-editor.png" alt="The formula editor previewing revenue - cost on the first rows with the function reference beside it"></a><br>
      <b><a href="docs/features/formulas.md">Formula columns</a></b><br>
      <sub>Spreadsheet-style formulas with completion, a live preview and 52 documented functions for numbers, text, dates and logic, exported as pandas, Polars and SQL.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/cleaning.md"><img src="docs/screenshots/features/82-cleaning.png" alt="The Clean dialog parsing French amounts, with the number of cells that change and examples before and after"></a><br>
      <b><a href="docs/features/cleaning.md">Clean without code</a></b><br>
      <sub>Locale-aware numbers, any date format, splits, clusters of similar spellings, lookups, fill down, outliers and unpivot, each step showing what it changes and exported as pandas or Polars.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/insights.md"><img src="docs/screenshots/features/80-insights.png" alt="The Insights view with ranked findings, each with a SeraPlot chart"></a><br>
      <b><a href="docs/features/insights.md">Find what stands out</a></b><br>
      <sub>Outliers, trends, seasons, breaks, correlations and driving segments ranked as soon as a file opens, each with its test, its numbers and a SeraPlot chart that proves it.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/pivot.md"><img src="docs/screenshots/features/84-pivot.png" alt="A pivot of daily sales by region and year against channels with subtotals and heat colouring"></a><br>
      <b><a href="docs/features/pivot.md">Pivot your data</a></b><br>
      <sub>Rows, columns, values and filters by drag and drop, exact subtotals, shares and changes, heat colouring and a double-click to the rows behind a cell.</sub>
    </td>
    <td valign="top">
      <a href="docs/features/data-contracts.md"><img src="docs/screenshots/features/82-contract.png" alt="A data contract in the Inspector with a failing range rule, its rows and the history of checks"></a><br>
      <b><a href="docs/features/data-contracts.md">Hold data to a contract</a></b><br>
      <sub>Types, ranges, nulls, unique keys, allowed values, freshness and row rules checked on every open and refresh, with the failing rows one click away.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <a href="docs/features/model-lab.md"><img src="docs/screenshots/features/84-model-lab.png" alt="The Model lab with a leaderboard of five models, feature importance, residuals and partial dependence drawn by SeraPlot"></a><br>
      <b><a href="docs/features/model-lab.md">Train a first model</a></b><br>
      <sub>Pick a target and five baseline models train in the background with seeded, time-aware cross-validation, ranked and explained with SeraPlot, then exported as a scikit-learn pipeline.</sub>
    </td>
  </tr>
</table>

The **[feature guide](docs/FEATURES.md)** has a page for each area.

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
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> | Pin the chart to the dashboard |
| <kbd>Ctrl</kbd> <kbd>T</kbd> | New tab on the current dataset |
| <kbd>Ctrl</kbd> <kbd>W</kbd> | Close the tab |
| <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>PageUp</kbd> | Next / previous tab |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> | Command palette, including *Reset layout* |

On macOS use <kbd>⌘</kbd> instead of <kbd>Ctrl</kbd>. Every shortcut can be changed or removed in **View › Keyboard shortcuts…**; a key already taken is refused with the name of the command that owns it, and the menus follow at once. The [full list](docs/features/shortcuts.md) covers notebooks, scripts and 3D charts too.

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

`sera-desktop help` lists the other verbs (`describe`, `stats`, `bench`, `refresh`, `formats`, `commands`, `engine`). `bench` times parsing, profiling and chart shaping on your own file, and `refresh sales.sera --export report.pdf` reads every source of a project again and exports its [dashboard](docs/features/dashboards.md#refresh-and-export-from-the-command-line).

## How it is built

A Rust core holds each table in columns — numbers as contiguous `f64`, text as dictionary codes, nulls as one bit per row — and computes statistics with AVX or NEON kernels picked at startup. Charts are shaped in Rust — grouped across threads, reduced with LTTB, cached — so only a few thousand values ever reach the Tauri 2 window, where the SeraPlot WebAssembly engine draws them. Readers, chart families, commands, IPC endpoints, panels and toolbar items are all registries: adding one is a single declaration next to its code.

Details are in [ARCHITECTURE.md](ARCHITECTURE.md).

## Contributing

`main` is protected: work on a branch and open a pull request; CI lints the Rust and the UI and runs the tests on Windows, macOS and Linux. Issues labelled [`good first issue`](https://github.com/SeraWorkspace/sera-desktop/issues?q=is%3Aopen+label%3A%22good+first+issue%22) are a good place to start. See [CONTRIBUTING.md](CONTRIBUTING.md).
