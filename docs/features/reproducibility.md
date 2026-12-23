# Reproducible runs

[Feature guide](../FEATURES.md) › Reproducible runs

A **run** records what it takes to get the table you see again: a fingerprint of the data, the scripts and processes applied to it, the versions of the engine, the system and the plugins, and a fingerprint of the result. **Replay** runs the recorded steps again on the data as it is now and tells you whether the result is the same, and if not, what moved.

![Replaying a recorded run: the verdict says it reproduced, and the environment lists the engine, plugins and fingerprints](../gifs/reproducibility.gif)

![The Runs panel with a recorded run of the repriced retail sample, replayed and reproduced, and its environment](../screenshots/features/46-runs.png)

## What you can do

- Record a named run of the open dataset in one click.
- See, for each run, when it was taken, the size of its result and how many scripts and processes it used.
- Replay a run and get a clear verdict: reproduced, or what changed among the data, the size of the result, its values and the versions in use.
- Read the environment of a run: engine, system, plugins with their version and code fingerprint, data and result fingerprints.
- Put the scripts and processes of an old run back on the dataset.

## How to

### Record a run

*Data › Record a reproducible run* records the open dataset, or type a name in the **Runs** panel and press **Record run**. The panel sits under Versions; runs are numbered and named, `run 2 · before cleaning`, or just `run 2`.

A run stores no copy of the data, only fingerprints computed over every cell, so recording stays fast on large tables and takes a few kilobytes. To keep the data itself, save a [version](versions-and-diff.md) as well.

### Replay a run

**Replay** runs the scripts and processes of the run, not the ones currently on the dataset, on the data as it is now, then compares:

| Check | Reported as |
| --- | --- |
| The data | *The data changed since this run* when any cell or column name of the source differs |
| The result size | *The result went from 3 × 2 to 4 × 2* |
| The result values | *The result holds different values* |
| The environment | One line per engine, system or plugin whose version changed, appeared or disappeared |
| Errors | Any script or process that now fails, with its message |

When nothing moved, the verdict reads *Reproduced: same data, same steps, same result*. Other open datasets that the scripts read are taken as they are now.

### Go back to the steps of a run

**Use steps** replaces the scripts and processes of the dataset with the ones recorded in the run and runs them, so you can work from that point again. Processes can be undone as usual. Guests of a [live session](live-sessions.md) can replay runs but cannot record, apply or remove them.

## Good to know

- Runs are kept per dataset in the `captures` folder of the settings, next to the versions.
- Fingerprints are 64-bit FNV-1a hashes over the column names and every cell in order, so sorting the rows changes the result fingerprint.
- Plugins count by version and by code: editing a plugin's script without changing its version still shows as a change.
