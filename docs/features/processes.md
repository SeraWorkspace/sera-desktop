# Processes

[Feature guide](../FEATURES.md) › Processes

Processes filter a dataset without touching its file: an ordered list of steps that keep or drop rows and columns. The grid, the profiles and the charts follow at once, in about 25 ms on 2 million rows.

![Adding a step that keeps rows where region is not North, then one that hides the margin column, and switching the first step off and on again while the grid and the counter follow](../gifs/processes.gif)

![The processes panel keeping rows where region is not North and hiding the margin column, with the grid showing 96 of 120 rows](../screenshots/features/03-processes.png)

## What you can do

- Keep or drop rows where a condition holds (`region ≠ North`, `amount > 100`, `month ≥ 2025-07`).
- Keep the rows of a date column that fall in a period relative to today: the last 7 days, this month, the previous quarter, year to date.
- Hide columns, keep only some columns, or force columns and rows back in.
- Force a column's type to number or text.
- Clean a column with [cleaning steps](cleaning.md): parse numbers and dates, split, cluster similar spellings, map values, fill down, cap outliers or unpivot.
- Add a [formula column](formulas.md) such as `revenue - cost` or `if(margin > 100, "high", "low")`, then filter, sort and chart it like the others.
- Add a calculated column: a running total, the change from the previous row or from last year, a rolling mean or sum, a rank or a share of the total, ordered by a date and computed per region or channel.
- Switch any step off without losing it, reorder steps, or copy them from another open file.
- Undo and redo every change.
- Read the steps as pandas or Polars code, copy it, or send it to a notebook.

## How to

1. Open the **Processes** panel and press **Add a process…**.
2. Pick the action, the column, the operator and the value.
3. Watch the counter at the top: *96 of 120 rows · 5 of 6 columns*.

Each step has a checkbox to switch it off, a handle to reorder it and a button to remove it; **Copy from…** at the top of the panel copies the processes of another open file. You can also hide a row or a column straight from the [grid](grid-and-profiles.md), which adds the matching step.

Processes run after the dataset's [scripts](scripts.md). They are saved with each file, restored when it is opened again, and stored in [projects](projects-and-recovery.md).

### Filter on a relative period

Pick a date column and the operator **is in**, then the **Period**:

| Period | Days it keeps, on Wednesday 23 December 2026 |
| --- | --- |
| Last N days, weeks or months | The last N days, 7 × N days or N months up to today, today included: *last 7 days* is 17 to 23 December, *last 3 months* is 24 September to 23 December |
| This week, previous week | ISO weeks, Monday to Sunday: 21 to 27 December, 14 to 20 December |
| This month, previous month | 1 to 31 December, 1 to 30 November |
| This quarter, previous quarter | October to December, July to September |
| This year, previous year | 2026, 2025 |
| Year to date, month to date | 1 January or 1 December up to today |

The period is worked out each time the processes run, so a project saved with *last 7 days* shows the last 7 days on the day it is opened. The step says which days it kept, for example *day is in last 7 days, 2026-12-17 to 2026-12-23*. Days are calendar days in UTC, like the dates of the file. The pandas or Polars code holds the dates the period resolved to when the code was written.

### Add a calculated column

![The processes panel adding a 7-day rolling mean of sales ordered by day, per region and channel, and the new sales_rolling_mean_7 column in the grid](../screenshots/features/55-calculated-column.png)

Pick **Add a calculated column** as the action, then:

1. **Calculation**: running total, difference or % change from the previous row, same period last year, % change from last year, rolling mean, rolling sum, rank, percent of total or cumulative share (Pareto).
2. **Column**: the numeric column to compute from.
3. **Rows in the window** for a rolling mean or sum.
4. **Order by**: the date or number column that decides which row comes before which; **Row order** keeps the order of the file.
5. **Per**: the columns that split the rows into independent groups, such as region and channel. Each group gets its own running total, rolling window or rank.

The column is added at the end of the table as `sales_rolling_mean_7`, `sales_running_total` or `sales_yoy`, so the grid, the profiles and the charts use it like any other. It is computed on the rows the other steps kept, in one pass per group, with the window kept as a running sum. Same period last year finds, in the same group, the row whose date is exactly one year earlier; the order column must hold dates. The code panel writes it with `groupby(...).transform(...)` for pandas and `over(..., order_by=...)` for Polars.

### The steps as pandas or Polars code

![The Code panel under the processes, writing the region filter and the hidden margin column as pandas code, with Copy, Add to notebook and Run in Python](../screenshots/features/35-code-panel.png)

*Data › Show the filters as pandas or Polars code* opens the **Code** panel, folded under the processes until then. It writes a script that reads the same file, then applies the enabled steps in order: conditions become a boolean mask that follows the app's rules (text compared without case, empty cells handled the same way), sorts become one `sort_values` or `sort`, forced types become casts, and hidden or kept columns a column selection. The code changes as soon as a step is added, switched off or reordered, and the library picker switches between pandas and Polars.

- **Copy** puts the script on the clipboard.
- **Add to notebook** inserts it as a new code cell after the selected cell of the open [notebook](notebooks.md), or in a new notebook.
- **Run in Python…** opens it in the [Python](python.md) dialog.

## Good to know

- The file on disk is never changed. To keep the filtered rows, export them from the [Data Explorer](data-explorer.md) or save them from a [script](scripts.md).
- Text conditions are tested once per distinct value, not once per row, and columns of more than 262,144 rows are split across every core, which is why filters stay instant on millions of rows.
- Undo keeps the last 100 changes of each dataset, for the current session. The steps themselves are saved with the file and the project.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Undo the last process change | <kbd>Ctrl</kbd> <kbd>Z</kbd> |
| Redo | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> |

## See also

- [Scripts](scripts.md) to reshape the table with code
- [Data Explorer](data-explorer.md) to export the filtered rows
