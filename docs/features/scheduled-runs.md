# Scheduled and headless runs

[Feature guide](../FEATURES.md) › Scheduled and headless runs

Refresh a project, one dataset's pipeline, a notebook or a notebook report on a schedule, without opening the app. Each run is kept with its status, log, duration, rows and result fingerprint, and the same run can be started from the command line with the same result.

![A weekday schedule is set up for a project, saved, run now and listed with its log and a SeraPlot chart of run durations](../gifs/scheduled-runs.gif)

![The Scheduled runs window with two schedules, the form, the next runs, the run history and the durations drawn by SeraPlot](../screenshots/features/84-schedules.png)

## What you can do

- Schedule four kinds of run:

  | Run | What it does |
  | --- | --- |
  | Refresh a whole project | Opens every data file of a `.sera` project, replays its scripts and processes, writes the pipeline outputs and, if asked, saves the result as CSV, JSON, Parquet or any format the app exports |
  | Run one dataset's pipeline | The same, for one dataset of the project |
  | Run a notebook | Runs every code cell of an `.ipynb` file with Python, in its folder |
  | Refresh a notebook report | Runs the notebook and saves its code and printed outputs as an HTML report beside it, or where you choose |

- Repeat every hour, every day, every weekday, every week, every month, or on any five-field cron line, read back in words with the next five runs.
- Run missed schedules when Sera Desktop starts, or skip them and keep a note of how many were missed.
- Get a desktop notification, call a webhook with the run as JSON, or both, always or only when a run fails.
- See each schedule's runs with their trigger (schedule, catch-up, run now, command line), duration, rows, fingerprint and log, and the run durations drawn with SeraPlot.
- Give a notebook or a report a time limit, one hour unless you change it.
- Run a schedule now, turn it off, or delete it.

![A custom cron line read back in words with its next runs](../screenshots/features/85-schedules-cron.png)

## How to

Open *View › Scheduled runs…*. Name the schedule, pick what to run and its file, and choose how often. A relative *Save result as* path is saved next to the file. Press **Save**; while Sera Desktop is open, due runs start on their own.

### Time limit

*Stop after* sets how many minutes a notebook or a report may run: 60 when it is empty, up to 7 days. At the limit the notebook and every program it started are stopped, and the run is listed as failed with the limit in its log and what the finished cells printed. A notebook gets no keyboard input, so a cell that calls `input()` fails at once instead of waiting.

Due notebooks and reports run side by side, so a long one never holds the other schedules back. Project and pipeline refreshes run one after another. A schedule that is still running when its next time comes is not started a second time.

The same runs work from the command line, with no window:

```sh
sera-desktop schedule list
sera-desktop schedule run morning-sales-refresh-19b6
sera-desktop schedule run q4-review.sera --export out/north.csv
sera-desktop schedule run weekly.ipynb --limit 90
sera-desktop schedule due
sera-desktop schedule history
```

`schedule run` takes a schedule id or a `.sera` or `.ipynb` file, prints the rows, the duration and the fingerprint, and exits with an error when the run fails. `--limit` sets the minutes a notebook may run. A notebook runs with `python`, or the one named by `SERA_PYTHON`. `schedule due` runs every schedule that is due, catching up missed ones when the schedule asks for it, so the operating system's scheduler (Task Scheduler, cron or launchd) can call it every few minutes when the app is closed. Every run, from the app or the command line, goes to the same history.

A run fails when a script or a step of it fails: nothing is saved for that dataset, and the run names the dataset, the step and the cause. When a project holds several datasets, each one is saved under its own name, such as `out-sales.csv` and `out-stores.csv`. `schedule due` exits with an error when one of its runs fails.

The app and the command line can check the same schedules at the same time: each slot is claimed once, so it never runs twice. Times are local: the app keeps the schedules on the computer's clock when daylight saving changes, and the command line uses the clock the app last saw.

Schedules are stored in `schedules/jobs.json` and runs in `schedules/runs.jsonl` in the config folder, which `SERA_DESKTOP_CONFIG` can move. The last 2,000 runs are kept. If `jobs.json` cannot be read, the app says so and leaves the file as it is.

## For developers

The schedule model lives in `crates/core/src/schedule`: `Cron` parses the five-field line and finds the next slot in local time, `due` decides between now, a catch-up and a skip, and `Scheduler::tick` runs what is due and appends to the `History`. Each `Kind` names its `Lane`: `Apart` for the kinds that start their own process and run side by side under a time limit, `Shared` for the ones that run in turn inside the app. Run kinds (`Kind`), form cadences (`Cadence`) and notifiers (`Notifier`) are registered with `inventory::submit!`, so a crate or plugin can add a run kind or a notification channel, such as e-mail, without touching the scheduler. The project refresh replays the scripts and processes exactly as the app does, and its fingerprint is the same content fingerprint as the app's reproducibility record.

## See also

- [Projects and recovery](projects-and-recovery.md)
- [Scripts and pipelines](scripts.md)
- [Notebooks](notebooks.md)
- [Logs and run metrics](run-logs.md)
