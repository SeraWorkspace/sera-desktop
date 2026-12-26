# Architecture

```
sera-desktop
├── crates/core                 sera-desktop-core — everything that does not need a window
│   ├── store/                  columnar data model
│   │   ├── validity.rs         null bitmap, 1 bit per row
│   │   ├── dictionary.rs       string interning, each distinct value stored once
│   │   ├── column.rs           typed columns (f64 / dictionary codes) and the promoting builder
│   │   └── table.rs            named columns, row views, memory footprint
│   ├── pool.rs                 work-stealing thread pool (rayon): map, masks and splits shared by every parallel stage
│   ├── kernel/                 compute kernels picked at runtime from a registry
│   │   ├── parse.rs            SWAR number parsing, eight digits per step, exact up to 15 significant digits
│   │   ├── scalar.rs           portable fallback
│   │   ├── avx.rs              x86_64 AVX, 4 lanes × 2 accumulators
│   │   ├── neon.rs             aarch64 NEON
│   │   └── stats.rs            count / min / max / sum / mean, histograms binned by the kernel
│   ├── cache/                  stable FNV-1a fingerprints and a byte-budgeted LRU
│   ├── source/                 reader registry, delimiter sniffing, mmap ≥ 1 MiB, memchr scanner, quote-safe parallel chunks, Parquet and Arrow IPC batches
│   ├── session/                open datasets keyed by (path, size, mtime), served from the cache
│   ├── profile/                per-column kind, nulls, stats, histogram and top categories
│   ├── process/                operator and action registries, row/column masks, parallel conditions, filtered views
│   ├── script/                 sandboxed Rhai pipelines: the Table type, the verb registry, output requests, faults with lines
│   ├── sink/                   table writers registry: csv, tsv, json, jsonl
│   ├── plugin/                 Rhai plugins installed at runtime into the source, sink, command and script verb lookups
│   ├── shape/                  chart shapers: parallel group-by, LTTB series, strided points, sampled distributions
│   ├── chart/                  chart family registry, role binding, suggestions
│   └── command/                command registry and catalog
├── crates/app                  sera-desktop — the command-line executable
│   └── cli/                    verb registry (describe, stats, suggest, bench, formats, commands, engine)
├── crates/studio               sera-studio — the Tauri 2 window
│   ├── ipc/                    endpoint registry behind one `call` command
│   │   └── endpoints/          datasets, table, charts, processes, scripts, samples, settings, export, menu, project, recovery, journal, live, app
│   ├── journal/                append-only activity journal: actors, activity kinds, traces declared next to endpoints
│   ├── database/               `.seradb` connection files as a source: driver registry (PostgreSQL, MySQL, SQL Server), rows streamed into column builders, passwords in the OS keychain
│   ├── live/                   hosted sessions: std-only HTTP server and client, routes, roles and endpoint grants, join tokens
│   ├── menu.rs                 native menus generated from the command registry, synced enabled state
│   ├── project.rs              the versioned `.sera` project format, its relative paths and its tabs
│   ├── recovery.rs             autosave snapshot and the running marker that detects an unclean exit
│   ├── shapes.rs               byte-budgeted cache of shaped chart data
│   ├── images/                 files kept on disk: imported theme pictures and the drawn tiles of the chart gallery
│   ├── samples/                bundled sample datasets, registered like everything else
│   └── settings.rs             settings.json in the OS config directory, written atomically
└── ui                          the studio front end, plain ES modules with no build step
    ├── js/core/                registry, bus, store, ipc client
    ├── js/process/             process forms (condition, columns, rows) and row ranges
    ├── js/engine/              SeraPlot wasm loader, chart families, aggregation, image capture and exporters
    ├── js/layout/              docks, movable panels, reorderable toolbar, splitters, preferences
    ├── js/views/               view classes: grid, chart, inspector, tabs, activity, welcome, palette, status
    └── js/commands/            command registry bound to the Rust command catalog
```

## Data path

```
file ──► Bytes::load ──► Source::read ──► chunks ──► TableBuilder × cores ──► append ──► Table
          mmap ≥ 1 MiB     registry by       quote-safe  one per thread          remaps       │
          read < 1 MiB     extension         ≥ 4 MiB     memchr scanner          dictionaries ▼
                                                     Session ─► Cache<Table> (LRU, byte budget)
                                                        │
                                   kernel::best() ◄─────┴────► chart::suggest
                                   AVX / NEON / scalar
```

