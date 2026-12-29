# Sera Desktop feature guide

One page per feature area, each with what you can do, how to do it, screenshots of the real app and its shortcuts. Shortcuts are written for Windows and Linux; on macOS, <kbd>Ctrl</kbd> is <kbd>Cmd</kbd>. Every action is also in the command palette (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) and the native menus.

## Bring data in

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/01-welcome.png" width="160" alt=""> | [Opening data](features/opening-data.md) | CSV, JSON, GeoJSON, Parquet, Arrow, Excel, SQLite, database servers, URLs, the clipboard and live streams, with everything detected for you |
| <img src="screenshots/features/02-grid-profiles.png" width="160" alt=""> | [Grid and column profiles](features/grid-and-profiles.md) | Every row in a virtualized grid, sorting, search, conditional formats, cells copied for Excel, column types and a profile per column |
| <img src="screenshots/features/31-explorer.png" width="160" alt=""> | [Data Explorer](features/data-explorer.md) | Missing values, duplicates, correlations, a column menu with statistics, outliers and code, and exporting the cleaned rows, also to Excel |
| <img src="screenshots/features/80-insights.png" width="160" alt=""> | [Insights](features/insights.md) | Notable facts ranked as soon as a dataset opens: outliers, trends, breaks, seasons, correlations, concentration, driving segments, missing patterns and duplicates, each with its test and a SeraPlot chart to open, pin or send to a notebook |
| <img src="screenshots/features/84-analysis-templates.png" width="160" alt=""> | [Analysis templates](features/analysis-templates.md) | Cohort retention, funnels, RFM segments, ABC / Pareto classes and lifetime and churn from columns mapped to roles, each giving a live dataset, a SeraPlot chart and the pandas code that gives the same table |

## Clean and reshape

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/03-processes.png" width="160" alt=""> | [Processes](features/processes.md) | Filter rows and columns without touching the file, relative date periods such as the last 7 days or year to date, calculated columns such as running totals and rolling means per group, with undo |
| <img src="screenshots/features/82-cleaning.png" width="160" alt=""> | [Cleaning steps](features/cleaning.md) | Parse French or English numbers and any date format, split, cluster similar spellings, map values from a lookup table, normalize text, fill down, cap or remove outliers and unpivot, each step showing what it changed before you apply it |
| <img src="screenshots/features/80-formula-editor.png" width="160" alt=""> | [Formula columns](features/formulas.md) | New columns from spreadsheet-style formulas with completion and a live preview: arithmetic, if and case, empty cells, date parts and differences, text and regular expressions, 52 documented functions, exported as pandas, Polars and SQL |
| <img src="screenshots/features/56-combine.png" width="160" alt=""> | [Combining data](features/combining-data.md) | Join two datasets left, inner, right, full, anti or semi on one or several keys, with matched, unmatched and repeated keys counted before applying, and a folder of monthly exports appended into one table |
| <img src="screenshots/features/16-scripts.png" width="160" alt=""> | [Scripts and pipelines](features/scripts.md) | Sandboxed scripts to rename, group, pivot, join and save, rerun when the file changes with unchanged steps cached, kept as `.rhai` files |
| <img src="screenshots/features/18-plugins.png" width="160" alt=""> | [Plugins](features/plugins.md) | Browse the community catalog, install, update and remove plugins without restarting, and write your own in Rhai or Python with the developer kit; file formats, script verbs, output formats, commands, column actions, notebook snippets, chart presets and themes, with permissions and settings |
| <img src="screenshots/features/86-reconcile.png" width="160" alt=""> | [Reconcile two sources](features/reconcile.md) | Totals of two systems side by side, keys missing on each side and values that differ beyond a tolerance, exported to Excel |
| <img src="screenshots/features/43-data-diff.png" width="160" alt=""> | [Versions and data diff](features/versions-and-diff.md) | Save versions of a dataset, restore them, and compare any two: rows, values, types and distributions |
| <img src="screenshots/features/46-runs.png" width="160" alt=""> | [Reproducible runs](features/reproducibility.md) | Record the data, steps and versions behind a table, replay them later and see what changed |
| <img src="screenshots/features/82-contract.png" width="160" alt=""> | [Data contracts and monitors](features/data-contracts.md) | Expected types, ranges, nulls, unique keys, allowed values, freshness, row counts and row expressions, suggested from the data, checked on every open and refresh, with the failing rows one click away and a SeraPlot history of checks |

