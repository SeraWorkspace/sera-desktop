# Logs and run metrics

[Feature guide](../FEATURES.md) › Logs and run metrics

Every action that does work is logged with what it cost: imports, explorer queries, chart shaping, scripts, notebook cells, kernel events, pipeline changes, exports, live-session events and the cache. Steps that belong to the same run share a run number, so you can follow one run end to end.

![The Logs window grouped by run, a step's details, then the duration and slowest steps charts](../gifs/run-logs.gif)

![The Logs window grouped by run, with the duration, CPU time, peak memory, rows and cache lookups of each step](../screenshots/features/44-run-logs.png)

## What is measured

| Metric | Meaning |
| --- | --- |
| Start, end and duration | Wall-clock time of the step |
| CPU time | Processor time the app spent on it |
| Memory, peak memory and memory change | Resident memory after the step, the highest point sampled during it and the difference with its start |
| Rows and columns in and out | The size of the table before and after |
| Read and written | Bytes read from or written to disk |
| Cache hits and misses | Lookups served by the cache, or computed |
| Level, source and run | `trace`, `debug`, `info`, `warn` or `error`, where it came from, and the run it belongs to |
| Error and chain | The message of a failed step and the steps it was running inside |

## What you can do

- Follow new entries live while you work.
- Filter by lowest level, source, run and text in the action, detail or error.
- Group the entries by run, open a step to see all its metrics, and keep only one run.
- Jump from a step to the notebook cell, script or processes it came from.
- See the **Metrics** tab, drawn with SeraPlot: duration over time, peak memory per step, the slowest steps, the error rate, the cache hit ratio and the time spent per source.
- Export the filtered entries as JSON Lines or CSV.
- Choose the lowest level recorded, or clear the log.

![The Metrics tab with the slowest steps drawn as a SeraPlot bar chart](../screenshots/features/45-run-metrics.png)

## How to

Open *View › Logs and run metrics…* or press <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd>. Click a row to see every metric of the step, click a run header to keep only that run, and use the arrow at the end of a row to go to its source.

The log is also written as JSON Lines to `logs/runs.jsonl` in the config folder. When the file reaches 5 MiB it is rotated to `runs.1.jsonl`, and the three most recent files are kept. Set the `SERA_DESKTOP_LOG_LEVEL` environment variable to choose the level recorded from the start.

From the command line, `--log-level <level>` prints the entries of that level and up as JSON Lines on the error output, and `--log-jsonl <file>` writes them to a file:

```sh
sera-desktop --log-level debug --log-jsonl run.jsonl describe sales.csv
```

## For developers

The log lives in `crates/core/src/activity`. A step is a `Span` opened with `activity::span(source, action)` or wrapped with `activity::measure`, and nested spans join the run of the span around them. Metrics come from `Collector` entries and entries go to `Sink` entries, both registered with `inventory::submit!`, so a crate or plugin can add its own measure or destination. The studio logs an endpoint by registering a `Logged` entry that names its source, level and the facts to read from its arguments and result.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Logs and run metrics | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd> |

## See also

- [Activity journal](activity-journal.md)
- [Notebooks](notebooks.md)
- [Scripts and pipelines](scripts.md)
