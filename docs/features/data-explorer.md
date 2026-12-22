# Data Explorer

[Feature guide](../FEATURES.md) › Data Explorer

The **Explorer** panel sums up the open dataset as it stands after its scripts and processes: types, missing values, duplicates and correlations, instant even on files of several gigabytes. It is also where the cleaned rows are exported.

![The Explorer panel on the retail sample, with the column types, missing values, duplicates and a correlation matrix of the numeric columns](../screenshots/features/31-explorer.png)

## What you can do

- See how many columns were detected as numbers, text or dates.
- Find the share of empty cells and the columns with the most gaps.
- Count the rows that repeat an earlier row, and jump to them in the grid.
- Read a correlation matrix of the numeric columns and the strongest pairs.
- Export the filtered and sorted rows to CSV, TSV, JSON, JSON lines or Parquet.

## How to

Open the panel with *Data › Explore data*; it sits under the Inspector.

- **Rows, columns and types**: the size of the table and its column types.
- **Missing values**: the share of empty cells in the whole table, and the columns with the most gaps. Click one to profile it in the Inspector.
- **Duplicates**: how many rows repeat an earlier row, in how many groups. Every row is hashed in parallel, so 3 million rows take about 65 ms. Click a row number to jump to it in the grid.
- **Correlations**: a Pearson matrix of the numeric columns, blue for positive and red for negative, with the strongest pairs below it. On very large tables the matrix is measured on an evenly spaced sample of up to a million rows, and the panel says so.

Search and sorting come from the [grid](grid-and-profiles.md), filters from [processes](processes.md), and each column's histogram from the Inspector.

### Export the data

*Data › Export data…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd>), or **Export data…** at the bottom of the panel, saves the filtered and sorted rows to CSV, TSV, JSON, JSON lines or Parquet (compressed with Zstandard), or to any format a [plugin](plugins.md) adds. On 3 million rows, Parquet takes about 0.6 s and CSV about 2 s.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Export data | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd> |
| Find in table | <kbd>Ctrl</kbd> <kbd>F</kbd> |

## See also

- [Grid and column profiles](grid-and-profiles.md)
- [Export and copy](export.md) for charts