## Visualize

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/04-chart-builder.png" width="160" alt=""> | [Charts](features/charts.md) | Every chart, variant, parameter and chart method of the SeraPlot installed with your Python, in a gallery pictured by SeraPlot, suggested charts, drag-and-drop roles, aggregates from sum to median and percentiles, dates grouped by calendar period, change from last period or last year, rolling means, running totals, ranks and Pareto shares, color and group by, zoom, select and annotate, and millions of points |
| <img src="screenshots/features/48-catalog-2d.png" width="160" alt=""> | [Chart catalog](features/chart-catalog.md) | Every chart family and variant of the installed SeraPlot, in 2D, 3D and on maps, pictured by SeraPlot itself, searchable and cached
| <img src="screenshots/features/53-geojson.png" width="160" alt=""> | [GeoJSON and maps](features/geojson.md) | Points at their own coordinates, polygons with their own outlines coloured by a value, SeraPlot's regions matched by name or code, on land drawn in the app's colors |
| <img src="screenshots/features/79-chart-craft.png" width="160" alt=""> | [Chart craft](features/chart-craft.md) | Select a title, an axis, the legend, a mark or a note on the chart and change its text, color, size or position in place, each change a SeraPlot chart method that reaches the code, with undo and reset |
| <img src="screenshots/features/05-chart-3d.png" width="160" alt=""> | [3D charts](features/3d-charts.md) | A real 3D twin of every type, with camera controls |
| <img src="screenshots/features/31-theme-studio.png" width="160" alt=""> | [Themes and brand kits](features/themes-and-brand-kits.md) | A theme studio with live preview, saved and shared themes, and brand kits with a logo |
| <img src="screenshots/features/84-pivot.png" width="160" alt=""> | [Pivot mode](features/pivot.md) | Drag fields onto rows, columns, values and filters, each value with its own aggregation, dates grouped by month or quarter, subtotals and grand totals, shares and differences, heat colouring, a double-click to the rows behind a cell, and the pivot charted, exported to Excel or copied as pandas |
| <img src="screenshots/features/32-dashboard.png" width="160" alt=""> | [Dashboards](features/dashboards.md) | Pin charts and add KPI, text and table tiles to a snapping grid, filter every tile at once, refresh all sources and link the charts with highlight and filter |
| <img src="screenshots/features/86-dashboard-pdf.png" width="160" alt=""> | [Dashboard export](features/dashboards.md#export-the-dashboard) | The dashboard as a PDF with a page per screen of tiles, a PNG or one interactive HTML page of SeraPlot charts, dated by its data and its filters, also from `sera-desktop refresh project.sera --export report.pdf` |
| <img src="screenshots/features/81-canvas.png" width="160" alt=""> | [Canvas](features/canvas.md) | Datasets, script steps, processes, SeraPlot charts, notebook cells and notes as cards on an infinite canvas, linked by their real lineage, live, saved with the project and fluid with hundreds of cards |
| <img src="screenshots/features/37-presentation.png" width="160" alt=""> | [Presentation](features/presentation.md) | Present every chart and the dashboard full screen, slide by slide |
| <img src="screenshots/features/07-export.png" width="160" alt=""> | [Export and copy](features/export.md) | PNG, SVG, PDF, HTML, GIF, MP4, code in five languages, and Python code opened back as a chart |
| <img src="screenshots/features/92-publish.png" width="160" alt=""> | [Publish and embed](features/publishing.md) | Charts, chart tabs or dashboard charts as one offline HTML file or a site folder, SeraPlot-interactive, with a size budget, refresh from a URL and HTML, Markdown and notebook embed snippets |

## Code with Python

| | Page | What it covers |
| --- | --- | --- |
| <img src="screenshots/features/21-notebook.png" width="160" alt=""> | [Notebooks](features/notebooks.md) | Jupyter notebooks that share data with the app both ways, with smart re-runs, a variable inspector, interactive tables, chart export, run history, a memory profiler and HTML or PDF reports |
| <img src="screenshots/features/19-python.png" width="160" alt=""> | [Python](features/python.md) | Run your own Python or a `.py` file on the open table, see its SeraPlot charts, and bring a `result` DataFrame back as a dataset |
| <img src="screenshots/features/37-pipeline-flow.png" width="160" alt=""> | [Pipeline visualizer and data debugger](features/pipelines.md) | Every pandas, Polars or NumPy operation of a script or notebook as a live block graph, with the data, time and memory of each, pauses, partial runs and a debugger that finds lost rows and bad values |
| <img src="screenshots/features/84-model-lab.png" width="160" alt=""> | [Model lab](features/model-lab.md) | Baseline models trained in the background with seeded, time-aware cross-validation, a leaderboard, feature importance, residuals and partial dependence drawn by SeraPlot, and any model exported as a scikit-learn pipeline |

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
| <img src="screenshots/features/52-languages.png" width="160" alt=""> | [Languages](features/languages.md) | The whole app in English or French, switched at once without a restart, with your data left as it is |
| <img src="screenshots/features/12-shortcuts.png" width="160" alt=""> | [Keyboard shortcuts](features/shortcuts.md) | Every default shortcut, how to rebind them, and using the whole app from the keyboard or a screen reader |

## Writing a feature page

Each feature area has one page in [`docs/features/`](features). A new feature goes into the page of its area, or gets a new page listed above when it is a new area. Pages follow the same outline:

1. A breadcrumb back to this guide, then one or two sentences on what the feature is for.
2. A screenshot of the real app.
3. **What you can do**: a short list of outcomes.
4. **How to**: steps and details, with more screenshots where they help.
5. **Shortcuts**, then **See also** links to related pages.

Screenshots and GIFs are taken from the real app at 1440 pixels wide, in US English, with a throwaway settings folder.
