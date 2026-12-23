# Pipeline visualizer and data debugger

[Feature guide](../FEATURES.md) › Pipeline visualizer and data debugger

The pipeline visualizer turns a Python data treatment into a graph of operations. Nothing is declared by hand: the app reads your code, and every pandas, Polars, NumPy or own-function call, every filter, column selection and column assignment becomes a block linked by the data it passes on. A run plays on the graph, so you see where the data is, and every block then tells you what it did to the data, how long it took and how much memory it used. The data debugger reads the same run and points at the operation that lost rows, introduced missing, infinite or duplicate values, changed columns, used the most memory or got slower.

![Run fresh in the pipeline visualizer: the blocks take their names, times and sizes, then the time and memory charts, a block's data and the debugger's findings](../gifs/pipelines.gif)

![The pipeline visualizer on the retail sample: the script on the left, the operations grouped by section and linked by the tables they pass on, the details of the selected filter on the right, and the debugger below](../screenshots/features/37-pipeline-flow.png)

## What you can do

- See every data operation of a script, a method chain step by step, as a block with typed ports, derived from the code itself.
- Group the blocks by the sections of the script, by the functions they run in, and by the files they come from.
- Watch the run move through the graph: the running block pulses and the data travels along the wires into it.
- Inspect any block: the data after it, its schema next to the one before it, rows, columns, missing values, duplicates, time, calls and peak memory.
- Find the operation that dropped rows, introduced `NaN`, infinite values or duplicates, or added, removed or retyped columns.
- Pause the run before any operation, look at the data that is about to go in, then step, continue or stop.
- Run again from any statement, or only the statements whose code or inputs changed.
- Arrange the graph: left to right or top to bottom, drag blocks, collapse groups, rename them, add notes, color by time, memory or anomalies, and save it as SVG or PNG.
- Open it from a script, from the [Python](python.md) dialog or from a [notebook](notebooks.md).

## How to

### Draw and run a pipeline

1. Open a dataset and run *Data › Visualize a Python pipeline…*, or press **Pipeline** in the [Python](python.md) dialog or in a [notebook](notebooks.md) toolbar.
2. Write the treatment, or **Open a .py file…**. The script gets the table as `df` (a pandas DataFrame, when pandas is installed and the script uses it), `rows` and `table_path`.
3. The graph appears as you type, from the code alone. A `# %% Title` line, or a comment line right above a statement, starts a named section:

   ```python
   import pandas as pd

   # %% Keep the online channel
   df = df[df["channel"] == "Online"].copy()
   df["price"] = df["revenue"] / df["units"]

   # %% Growth month over month
   df["growth"] = df.groupby("region")["revenue"].pct_change()
   ```

4. Press **Run** (<kbd>Ctrl</kbd> <kbd>Enter</kbd>). The blocks fill in as the operations run, the wires turn solid when data went through them and the status line counts the operations.

### What becomes a block

The visualizer instruments a copy of your script before it runs it. Every call, subscript, column assignment and arithmetic or comparison on data is watched, and kept as a block when a table, a series, an array, a group-by or another data object goes in or comes out. Plain Python that touches no data stays out of the way. A statement that changes data without any such operation, a list comprehension over `rows` for instance, becomes one block of its own.

Each block gets a kind from a registry of operation kinds, by the name of the method or function: *Load* (`read_csv`, `scan_parquet`…), *Filter* (a boolean mask, `query`, `dropna`, `filter`…), *Select*, *Derive* (`assign`, `with_columns`, a new column…), *Compute*, *Convert*, *Clean*, *Group*, *Aggregate*, *Combine* (`merge`, `join`, `concat`…), *Reshape*, *Sort*, *Rename*, *Sample*, *Save* and *Chart*. A call the registry does not know is still a block, shown as a plain *Call*, and calls to your own functions are *Function* blocks. Ports and wires are colored by the type of data they carry: tables, series, arrays and group-bys.

**Show** switches between *Steps*, which hides the column picks and arithmetic that feed another operation and links their inputs straight to it, and *Every operation*.

### Functions, files and notebooks

Calls to functions defined in the script, or in `.py` files next to the data that it imports, are traced inside too: their operations sit in a dashed frame named after the function, and the function call itself is a block that hands on what the function returned. Files of installed packages are never traced.

In a notebook, **Pipeline** turns the code cells into one script, with a section per cell named after the heading of the Markdown cell above it; `%` and `!` lines are left out.

### Inspect the data at a step

Click a block, or move to it with the arrow keys, to see on the right:

- its kind, its code, file and line, and the function it runs in;
- its time, the number of calls and the time of each, its peak memory measured with Python's `tracemalloc`, so NumPy and pandas buffers count;
- rows, columns, missing values and duplicate rows after it, next to the values before it;
- what the debugger found there;
- the schema before and after: added columns in green, removed ones struck through, retyped or changed ones highlighted;
- the first 20 rows after it, missing values in red;
- what it reads and what it feeds, as links.

Hover a wire to preview the data it carries. Selecting a block traces its lineage: the wires that lead to it light up and the others fade. **Show what feeds it** in its context menu selects all of them.

### The data debugger

