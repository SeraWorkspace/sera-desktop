# Processes

[Feature guide](../FEATURES.md) › Processes

Processes filter a dataset without touching its file: an ordered list of steps that keep or drop rows and columns. The grid, the profiles and the charts follow at once, in about 25 ms on 2 million rows.

![The processes panel keeping rows where region is not North and hiding the margin column, with the grid showing 96 of 120 rows](../screenshots/features/03-processes.png)

## What you can do

- Keep or drop rows where a condition holds (`region ≠ North`, `amount > 100`, `month ≥ 2025-07`).
- Hide columns, keep only some columns, or force columns and rows back in.
- Force a column's type to number or text.
- Switch any step off without losing it, reorder steps, or copy them from another open file.
- Undo and redo every change.

## How to

1. Open the **Processes** panel and press **Add a process…**.
2. Pick the action, the column, the operator and the value.
3. Watch the counter at the top: *96 of 120 rows · 5 of 6 columns*.

Each step has a checkbox to switch it off, a handle to reorder it and a button to remove it; **Copy from…** at the top of the panel copies the processes of another open file. You can also hide a row or a column straight from the [grid](grid-and-profiles.md), which adds the matching step.

Processes run after the dataset's [scripts](scripts.md). They are saved with each file, restored when it is opened again, and stored in [projects](projects-and-recovery.md).

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Undo the last process change | <kbd>Ctrl</kbd> <kbd>Z</kbd> |
| Redo | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> |

## See also

- [Scripts](scripts.md) to reshape the table with code
- [Data Explorer](data-explorer.md) to export the filtered rows
