# Roadmap

Sera Desktop is a native studio for SeraPlot: open a dataset, build charts without writing code, style them, and export them anywhere — on Windows, macOS and Linux, fully offline.

Every item below is tracked as an issue. Epics carry the `epic` label; each task links back to its epic.

## Milestones

| Milestone | Goal |
|---|---|
| **M0 — Foundations** | The workspace builds and ships signed binaries on three platforms; the core model (tables, sources, charts, commands) is stable. |
| **M1 — MVP** | Open a CSV or Excel file, get chart suggestions, tweak a chart, export it to PNG/SVG/HTML, save a project. |
| **M2 — Beta** | Full chart catalog, 3D and maps, theme studio, dashboards, data transforms, live streams, code export, auto-update. |
| **M3 — 1.0** | Polished installers, accessibility, localization, plugins, performance on millions of rows, documentation. |

## 1. Application shell — M0/M1

- Window shell built on **Tauri 2** (Rust backend, system webview) so the SeraPlot WebAssembly renderer is reused as is.
- Native menus on every platform, generated from the command registry.
- Command palette (`Mod+Shift+P`) fed by the command registry.
- Keyboard shortcuts defined once in the registry, rebindable in settings.
- Light and dark themes following the operating system.
- Multi-window: one project per window, drag a chart out into its own window.
- Recent files and a welcome screen with sample datasets.
- Drag and drop files onto the window to open them.

## 2. Data import — M1/M2

- Delimited text (CSV, TSV, semicolon) — **done in core**.
- Automatic delimiter, encoding and header detection.
- Excel (`.xlsx`, `.xls`, `.ods`) with sheet picker.
- JSON and NDJSON, flattened into columns.
- Parquet and Arrow IPC.
- SQLite files, then PostgreSQL / MySQL / SQL Server connections.
- Paste a table from the clipboard.
- Open from URL (HTTP CSV/JSON).
- Large files: streamed reading with a row budget, never block the UI.

## 3. Data grid and transforms — M1/M2

- Virtualized data grid able to scroll millions of rows.
- Column type override (number, text, date, category).
- Sort, filter, search.
- Transform steps powered by SeraDFrame: filter, group by + aggregate, pivot, melt, join two sources, computed columns.
- Transform history shown as a reproducible pipeline.
- Undo and redo for every edit.

## 4. Chart builder — M1/M2

- Chart suggestions from column kinds — **done in core**.
- Family and variant picker covering the full SeraPlot catalog (400+ variants).
- Drag columns onto roles (x, y, labels, values, color, size, facet).
- Live preview rendered by the SeraPlot WebAssembly engine.
- Chainable methods exposed as a property panel (titles, axes, legends, annotations, reference lines).
- 3D charts with camera controls.
- Maps: region sets, projections, geo layers and GeoJSON import.
- Live data: SeraPlot Pulse streams from a file watcher, a socket or a serial port.

## 5. Styling — M2

- Theme studio: palette, fonts, sizes, gridlines, animation, locale.
- Reusable themes saved per user and per project.
- Brand kits: import colors and fonts once, apply everywhere.

## 6. Dashboards and layout — M2

- Canvas composition: arrange several charts on a page.
- Linked filters and cross-highlighting between charts.
- Presentation mode.

## 7. Export and share — M1/M2

- PNG and SVG at any resolution.
- PDF (single chart and full dashboard).
- Self-contained interactive HTML.
- GIF and MP4 for animated and Pulse charts.
- Copy chart as image to the clipboard.
- Code export: the same chart as Python, JavaScript, C#, C++ or Java SeraPlot code.

## 8. Projects — M1

- `.sera` project file: sources, transforms, charts, themes, layout.
- Relative data paths so projects travel between machines.
- Autosave and crash recovery.

## 9. Distribution — M0/M3

- CI on Linux, macOS and Windows — **done**.
- Tagged releases with binaries and checksums — **done**.
- Windows installer (MSI and winget), signed.
- macOS universal app (DMG), signed and notarized, Homebrew cask.
- Linux AppImage, `.deb`, `.rpm` and Flatpak.
- In-app auto-update from GitHub releases.

## 10. Quality — M3

- Accessibility: keyboard-only use, screen reader labels, high-contrast theme.
- Localization: English and French first, community translations after.
- Opt-in, anonymous usage telemetry with a visible switch.
- Crash reports, opt-in.
- Performance budget: open a 1 GB CSV and draw a million points interactively.

## 11. Extensibility — M3

- Plugin API: new data sources, transforms, commands and export targets registered the same way the core registers its own.
- Python bridge: run a script against the open table and display its SeraPlot output.
- SeraML panel: quick models (regression, clustering, forecasting) plotted next to the data.