![The Debugger tab after a run: rows dropped by the channel filter, missing values introduced by the growth column and the heaviest operations, with the growth block selected](../screenshots/features/38-data-debugger.png)

The **Debugger** tab lists what changed in the data, operation by operation. Click an entry to select its block, open its group if it was collapsed and show it; blocks with an entry carry a warning sign.

| Section | What it finds |
| --- | --- |
| Failed operations | The operation that raised the error, with its message |
| Rows dropped | Each operation where a table lost rows, with how many and the share |
| Missing values introduced | The operation where a column got its first `NaN`, or more of them |
| Infinite values introduced | The same for infinite values, such as a division by zero |
| Duplicate rows introduced | Operations after which a table has more duplicate rows, such as a join on a key that repeats |
| Columns added or removed | Columns that appeared or disappeared |
| Columns retyped | Columns that changed type, such as integers turned into floats by a join |
| Heaviest operations | The three operations with the highest memory peak, and their share of the run |
| Slower than the last run | Operations at least 1.5 times and 20 ms slower than in the previous run of the same dataset |

An anomaly is reported where it first appears: a column assignment does not repeat what the division feeding it introduced, and a function does not repeat what one of its own operations did. Each kind of operation knows what it is expected to change, so a group-by that reduces the rows or a selection that drops columns is not reported.

### Time and memory per operation

The **Time and memory** tab draws SeraPlot charts of the slowest operations, the heaviest ones and the number of rows along the pipeline. **Color** colors the blocks by *Time* or *Memory*, from light to hot, or by *Anomalies*. Untick **Memory** to run faster without measuring it.

### Pause before an operation

Hover a block and click the dot left of its kind, press <kbd>F9</kbd> on a selected block, or choose **Pause before it** in its context menu. The next run stops right before that operation: the block turns amber, and the details show the data about to go in with **Continue** (<kbd>F8</kbd>), **Step** to the next operation (<kbd>F10</kbd>), **Finish** without the pauses and **Stop**. **Stop** in the dialog ends any run at once. Pauses are kept for the file.

### Re-run only some steps

After each statement the visualizer keeps the variables it wrote, as long as they can be pickled and weigh less than 256 MiB. A statement is reused when its code and the statements that wrote what it reads did not change, on the same data: editing one section runs that section and what depends on it, and leaves the independent ones reused. Imports, function definitions and statements that only print are always run.

**Run from here** in a block's details or context menu runs its statement and every statement after it again. **Run fresh** forgets everything kept and runs the whole script. Kept results live in the temporary folder and are removed after a week.

### Arrange the graph

| To | Do |
| --- | --- |
| Pan | Drag the background, <kbd>Shift</kbd> + wheel, or <kbd>Ctrl</kbd> + arrows |
| Zoom | Wheel, the zoom buttons, <kbd>+</kbd> and <kbd>-</kbd> |
| Fit or see it all | **Fit**, <kbd>0</kbd>; <kbd>1</kbd> shows the whole graph |
| Move blocks | Drag a block, or every selected block |
| Select several blocks | <kbd>Shift</kbd> + drag a box, <kbd>Shift</kbd> or <kbd>Ctrl</kbd> + click, <kbd>Ctrl</kbd> <kbd>A</kbd> |
| Go from block to block | Arrow keys, along the wires and across |
| See the code of a block | Double-click it or press <kbd>Enter</kbd>: its lines are selected in the script |
| Collapse a group | The arrow left of its name; the group becomes one block with its total time |
| Rename a group | Double-click its name |
| Rename a block or add a note | In its details, or from its context menu |
| Undo or redo | <kbd>Ctrl</kbd> <kbd>Z</kbd>, <kbd>Ctrl</kbd> <kbd>Y</kbd> |

The direction, the level of detail, the colors and the overview map are remembered. Moved blocks, collapsed groups, names, notes and pauses are kept per file; **Forget the moved blocks** goes back to the automatic layout. **SVG** and **PNG** save the graph as it is drawn. Dragging never selects text.

## Good to know

- The script runs with your Python and its packages, in the file's folder, and stops after 15 minutes, or two hours when it has pauses.
- pandas and Polars tables are both described, and so are series, NumPy arrays and group-bys; any object with a 2D `shape` and `columns` counts as a table.
- Block identities come from the code of their statement, so notes, names and positions survive edits elsewhere in the script.
- In a live session only the host can run it, and each run is recorded in the [activity journal](activity-journal.md).

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Run the pipeline | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Pause before the selected block | <kbd>F9</kbd> |
| Continue, step | <kbd>F8</kbd>, <kbd>F10</kbd> |
| Show the code of the selected block | <kbd>Enter</kbd> |
| Undo, redo a layout change | <kbd>Ctrl</kbd> <kbd>Z</kbd>, <kbd>Ctrl</kbd> <kbd>Y</kbd> |
| Indent in the script | <kbd>Tab</kbd> |

## See also

- [Python](python.md) to run a script and see its charts
- [Notebooks](notebooks.md) for cell-by-cell work with a persistent kernel
- [Scripts and pipelines](scripts.md) for built-in pipelines with a smart cache
