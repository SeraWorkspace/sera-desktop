# Pipeline visualizer and data debugger

[Feature guide](../FEATURES.md) › Pipeline visualizer and data debugger

The pipeline visualizer turns a Python data treatment into a graph of blocks linked by the variables they pass on, and plays the run on it: you see where the data is, how long each block took, how much memory it used and what the tables looked like after it. The data debugger reads the same run and points at the blocks that lost rows, introduced missing or infinite values, changed columns, used the most memory or got slower.

![Run fresh in the pipeline visualizer: the blocks take their names, times and sizes, then the time and memory charts, a block's data and the debugger's findings](../gifs/pipelines.gif)

![The pipeline visualizer on the retail sample: the script on the left, the blocks linked by df and best, the data of the Best months block on the right, and SeraPlot charts of the time and memory of each block below](../screenshots/features/37-pipeline-flow.png)

## What you can do

- See each top-level statement of a script as a block, with its typed input and output ports.
- Watch the run move through the graph, block by block.
- Inspect the tables after any block: rows, columns, types, missing and infinite values, memory, and the first rows.
- Find the block that dropped rows, introduced `NaN` or infinite values, or added, removed or retyped columns.
- Rank the blocks by memory, and compare their timings with the previous run.
- Run again from any block, reusing the results of the blocks before it.

## How to

### Draw and run a pipeline

1. Open a dataset and run *Data › Visualize a Python pipeline…*.
2. Write the treatment, or **Open a .py file…**. The script gets the table as `df` (a pandas DataFrame, when pandas is installed and the script uses it), `rows` and `table_path`, like the [Python](python.md) dialog.
3. Each top-level statement becomes a block; consecutive imports share one block. A comment line right above a statement names its block:

   ```python
   import pandas as pd

   # Keep the online channel
   df = df[df["channel"] == "Online"].copy()

   # Growth month over month
   df["growth"] = df.groupby("region")["revenue"].pct_change()
   ```

4. Press **Run** (<kbd>Ctrl</kbd> <kbd>Enter</kbd>). The input table sits on the left, and a wire goes from the block that last wrote a variable to every block that reads it. The running block pulses and the data travels along the wires into it; finished blocks get a green edge, reused ones a grey edge and a failed one a red edge.

Each port shows a variable and its Python type once it has run, with blue dots for DataFrames. The foot of a block gives its time, its peak memory and the rows of the table it made.

### Inspect the data at a step

Click a block to see, on the right, its lines in the script, its time and peak memory, and every table it wrote: rows, columns and memory, then each column with its type and its missing (`NaN`) and infinite (`∞`) values, above the first 20 rows. The input block shows the table as it was given. A failed block shows its traceback, with the line of the script.

### Time and memory per block

The **Time and memory** tab draws two SeraPlot bar charts: the time of every block that ran, and its peak memory, measured with Python's `tracemalloc`, so NumPy and pandas buffers are counted.

### The data debugger

![The Debugger tab after a run: rows dropped by the channel filter and the best months, missing values introduced by the growth column, the new columns and the heaviest blocks, with the growth block selected](../screenshots/features/38-data-debugger.png)

The **Debugger** tab lists what changed in the data, block by block. Click an entry to select its block; blocks with an entry carry a warning sign in the graph.

| Section | What it finds |
| --- | --- |
| Rows dropped | Each block where a table lost rows, with how many and the share, or where a new table kept only part of the table it read |
| Missing values introduced | The block where a column got its first `NaN`, or more of them |
| Infinite values introduced | The same for infinite values, such as a division by zero |
| Columns changed | Columns added, removed or given another type |
| Heaviest blocks | The three blocks with the highest memory peak, and their share of the whole run |
| Slower than the last run | Blocks at least 1.5 times and 20 ms slower than in the previous run of the same dataset |

### Re-run only some steps

After a successful block, the visualizer keeps the variables it left behind, as long as they can be pickled and weigh less than 256 MiB. The next run reuses every block whose code, and the code of every block before it, did not change on the same data: they are marked reused and cost nothing. Imports and functions are always run again, since modules cannot be kept.

**Run from here** in a block's details reuses the blocks before it and runs it and the rest again. **Run fresh** forgets everything kept for the dataset and runs the whole script. Kept results live in the temporary folder and are removed after a week.

## Good to know

- The script runs with your Python and its packages, in the file's folder, like the [Python](python.md) dialog, and stops after two minutes.
- pandas and Polars tables are both described; any object with `shape`, `columns` and `dtypes` counts as a table.
- In a live session only the host can run it, and each run is recorded in the [activity journal](activity-journal.md).

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Run the pipeline | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Indent | <kbd>Tab</kbd> |

## See also

- [Python](python.md) to run a script and see its charts
- [Notebooks](notebooks.md) for cell-by-cell work with a persistent kernel
- [Scripts and pipelines](scripts.md) for built-in pipelines with a smart cache
