# Sera Desktop feature guide

One page per feature area, each with what you can do, how to do it, screenshots of the real app and its shortcuts. Shortcuts are written for Windows and Linux; on macOS, <kbd>Ctrl</kbd> is <kbd>Cmd</kbd>. Every action is also in the command palette (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) and the native menus.

## Bring data in

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/01-welcome.png" width="160" alt=""> | [Opening data](features/opening-data.md) | CSV, JSON, GeoJSON, Parquet, Arrow, Excel, SQLite, database servers, URLs, the clipboard and live streams, with everything detected for you |
| <img src="screenshots/features/02-grid-profiles.png" width="160" alt=""> | [Grid and column profiles](features/grid-and-profiles.md) | Every row in a virtualized grid, sorting, search, column types and a profile per column |
| <img src="screenshots/features/31-explorer.png" width="160" alt=""> | [Data Explorer](features/data-explorer.md) | Missing values, duplicates, correlations, a column menu with statistics, outliers and code, and exporting the cleaned rows |

## Clean and reshape

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/03-processes.png" width="160" alt=""> | [Processes](features/processes.md) | Filter rows and columns without touching the file, with undo |
| <img src="screenshots/features/16-scripts.png" width="160" alt=""> | [Scripts and pipelines](features/scripts.md) | Sandboxed scripts to rename, group, pivot, join and save, rerun when the file changes with unchanged steps cached, kept as `.rhai` files |
| <img src="screenshots/features/18-plugins.png" width="160" alt=""> | [Plugins](features/plugins.md) | Browse the community catalog, install, update and remove plugins without restarting, and write your own in Rhai or Python with the developer kit; file formats, script verbs, output formats, commands, column actions, notebook snippets, chart presets and themes, with permissions and settings |
| <img src="screenshots/features/43-data-diff.png" width="160" alt=""> | [Versions and data diff](features/versions-and-diff.md) | Save versions of a dataset, restore them, and compare any two: rows, values, types and distributions |
| <img src="screenshots/features/46-runs.png" width="160" alt=""> | [Reproducible runs](features/reproducibility.md) | Record the data, steps and versions behind a table, replay them later and see what changed |

## Visualize

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/04-chart-builder.png" width="160" alt=""> | [Charts](features/charts.md) | Every chart, variant, parameter and chart method of the SeraPlot installed with your Python, suggested charts, drag-and-drop roles, color and group by, zoom, select and annotate, and millions of points |
| <img src="screenshots/features/05-chart-3d.png" width="160" alt=""> | [3D charts](features/3d-charts.md) | A real 3D twin of every type, with camera controls |
| <img src="screenshots/features/31-theme-studio.png" width="160" alt=""> | [Themes and brand kits](features/themes-and-brand-kits.md) | A theme studio with live preview, saved and shared themes, and brand kits with a logo |
| <img src="screenshots/features/32-dashboard.png" width="160" alt=""> | [Dashboards](features/dashboards.md) | Pin charts to a snapping grid and link them with highlight and filter |
| <img src="screenshots/features/37-presentation.png" width="160" alt=""> | [Presentation](features/presentation.md) | Present every chart and the dashboard full screen, slide by slide |
| <img src="screenshots/features/07-export.png" width="160" alt=""> | [Export and copy](features/export.md) | PNG, SVG, PDF, HTML, GIF, MP4, code in five languages, and Python code opened back as a chart |

## Code with Python

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/21-notebook.png" width="160" alt=""> | [Notebooks](features/notebooks.md) | Jupyter notebooks with smart re-runs, a variable inspector, interactive tables, chart export, run history, a memory profiler and HTML or PDF reports |
| <img src="screenshots/features/19-python.png" width="160" alt=""> | [Python](features/python.md) | Run your own Python or a `.py` file on the open table and see its SeraPlot charts |
| <img src="screenshots/features/37-pipeline-flow.png" width="160" alt=""> | [Pipeline visualizer and data debugger](features/pipelines.md) | Every pandas, Polars or NumPy operation of a script or notebook as a live block graph, with the data, time and memory of each, pauses, partial runs and a debugger that finds lost rows and bad values |