- **Memory**: numbers are stored as contiguous `f64` slices, text as `u32` codes into a per-column dictionary, nulls as one bit per row. A 600 000-row, 3-column CSV takes 11.7 MiB in memory.
- **Speed**: aggregations run on contiguous slices through the best kernel the CPU supports, detected once at startup. Kernels are cross-checked against the scalar implementation in tests.
- **Reuse**: reopening an unchanged file is a cache hit; the fingerprint changes as soon as the file's size or modification time does. Tables parsed from files of 1 MiB or more are also written by `store::codec` to `cache::Disk` (`<fingerprint>.seratable` in the cache folder, 4 GiB, least recently used out), so the next launch maps the file back instead of parsing it.

## Principles

- **Registries, not switch statements.** Data sources, chart families and commands are declared with `inventory::submit!` next to their implementation. Menus, the command palette, file dialogs and the chart picker are all generated by iterating those registries, so adding a reader or a chart is one declaration.
- **The core never touches the UI.** `sera-desktop-core` is plain Rust with no window, no async runtime and no rendering. Everything in it is unit tested on every platform.
- **SeraPlot renders, the desktop orchestrates.** Charts are drawn by the same SeraPlot WebAssembly engine as the documentation playground and the VS Code extension, so a chart looks identical everywhere.

## Studio shell

The window is **Tauri 2**: the Rust backend owns the session and the cache, and the system webview hosts the studio UI and the SeraPlot WebAssembly engine. Installers stay small because no browser is bundled; the engine and the UI are embedded in a single executable.

```
┌──────────────── webview ────────────────┐            ┌────────── Rust backend ──────────┐
│ views ◄─ store ◄─ ipc client            │   call     │ Endpoint registry ─► Session     │
│                    │                    │ ─────────► │   datasets, table, charts, …     │
│ Family.kwargs ◄────┘                    │   shaped   │ shape::shape ─► Shapes (LRU)     │
│        │                                │ ◄───────── │                                  │
│ SeraPlot wasm ─► chart iframe           │            │ Settings ─► settings.json        │
└─────────────────────────────────────────┘            └──────────────────────────────────┘
```

- **One command.** `call(endpoint, args)` dispatches to an `Endpoint` found in an inventory registry; adding a backend feature is one function and one `inventory::submit!`.
- **Traced, not sprinkled.** An endpoint that changes something declares `Trace(endpoint, kind, source)` next to itself; `dispatch` appends the entry to the journal after the call succeeds, with the actor who made it. Actions that only live in the webview, such as editing the chart, are recorded through `journal.record`.
- **Only chart-sized data crosses.** `charts.shape` reduces columns in Rust before anything reaches the webview: at most 24 categories, 1 500 series points, 4 000 points or 50 000 distribution samples, whatever the file size. Results are cached by dataset fingerprint, shaper, bindings, aggregate and budget.
- **The grid never holds the table.** Rows are fetched in pages of 256 and only the visible ones are in the DOM.
- **Big data stays fast in charts.** Categories are grouped across threads from dictionary codes, series are reduced by a `Reducer` from a registry (largest-triangle-three-buckets or min/max buckets) inside a `Detail` window, so zooming re-reduces the visible range from the full data, and point clouds are strided.
- **A guest is a remote caller of the same registry.** Hosting binds a listener only after *Start hosting*. A guest's window keeps calling `call(endpoint, args)`; endpoints that declare a `Grant(endpoint, role)` are forwarded to the host, which checks the guest's secret and role and runs them through `dispatch_as` under the guest's name, so tracing and attribution are the same code path as local calls. Endpoints without a grant (settings, export, shortcuts) stay on the guest's machine, and the ones that would open the guest's own files are refused while joined. The shared view (active dataset, mode, chart), data changes and presence are versioned on the host and delivered by long polling; followers apply the newest view, editors publish theirs.

```
guest window ── call ──► Live::route ── Grant? ──► POST /call ──► host: secret + role ──► dispatch_as(guest)
                                   └─ no grant ──► local dispatch                           │
host window ◄── live.poll (long poll) ◄── seq: view · data · participants ◄─────────────────┘
```

- **Python runs outside, on purpose.** `python::Bridge` writes the current table as CSV, the script and a small runner to a fresh temporary folder, starts the chosen interpreter in the file's folder with output sent to files, polls it against a two-minute limit and kills it past that, then reads the charts the runner wrote (`show` or any variable with an `html` string) and removes the folder. `python.run` has no live grant, so only the host can run it.
- **Plugins extend the same registries.** `plugin::install` leaks each loaded plugin once at start and adds its readers, writers and commands next to the `inventory` entries, so `source::all`, `sink::all` and `command::all` need no special case; its functions are merged into every script run as verbs. A plugin is checked on load (manifest, syntax, every listed function with its arity) and failures are listed, never fatal.
- **Scripts are data, not programs with rights.** A pipeline step is a name, Rhai source and an on/off flag. `script::run` builds one engine per run with `eval` and modules disabled, no file or network functions, call-depth and string limits and a time budget checked every 4 096 operations; each verb registers itself from the `Verb` registry, which also feeds the editor's reference. `save` only records a request (plain file name, known extension); `scripts.set` and `scripts.run` write those requests into the pipeline's folder, refuse to overwrite the source and skip them for guests. Scripts run outside the session lock on a shared `Arc` of the source and are installed only if the source did not change meanwhile.

