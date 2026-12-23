# Versions and data diff

[Feature guide](../FEATURES.md) › Versions and data diff

A **version** keeps the data exactly as you see it, after its scripts and processes, so you can come back to it later. The **data diff** compares any two versions, or two open datasets, and shows which rows were added or removed, which values changed, which columns changed type and which distributions moved.

![Comparing a saved raw version with the repriced table: changed cells, the match key and the distributions that drifted](../gifs/versions-and-diff.gif)

![The Versions panel with two saved versions of the retail sample, raw and repriced](../screenshots/features/42-versions.png)

## What you can do

- Save a named version of the open dataset in one click.
- Browse the history of its versions, with their size and when they were saved.
- Restore a version as its own dataset, without touching the original file.
- Compare any two versions, or a version with the data as it is now, or two open datasets.
- See the added rows, the removed rows and every changed cell, matched by a key found for you.
- Spot the columns that were added, removed or changed type, and the distributions that drifted.

## How to

### Save and restore versions

*Data › Save a version of the data* stores the current table, or type a name in the **Versions** panel and press **Save version**. The panel sits under the Explorer; a new version is numbered and named, `v2 · repriced`, or just `version 2`.

Each version is a compressed Parquet copy kept in the settings folder, so it stays even when the source file changes. **Restore** opens the version as a new dataset next to the original; **×** deletes it. Guests of a [live session](live-sessions.md) see the history but cannot save.

### Compare two tables

![The data diff between the raw and repriced versions, matched by month, region and channel, with the changed revenue cells](../screenshots/features/43-data-diff.png)

*Data › Compare data…* opens the diff between the latest version and the data as it is now. **Diff** on a version compares that version with the current data; tick two versions and press **Compare the two picked** to compare them with each other. Both sides can be changed in the dialog, and the swap button exchanges them.

The summary chips count the added, removed and changed rows, the column changes, the retyped columns and the drifted distributions; click one to open its tab.

| Tab | What it shows |
| --- | --- |
| Changed cells | For each matched row, the key, the column and the value before and after |
| Added rows | The rows only found in the *after* table |
| Removed rows | The rows only found in the *before* table |
| Columns | Columns added, removed, or whose type changed, such as text to numeric |
| Distributions | One SeraPlot chart per column comparing both sides, the columns that moved the most first |

Each tab shows up to 200 rows and says how many there are in all.

### Match rows by a key

![The key picker open, with month, region and channel ticked](../screenshots/features/44-data-diff-key.png)

To tell a changed row from a removed one, rows are matched by a key: one column or a combination of up to three columns whose values are unique on both sides. The diff looks for one in this order and keeps the one that matches the most rows:

1. Columns named like identifiers: `id`, `customer_id`, `orderId`, `code`, `sku`, `ref`, `key`, `uuid`.
2. Text and date columns.
3. Combinations of two or three text or date columns, such as month, region and channel.
4. Whole-number columns.

**Match rows by** shows the key in use. Tick or untick columns to set your own, composite keys included, or pick **Detect automatically** to go back. Without any unique key, rows are compared as a whole: a changed row shows as one removed and one added.

### Distribution drift

![The Distributions tab, with grouped bar charts of revenue and region before and after](../screenshots/features/45-data-diff-drift.png)

For a numeric or date column the shift is the move of the mean, in standard deviations of the *before* side, drawn as two histograms on the same bins. For a text column it is the share of rows whose value would have to move to turn one distribution into the other, drawn as the share of each frequent value. A change in the share of empty cells counts too. A column is flagged as drifted when it moved by more than 0.1.

## Good to know

- Versions belong to the file's path, plus the sheet or table for workbooks and databases: open the same file later and its versions are listed again, while a renamed or moved file starts a new list.
- They are kept in the `versions` folder next to your settings, one subfolder per file, and are only removed with their **×**.
- The diff counts every row; only the lists in its tabs stop at 200 rows.

## See also

- [Scripts and pipelines](scripts.md)
- [Processes](processes.md)
- [Data Explorer](data-explorer.md)