## Organize and collaborate

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/17-windows.png" width="160" alt=""> | [Tabs and windows](features/tabs-and-windows.md) | Several views of one dataset, charts on a second screen, two projects at once |
| <img src="screenshots/features/14-recovery.png" width="160" alt=""> | [Projects and recovery](features/projects-and-recovery.md) | `.sera` projects, autosave and crash recovery, private crash reports |
| <img src="screenshots/features/13-live-host.png" width="160" alt=""> | [Live sessions](features/live-sessions.md) | Work on the same data and notebooks with others on your network, like Live Share |
| <img src="screenshots/features/42-updates.png" width="160" alt=""> | [Updates](features/updates.md) | New versions checked at startup, downloaded in the background, verified and installed on restart |
| <img src="screenshots/features/08-tabs-activity.png" width="160" alt=""> | [Activity journal](features/activity-journal.md) | Who did what and when, filtered and exported |
| <img src="screenshots/features/44-run-logs.png" width="160" alt=""> | [Logs and run metrics](features/run-logs.md) | Every run with its duration, CPU, memory, rows, bytes, cache and errors, grouped by run, charted with SeraPlot and exported |

## Make it yours

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/15-dark-theme.png" width="160" alt=""> | [Workspace](features/workspace.md) | Movable panels, light and dark themes, background images, fonts and app themes, English or French, the command palette and the menus |
| <img src="screenshots/features/34-appearance-shell.png" width="160" alt=""> | [Appearance](features/appearance.md) | Presets, accent, surface colors, density, fonts, a background picture or GIF, a contrast check and shared app themes |
| <img src="screenshots/features/12-shortcuts.png" width="160" alt=""> | [Keyboard shortcuts](features/shortcuts.md) | Every default shortcut, how to rebind them, and using the whole app from the keyboard or a screen reader |

## Writing a feature page

Each feature area has one page in [`docs/features/`](features). A new feature goes into the page of its area, or gets a new page listed above when it is a new area. Pages follow the same outline:

1. A breadcrumb back to this guide, then one or two sentences on what the feature is for.
2. A screenshot of the real app.
3. **What you can do**: a short list of outcomes.
4. **How to**: steps and details, with more screenshots where they help.
5. **Shortcuts**, then **See also** links to related pages.

The screenshots are taken from the real app by a script, so they can all be refreshed at once:

```sh
cargo build --release -p sera-desktop-studio
python scripts/screenshots.py
```

The script needs Python with `playwright` and `pillow`. It starts the release build in US English with a throwaway settings folder (`SERA_DESKTOP_CONFIG`), drives it through the WebView2 debugging port, and writes `docs/screenshots/features/*.png` at 1440 pixels wide. It runs on Windows, where the window is drawn by WebView2; the first and second arguments override the binary and the output folder. Three screenshots are taken by hand: the two live notebook ones, which need a second app as the guest, and the first page of a PDF report.

The animated GIFs at the top of the pages come from a second script, `python scripts/gifs.py`, which plays a short storyboard per feature in the same throwaway setup, records it through the debugging port's screencast at 12 frames a second with a visible pointer, and writes `docs/gifs/*.gif`. Extra arguments pick the storyboards to record, for example `python scripts/gifs.py target/release/sera-studio.exe docs/gifs charts notebooks`.

The Python, notebook, memory profiler, plugin and update screenshots need no setup of their own: the script writes two sample notebooks, two virtual environments, two plugins and a release list with a dummy installer into its throwaway folder, points the app's temporary folder and update source (`SERA_DESKTOP_RELEASES`) there, and puts only that folder's Python on the app's `PATH`. The Python running the script must have `seraplot` and `pandas` installed, since the virtual environment borrows its packages. `SERA_SCREENSHOTS_PORT` changes the debugging port (9333 by default) and `SERA_SCREENSHOTS_ROOT` the parent of the throwaway folder; point it outside your home folder so that no personal path shows in the kernel dialog.