```
source ─► script::run(steps) ─► scripted ─► process::apply ─► table ─► grid · profiles · charts
              │ save("clean.csv")
              └─► outputs ─► studio writes ─► folder/clean.csv  (journaled)
```

- **Tabs are views, not copies.** A tab is a dataset id, a mode and a chart; switching tabs re-activates the dataset and swaps the chart, so ten tabs on one file still hold the table once. Projects store tabs by dataset index and remap them to the ids of the reopened session.
- **Everything is movable.** Panels can be dragged between the two docks, folded and resized; toolbar items can be reordered. The layout and the theme are saved to `settings.json` and restored on the next launch.

## Data flow

1. A file is opened; `Session::lookup` returns an open dataset or a cached table, otherwise a `Pending` read that runs outside the session lock through a `Watch`: readers report bytes read every 64 KiB, stop as soon as the watch is cancelled and keep only the first rows when it carries a row budget. `source::open` picks a reader from the registry by extension.
2. The reader produces a `Table`; column kinds are inferred.
3. `chart::suggest` binds columns to each family's roles and ranks the results.
4. Enabled scripts run in order over the source table, each on the previous result; the pipeline's result is what processes see. Save requests come back with the result and are written by the studio, never by the script.
5. Enabled processes run in order over the pipeline's table; the row masks of their conditions do not depend on each other, so they are evaluated together on the thread pool first: each one narrows or widens a row mask and a column mask, conditions on text columns are evaluated once per distinct value, and the kept rows are gathered into a compact view. The grid, the profiles and the shapers read that view; the source stays in the cache.
6. The chosen family asks `charts.shape` for its reduced series and calls the matching SeraPlot builder in the webview.

## Performance

`sera-desktop bench <file>` times every stage on your own data, best of three runs. On a 2 000 000-row, 7-column, 80 MiB CSV with 16 threads:

| Stage | Time | Output |
|---|---|---|
| parse | 150 ms | 562 MB/s |
| profile | 51 ms | 7 columns |
| category | 1.1 ms | 8 groups |
| series | 26 ms | 1 500 points |
| points | < 0.1 ms | 4 000 points |
| distribution | 0.3 ms | 50 000 values |

A repeated chart request is served from the shape cache in about 2 ms. The same command times every available kernel (`sum`, `min/max`, `histogram`) on the first dense numeric column: on 4 000 000 values AVX sums at 40 GB/s against 16 GB/s for the scalar fallback, finds the extremes at 31 against 15 GB/s and bins 25 % faster.

### Performance budget in CI

`crates/core/benches/engine.rs` is a Criterion suite over 100 000 generated rows, built from the registries so a new format, kernel, shaper, aggregate, action or operator is measured as soon as it is registered:

| Group | What it times |
|---|---|
| `parse` | every sink that has a matching source: the table is written in that format, then read back |
| `kernel` | `sum`, `min_max` and the 64-bin histogram for each kernel available on the machine |
| `bind` | every shaper that accepts the generated columns, the step between a binding and the series SeraPlot draws |
| `aggregate` | the category shaper under each aggregate, and the column profiles |
| `process` | each condition action with each operator, and a sort on each column |
| `calculate` | each calculation as a process step over rows (ordered by day, per region) and on a monthly series |

The `bench` job measures the base commit of the pull request (or the previous `main` on a push), then the change on the same runner, on one thread (`RAYON_NUM_THREADS=1`) so the scheduler of a shared runner does not blur the numbers. `scripts/budget.mjs` reads Criterion's comparison and flags a benchmark when the lower bound of its slowdown is above 25 %; the flagged ones run a second time, and the job fails only if they are still over, so noise does not fail a build but a real regression does. The table of every benchmark, its time and its change is written to the job summary. Run it locally with:

```bash
cargo bench -p sera-desktop-core --bench engine -- --save-baseline before
cargo bench -p sera-desktop-core --bench engine -- --baseline before
node scripts/budget.mjs target/criterion 0.25
```
