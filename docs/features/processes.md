# Processes

[Feature guide](../FEATURES.md) › Processes

Processes filter a dataset without touching its file: an ordered list of steps that keep or drop rows and columns. The grid, the profiles and the charts follow at once, in about 25 ms on 2 million rows.

![Adding a step that keeps rows where region is not North, then one that hides the margin column, and switching the first step off and on again while the grid and the counter follow](../gifs/processes.gif)

![The processes panel keeping rows where region is not North and hiding the margin column, with the grid showing 96 of 120 rows](../screenshots/features/03-processes.png)

## What you can do

- Keep or drop rows where a condition holds (`region ≠ North`, `amount > 100`, `month ≥ 2025-07`).
- Hide columns, keep only some columns, or force columns and rows back in.
- Force a column's type to number or text.
- Switch any step off without losing it, reorder steps, or copy them from another open file.
- Undo and redo every change.
- Read the steps as pandas or Polars code, copy it, or send it to a notebook.

## How to

1. Open the **Processes** panel and press **Add a process…**.
2. Pick the action, the column, the operator and the value.
3. Watch the counter at the top: *96 of 120 rows · 5 of 6 columns*.

Each step has a checkbox to switch it off, a handle to reorder it and a button to remove it; **Copy from…** at the top of the panel copies the processes of another open file. You can also hide a row or a column straight from the [grid](grid-and-profiles.md), which adds the matching step.

Processes run after the dataset's [scripts](scripts.md). They are saved with each file, restored when it is opened again, and stored in [projects](projects-and-recovery.md).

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
