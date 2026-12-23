# Scripts and pipelines

[Feature guide](../FEATURES.md) › Scripts and pipelines

Scripts clean and reshape a dataset with a few lines of code. Each dataset has a pipeline: an ordered list of scripts that runs before its [processes](processes.md), again whenever it changes, and can write its result to disk. Scripts are written in [Rhai](https://rhai.rs), built into the app: nothing to install, the same on every system.

![Writing a new script that renames and adds columns, then Save and run updating the table](../gifs/scripts.gif)

![The script editor with highlighted code, line numbers and the verb reference, over the Scripts panel holding a two-step pipeline](../screenshots/features/16-scripts.png)

## What you can do

- Rename, drop, reorder, cast, fill, trim and replace columns; filter, sort and dedupe rows.
- Group and aggregate, pivot, melt, and join another open dataset.
- Add computed columns with a closure.
- Save the result as CSV, TSV, JSON or JSON lines, again every time the source file changes.
- Keep the scripts you reuse in a personal library, or as `.rhai` files on your computer.
- Skip the scripts whose code and input did not change: their last result is reused.

## How to

### Write a script

*Data › New script…*, or **New script…** in the **Scripts** panel (*View › Scripts*), opens the editor. A script receives the data as `table` and changes it in place:

```rust
table.rename("Region", "region");
table.drop_empty();
table.fill("Sales", 0);
table.add("tax", |row| row.Sales * 0.2);
table.keep_where("Sales", ">", 100);
table.save("clean.csv");
```

The editor colours the code and lists every verb with an example, and the dataset's columns; click one to insert it. **Save and run** (<kbd>Ctrl</kbd> <kbd>Enter</kbd>) adds the script to the pipeline and runs it.

### Open and save script files

**Open file…** in the panel takes a script from your computer: a `.rhai` file opens in the editor as a new step, a `.py` file opens in the [Python](python.md) runner. In the editor, **Open file…** replaces the code with a `.rhai` file and **Save as…** writes it to one.

| Verbs | |
| --- | --- |
| Columns | `rename` `drop` `keep` `column` `add` `set` `map` `cast` `fill` `trim` `replace` `lower` `upper` |
| Rows | `filter` `keep_where` `drop_where` `sort` `dedupe` `drop_empty` `head` |
| Reshape | `group` `pivot` `melt` `join` |
| Output | `save` `export` `print` |

### Reshape

- `table.group(["region"], #{ revenue: "sum", orders: "count revenue" })` groups rows and aggregates them with the [chart aggregates](charts.md#aggregate-the-values): `sum`, `mean`, `median`, `min`, `max`, `count`, `distinct`, `first`, `last`, `std`, `var`, `p25`, `p75`, `p90` or any `p<n>` such as `p95`, `share`, and `wmean price by quantity` for a weighted mean.
- `table.pivot("region", "month", "revenue", "sum")` makes one column per month.
- `table.melt(["region"], "month", "revenue")` turns columns back into rows.
- `table.join("managers.csv", "region")` adds the columns of another open dataset where the keys match; `"inner"` keeps only matching rows.

### Manage the pipeline

The panel lists the pipeline as numbered steps: each script shows its order with its name and first line, an on/off checkbox, a drag handle and a remove button. A step's number is in the accent color when it is on, dashed when it is off and red, with the error under it, when it failed. *Data › Run scripts* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd>) runs the whole pipeline again on demand, and with **Re-run when the file changes** ticked it runs, and saves its outputs, whenever the file changes on disk.

### Smart cache

![The Scripts panel after a second run, with both scripts marked cached](../screenshots/features/36-scripts-cache.png)

Every successful script run is kept in memory under a fingerprint of what it depends on: the file (its path, size and modification time), the code of the scripts before it and its own, the installed plugins, and the current state of any other open dataset its code names, such as the one it joins. When the pipeline runs again, the scripts whose fingerprint is unchanged are not run: their table, outputs and log lines are reused and the script is marked **cached** in the panel. Editing a script, switching one off or reordering them runs that script and every script after it; changing the file runs them all.

**Run fresh** at the bottom of the panel, or *Data › Run scripts without the cache*, forgets the cached results of the pipeline and runs every script again. A script that failed is never cached, nor any script after it in that run. The **Cache** panel shows how many script results are kept, the memory they use (512 MiB at most, least recently used out) and how many runs they saved.

### Save the result

`table.save("clean.csv")` or `table.export("clean", "json")` writes the table, as CSV, TSV, JSON, JSON lines, Parquet or an Excel workbook (`table.save("report.xlsx")`), into the pipeline's output folder: by default the folder of the file, or the one picked with **Change…**. An output never replaces the file it was read from. Each write is listed under the pipeline and recorded in the [activity journal](activity-journal.md). [Plugins](plugins.md) can add more output formats.

### Reuse scripts

**Save to library** keeps a script in your personal library, stored with your settings. Add it to any other dataset with **From library…**, and edit or remove it under **Your library**. A pipeline keeps its own copy of each script, so a project opens the same on another computer.

## Good to know

- **Errors point at the line.** A broken script is marked in the panel with its line and message, and the editor highlights that line. The other scripts still run on the last good table. A script that runs longer than 30 seconds is stopped.
- **Safe by design.** Scripts cannot read or write files, reach the network or start programs: they can only change the table and ask the app to save it.
- **Saved everywhere.** Pipelines are saved with each file, restored when it is opened again, and stored in projects with their output folder.
- **Live sessions.** Scripts run on the host: read-only guests can read them, guests who can edit can change and run them, and only the host's own runs write files.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Save and run the script | <kbd>Ctrl</kbd> <kbd>Enter</kbd> in the editor |
| Run scripts | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd> |

## See also

- [Python](python.md) to run your own Python on the table
- [Plugins](plugins.md) to add verbs
