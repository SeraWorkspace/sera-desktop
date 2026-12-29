# Time machine

[Feature guide](../FEATURES.md) › Time machine

Go back to any earlier state of the project without fear. Every change to the data, the processes, the script steps, the charts, the tabs, the dashboard, the canvas and the themes is kept as a moment you can look at, compare, restore or branch from.

![Scrubbing the timeline of a project back to its first moment, comparing it with now and restoring it](../gifs/time-machine.gif)

![The Time machine panel after restoring a checkpoint, with the SeraPlot chart of the moments and the exact restore confirmed](../screenshots/features/90-time-machine.png)

> **Recording is on by default.** The app keeps copies of your data on this computer, up to about 2 GB per project. To stop it or remove the copies, see [Your data on this computer](#your-data-on-this-computer).

## What you can do

- Scrub through every moment of the project on a SeraPlot chart, one bar per moment.
- See when each moment happened, on which branch, what changed and the shape of every dataset.
- Name a moment as a checkpoint.
- Restore the whole project as it was, exactly, even if a data file changed on disk since.
- Branch from any moment without losing what came after.
- Compare two moments: what changed, the chart settings, the code and the data.
- Switch recording off, and erase what is stored.

## How to

1. Work as usual. A few seconds after a change settles, it is recorded as a moment.
2. Open **View › Time machine**, or press <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>T</kbd>. The panel opens in the right dock.
3. Drag the slider under the chart, click a bar, or use the arrow keys to pick a moment. Its time, branch, changes and data appear below.
4. Click **Restore** to put the whole project back, or **Compare with now** to see what changed since.

### What is recorded

| Area | Recorded |
| --- | --- |
| Datasets | which files and samples are open, and the sheet or table of each |
| Data | the rows each dataset was read from, and the rows it showed after its steps |
| Processes and script steps | every process and script step of every dataset, in order, on or off |
| Column formats and conditional formatting | the formats and rules of every column |
| Chart | the chart type, variant, roles, parameters and every chart method |
| Tabs, dashboard and canvas | the open tabs, the dashboard tiles and the canvas layout |
| Themes | the themes of the project |

A moment identical to the one before is not recorded again. The bar of a moment is as tall as the number of areas it changed.

### Checkpoints

Type a name under the moment and click **Checkpoint**, or press <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>S</kbd> to name the latest moment. Checkpoints keep their name in the panel, in the compare dialog and in the activity journal, and they are never trimmed.

### Restoring exactly

**Restore** reopens every dataset of the moment with its steps, and brings back the chart, the tabs, the dashboard, the canvas and the themes. Each table is checked against the fingerprint recorded with the moment, and the panel says when the restore is exact.

When a data file changed on disk since the moment, the time machine restores the rows it kept rather than the file as it is now. The dataset then opens from a copy named after the file and the moment.

![Comparing a checkpoint with the latest moment: the process added to the code is highlighted line by line](../screenshots/features/91-time-machine-compare.png)

### Branches

Restoring an older moment and changing something starts a new branch, so the moments that came after are never overwritten. To name the branch yourself, type a name and click **Branch from here**. When there is more than one branch, the **Branch** list at the top of the panel switches to the latest moment of any of them.

### Comparing two moments

**Compare with now**, or **Edit › Compare two moments…**, opens the two moments side by side:

- **What changed** lists the areas that differ.
- **Chart** lists every chart setting and method that differs, with its value before and after.
- **Code** shows the pandas code of the processes and the script steps of each dataset, line by line, with added and removed lines highlighted.
- **Data** gives the shape of every dataset at both moments. **Compare data** opens the [data diff](versions-and-diff.md) on the two moments.

### Your data on this computer

Recording starts by itself as soon as a dataset is open. To restore a moment exactly, the time machine stores full copies of the tables, both as they were read and as they were shown after their steps.

| Question | Answer |
| --- | --- |
| Where are the copies? | in the app's data folder on this computer, one timeline per project and one for work not yet saved as a project; they are never sent anywhere |
| How much space do they take? | up to 2 GB per project; the panel shows the size and the number of stored objects |
| What is removed by itself? | unnamed moments beyond the newest 400, then the oldest unnamed ones when the timeline passes 2 GB |
| What can go over 2 GB? | checkpoints, which are never trimmed, the latest moment, and the files a restore reopens |

A table is stored once, however many moments use it. The timeline survives a restart and a crash. If it cannot be read or written, the app says why and leaves the stored file as it is.

**To switch recording off**, open **View › Time machine** and clear **Record changes** at the bottom of the panel. It applies to every project until you turn it back on. Moments already stored stay. While it is off, only what you ask for is kept: naming a checkpoint, comparing, restoring or branching first keeps where you are, so nothing is lost.

**To erase the copies**, click **Erase…** next to it, then choose this project or every project. The moments, the checkpoints and the copies are deleted, and this cannot be undone. A copy that an open dataset reads stays until you erase again with the dataset closed. If **Record changes** is on, a new timeline starts at the next change, so switch it off first to keep nothing.

### Live sessions

The timeline is never shared. [Guests](live-sessions.md) of a live session cannot list, compare, restore or change it, whatever their role, and their own Time machine rests until they leave.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Open the Time machine | <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>T</kbd> |
| Save a checkpoint | <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>S</kbd> |
| Pick the previous or next moment | <kbd>←</kbd> <kbd>→</kbd> on the slider, or **Previous moment** and **Next moment** in the command palette |
| Compare two moments | **Compare two moments…** in the command palette |

## See also

- [Versions and data diff](versions-and-diff.md) for named versions of one dataset and the data diff.
- [Reproducible runs](reproducibility.md) to record and replay how a table was made.
- [Projects and recovery](projects-and-recovery.md) for `.sera` projects and crash recovery.
