# Notebooks

[Feature guide](../FEATURES.md) › Notebooks

Sera Desktop opens, edits and runs Jupyter notebooks with your own Python. The file stays a standard `.ipynb` (nbformat 4), so it opens unchanged in Jupyter, VS Code or GitHub. On top of that, the runner knows which cells depend on which, so outputs never silently go stale.

![Run all in a notebook: the cells run one after the other, print their results, draw the SeraPlot bar chart and end on the pandas table](../gifs/notebooks.gif)

![A Jupyter notebook open in Sera Desktop: the header with the notebook name, its cell count and the kernel status, a Markdown heading, highlighted code cells with their execution counts, printed output, a dictionary result and a SeraPlot chart](../screenshots/features/21-notebook.png)

## What you can do

- Open a `.ipynb` like any file, or create one with *File › New notebook…*.
- Edit code and Markdown cells, run one, some or all of them, and see rich outputs: text, tables, SeraPlot charts, images and matplotlib figures.
- See data frames as sortable, filterable tables, open them in the data grid, and save any chart as PNG, SVG, PDF or HTML.
- Send any open dataset to the notebook as a pandas or Polars variable, filtered as in the app or raw, and get every data frame the kernel holds back in the Datasets panel as a live dataset.
- Re-run the cells that depend on the one you changed, and see which outputs are stale.
- Interrupt a running cell without losing your variables.
- Go back in time: every run is kept with its cells and variables, so you can compare two runs and return to an earlier one.
- Turn the notebook into a report to share: a web page with live charts, or a PDF.
- See what uses memory, run by run and variable by variable, and catch cells that leak.
- Work on it with others in a [live session](live-sessions.md#notebooks-together), keeping private notebooks to yourself.
- Choose the Python that runs the notebook, install packages into it, and inspect every variable.
- Open the SeraPlot chart of a cell in the studio, edit it visually and [write it back into the cell](export.md#chart-to-code-and-back).
- Pin a cell's output to the dashboard and the presentation, where it follows each run of the cell.
- Turn what you did in the app, reading a file, its scripts, filters and processes, into pandas or Polars cells that you can regenerate when the app changes.

## How to

### Run cells

| To | Do |
| --- | --- |
| Run a cell and move to the next | <kbd>Shift</kbd> <kbd>Enter</kbd>, which adds a cell at the end if needed |
| Run a cell and stay | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Run every cell in order | **Run all** (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd>), which stops at the first error |
| Run some cells | <kbd>Shift</kbd>- or <kbd>Ctrl</kbd>-click them, then **Run selected** |

### Edit cells

Code cells edit in place with Python syntax colours, and <kbd>Tab</kbd> indents. Markdown cells show rendered; double-click one, or press <kbd>Enter</kbd> on it, to edit it again. Add, delete, move and duplicate cells with the toolbar that floats over the selected cell or from the *Notebook* menu, and switch a cell between Python and Markdown there.

### Read outputs

Outputs show under each cell: printed text, warnings on an amber edge, the value of the last line, `display()` calls, HTML (SeraPlot charts and pandas tables, drawn in the app's light or dark colours), SVG, PNG and matplotlib figures, Markdown, and errors on a red edge with a traceback that starts in your cell. Every edit and every run is written back to the same `.ipynb` a moment later, outputs included.

### Tables and charts

![A pandas data frame shown under its cell as an interactive table grouped by region and month, sorted by revenue with a filter box and paging](../screenshots/features/26-notebook-table.png)

- **Data frames are detected**: when a cell shows a pandas or polars data frame or series, it appears as an **interactive table** instead of static text. Click a column heading to sort it ascending, descending, then back to the original order; type in *Filter rows* to keep the rows that contain the text; page through 20 rows at a time. The first 500 rows are kept with the output and the heading gives the full size. The `.ipynb` still holds the usual HTML and text versions, so Jupyter shows it as before.
- **Open a data frame in the data grid**: in the variable inspector, data frames have an *Open* button. It shows the data frame's live dataset, with the grid, the inspector, processes and charts, without changing the notebook.

![The Notebook charts panel listing the notebook's charts on the left and showing the selected SeraPlot chart large, with a Save as button](../screenshots/features/27-notebook-charts.png)

- **Charts panel** (*Charts* in the header, *Notebook › Show charts…*, or the *Open* button that appears when you point at a chart output) lists every chart the notebook shows: SeraPlot charts, SVG drawings and images such as matplotlib figures. Select one to see it large.
- **Export a chart** with *Save as…* in the panel, without editing the notebook: SeraPlot charts save as PNG, SVG, PDF or interactive HTML, through the same exporters as the chart builder; drawings save as `.svg` and images as `.png` or `.jpg`.

### Send app data to the notebook

![The Send to a notebook dialog over the data grid: the sales dataset, the variable name sales, pandas chosen, and As shown in the app selected with its row count and one app step applied](../screenshots/features/70-notebook-send.png)

The notebook and the rest of the app share their data both ways.

![The round trip, animated: sales.csv filtered in the app, sent to a new notebook as sales, a cell keeps the best months, best appears in the Datasets panel, opens in the grid, becomes a SeraPlot bar chart, and the chart's code goes back into the notebook and runs](../screenshots/features/notebook-round-trip.gif)

- **Send a dataset**: point at a dataset in the *Datasets* panel and click its arrow, or use *Data › Send to a notebook…*, or **Add data** in the notebook header. Pick the variable name (`df` by default, or a name taken from the file), **pandas** or **Polars**, and whether the notebook gets the data **as shown in the app**, with its filters, hidden columns, processes and scripts applied, or the **raw file**. With no notebook open, you are asked where to save a new one.
- **Fast on large files**: the table goes to the kernel as an Apache Arrow file in the app's cache, never as JSON, and the same state is written once and reused. When the kernel's Python has neither `pyarrow` nor Polars, a CSV file is used instead.
- **A linked cell**: the data arrives through a cell placed with the other data cells at the top of the notebook. Its banner says which dataset it holds, its size, how many app steps were applied and the library; **Refresh** sends the data again, **Change…** picks another dataset, name or library, **Unlink** turns it back into a plain cell. Running the cell, on its own or in *Run all*, sends the current data again, then re-runs the cells that read the variable. If the dataset is not open, the app opens its file first.
- **Still a Jupyter notebook**: the cell holds the pandas or Polars code that rebuilds the variable from the file, with the app's filters and processes translated, so the notebook runs anywhere. The link itself is stored in the cell's metadata (`metadata.sera.bind`), which Jupyter ignores. Scripts written in the app's script language are applied in the app but not translated into the cell.

![A notebook with a linked cell at the top showing sales from sales.csv with its row count, one app step and pandas, a cell that keeps the best months, and best listed as a live dataset in the Datasets panel](../screenshots/features/71-notebook-round-trip.png)

- **Kernel data frames are datasets**: every pandas or Polars data frame or series that a cell creates or changes appears in the *Datasets* panel with the notebook's name beside it, and follows each run. Use it like any dataset, in the grid, the chart builder, the explorer, the data diff or a script, without opening anything. A frame deleted from the kernel leaves the panel, and restarting the kernel removes them all. *Open* in the variable inspector shows a frame in the grid.

#### Keep linked cells in step with the app

![A linked cell whose banner says The app changed: now 4 × 3 after a filter was changed in the app, with Follow the app in the notebook header](../screenshots/features/74-notebook-follow.png)

- **The app changed**: when the data of a linked cell changes in the app, because a filter or process changed, a script ran, the file was reloaded or a stream added rows, the cell's banner says so with the new size. **Refresh** sends the new data.
- **Follow the app** in the notebook header (shown once the notebook has a linked cell) does it for you: a linked cell whose data changed runs again on its own, then the cells that read its variable, so a data frame they build and its live dataset follow the app's filters. The choice is saved in the notebook's metadata.

#### Use cells as a pipeline step

![A pipeline step listed under the notebook header: top_sales, cell 2, sales from sales.csv to best, with Run, Visualize and Remove](../screenshots/features/75-notebook-step.png)

Select one or more code cells and use *Notebook › Make a pipeline step from the selected cells…*. Name the step and say what it **takes**, a variable filled from a dataset of the app, and what it **gives**, a data frame. Both are guessed from what the cells read and write. The step is listed under the notebook header:

- **Run** sends the dataset as it is shown in the app, runs the step's cells in order and publishes the data frame it gives as a live dataset, with the rows in and out and the time it took.
- **Visualize** opens the step in the [pipeline visualizer](pipelines.md) on its dataset, with a block per cell, so you can follow the rows and catch bad values cell by cell.
- **Remove** turns the cells back into plain cells.

![The pipeline visualizer opened from the step: the sales.csv input, a block that takes sales from the app, a block per cell, and a last block that gives best back, with the rows each block dropped in the debugger](../screenshots/features/76-notebook-step-flow.png)

The step and its cells are stored in the notebook's metadata (`metadata.sera.steps`, and `metadata.sera.step` on each cell), which Jupyter ignores.

### Smart execution

![A notebook after a cell was changed with re-running turned off: the cell below it, which reads the changed variable, has an amber stale border, and every cell shows Done, its run time and its memory change](../screenshots/features/22-notebook-execution.png)

- **Run state**: a running cell shows a spinner in its gutter and a moving line along its top edge, cells waiting their turn in *Run all* have a dashed border and `…`, and a cell whose last run failed has a red border and a red *Failed* status. The header sums it up next to the notebook name (cells, how many ran, how many failed), and the kernel status turns from *Idle* to *Ready* once Python is started and to *Busy* while a cell runs.
- **Run time and memory**: under each cell, *Done* or *Failed*, how long its last run took, how much the kernel's memory grew or shrank, and the kernel's total memory.
- **Interrupt** (header button, the stop button on a running cell, or *Notebook › Interrupt running cell*) stops the cell and keeps every variable. Code stuck in a call that cannot be interrupted gets three seconds; then the kernel restarts and you are told its variables are cleared.
- **Re-run dependents**: Sera Desktop notes which variables each cell reads and sets. After you run a cell, the cells below it that read what it changed run again, in order, down the chain. Only cells that have already run are re-run. Turn it off with the *Re-run dependents* box; the choice is saved in the notebook.
- **Stale cells**: a cell that read a variable another cell has changed since is flagged *Stale* with the variable names.

### Choose the Python and install packages

![The Notebook kernel dialog listing the virtual environments found beside the notebook and in its parent folder, each with its Python version, above an Install packages field showing pip's output](../screenshots/features/23-notebook-kernel.png)

Click the kernel status in the notebook header, or *Notebook › Choose Python…*. Sera Desktop lists, each with its version:

- the virtual environments beside the notebook and in its parent folders (`.venv`, `venv`, `env`);
- the active virtual or Conda environment, Conda installs and their environments;
- Jupyter kernels whose language is Python;
- the Pythons on your `PATH`.

Pick one, or type or browse to any other `python` executable. The choice is remembered for that notebook on this computer, never written into the `.ipynb`, and switching restarts the kernel.

**Install packages** (*Notebook › Install packages…*) takes names with optional versions, such as `pandas scikit-learn==1.5`, and shows pip's output. When a cell fails with `ModuleNotFoundError`, an *Install* button appears under the error with the usual package name (`sklearn` installs `scikit-learn`, `cv2` installs `opencv-python`).

### Inspect variables

![The variable inspector open under the notebook header, listing each variable with its type, shape, size in memory and a preview of its value](../screenshots/features/24-notebook-variables.png)

**Variables** in the header opens the variable inspector: every variable the kernel holds, with its type, shape (rows × columns for data frames and arrays, length for lists and dicts), size in memory and a preview. It refreshes after each run; modules, functions and classes are left out.

### Turn the app's steps into cells

![A notebook with three generated cells: each one has a dashed header naming where it comes from, such as From sales.csv · filters and processes, the library and the variable, with a Regenerate button](../screenshots/features/72-notebook-from-the-app.png)

**From the app** in the header (or *Notebook › Add the app's steps as cells…*) lists what the open dataset went through, and writes the one you pick as a code cell under the selected one:

![The From the app menu open under the header: Read sales.csv, Script Tidy · 3 steps, Filters and processes · 1 step, Everything in one cell, and The chart as SeraPlot code](../screenshots/features/73-notebook-from-the-app-menu.png)

- **Read the file**: the import and the line that reads the file into a variable named after it, `sales` for `sales.csv`.
- **Each script**: the Rhai steps translated to pandas or Polars, verb by verb: `rename`, `drop`, `keep`, `filter` with its closure, `keep_where` and `drop_where`, `map`, `add`, `set`, `fill`, `trim`, `lower`, `upper`, `replace`, `cast`, `sort`, `dedupe`, `drop_empty` and `head`. A statement the translation does not cover stays in the cell as a comment, and the menu says how many.
- **Filters and processes**: the filters, sorts, conversions and hidden columns of the *Processes* panel, as in the *Code* panel, applied to the variable.
- **Everything in one cell**: all of the above, from reading the file to the last process.
- **The chart**: the SeraPlot code of the chart shown for the dataset, with its data, variant and chart methods, as a cell that draws the same chart when it runs. *Regenerate* writes it again from the chart as it is now; it needs the dataset's chart to be the one on screen. The chart's code dialog still has *Add to notebook*, and the chart can be [sent back to that cell](export.md#chart-to-code-and-back) after you edit it.

The library is the one picked in the *Code* panel. The cells work on the same variable, so they can be run one after the other. When the selected cell is empty, the new cell takes its place.

Each generated cell keeps where it came from in the notebook's metadata, which Jupyter ignores. Its header names the dataset, the step, the library and the variable, and says *edited* once you change the code. **Regenerate** writes the cell again from what the app holds now: change a filter in the app, regenerate, and run the cell. Regenerating needs the dataset to be open, and replaces your edits to that cell.

### Go back to an earlier run

![The Run history dialog: a timeline of runs on the left with their time, execution count and first line, and on the right the latest run compared with an earlier one, showing the cell whose code changed side by side and the variables whose values changed](../screenshots/features/28-notebook-history.png)

Every time a cell runs, Sera Desktop keeps a snapshot of the notebook's cells and of the variables the kernel holds. **History** in the header, or *Notebook › Run history…*, opens the timeline of runs, newest first, each with its time, execution count and first line.

- **Browse**: select a run to see when it happened, how many variables were kept and how much space they take.
- **Compare**: the selected run is compared with the latest one, or with any other run you pick in *Compared with*. Cells whose code differs show side by side with Python colours; cells that only exist at one point are marked; variables whose type or value changed are listed with both values.
- **Go back here** puts the cells back as they were at that run and loads its variables into the kernel, dropping those created since. The outputs come back with the cells. The notebook file is saved as usual, so the change is in the next autosave.
- **Clear history** deletes the snapshots of this notebook.

Variables are kept with Python's `pickle`. Open files, connections, generators and values larger than 64 MiB cannot be kept; the run lists them under *Not kept* and going back leaves them out. The last 40 runs of each notebook are kept, in the app's settings folder, never inside the `.ipynb`.

![The Run history dialog in the dark theme](../screenshots/features/29-notebook-history-dark.png)

### Find what uses memory

![The Memory profiler: the kernel's memory now and at its peak, two leak warnings, one for a cell that grows memory every time it runs and one for objects that pile up, and a SeraPlot area chart of the kernel's memory after each run above the list of runs](../screenshots/features/36-notebook-memory.png)

**Memory** in the header, or *Notebook › Memory profiler…*, records the kernel's memory after every run, from the moment the kernel starts. The top row gives the kernel's memory now, its peak, the number of runs recorded and the space the variables take. Four views, each with a SeraPlot chart and the numbers below it:

- **Timeline**: the kernel's memory after each run, as an area chart, with the cell that ran and its share of the peak.
- **By run**: how much each run added or freed, as a waterfall, and the runs that moved memory the most with their run time.
- **By object**: every variable by size, with its type, shape and share of the total. Data frames count their columns and index, arrays their buffer.
- **By type**: the Python objects alive in the kernel, by type, and how many the last run added.

![The By run view: a SeraPlot waterfall of the memory each run added or freed, above the runs sorted by how much memory they moved, with their run time](../screenshots/features/37-notebook-memory-steps.png)

**Leaks** are flagged above the views when a pattern shows up:

| Warning | When |
| --- | --- |
| *cell* grows memory every time it runs | the same code ran at least three times and each re-run kept at least 1 MiB more |
| *type* objects pile up | each re-run of the same code left at least 100 more objects of that type alive |
| *variable* keeps growing | a variable got bigger at each of its last three changes, by 64 KiB or more in all |

Running a cell once to load data is not a leak: only re-runs of the same code count, and failed runs are left out. **Refresh** reads the kernel again without closing the dialog. Restarting the kernel starts a new record; the last 400 runs are kept.

![The By object view: a SeraPlot bar chart of the variables by size, above the list of variables with their type, shape, size and share](../screenshots/features/38-notebook-memory-objects.png)

### Pin outputs to the dashboard

![The dashboard with a SeraPlot chart pinned from a notebook cell next to a data frame pinned from another cell, each titled with the first line of its code](../screenshots/features/77-notebook-pins.png)

Point at a cell that has an output and click the grid button, **Pin the output to the dashboard**. The output goes on the [dashboard](dashboards.md) as a panel titled with the first line of the cell, next to the charts pinned from the app, and gets its own slide in the [presentation](presentation.md). SeraPlot charts stay interactive; tables, images, drawings and printed text are shown as in the notebook.

The panel follows the cell: each successful run replaces it with the new output, so a chart computed in the notebook stays current on the dashboard. **Unpin from the dashboard** on the cell, or the × on the panel, removes it. The pin is kept in the cell's metadata, so it works again when you reopen the notebook, and the dashboard keeps the last output in the project.

### Share a report

![The Notebook report dialog: a title field, a Show code by default box and the list of cells, each with what it shows in the report, beside a live preview of the report with its title, the Markdown text, a SeraPlot chart and a table](../screenshots/features/30-notebook-report.png)

**Report** in the header, or *Notebook › Export report…*, turns the notebook into a document for people who do not run it.

- **Title**: the first `#` heading of the notebook, or its file name, unless you type another one. The heading is not repeated under the title.
- **What each cell shows**: by default Markdown cells are shown and code cells show only their output. Tick *Show code by default* to show the code too, or pick per cell: *Code and output*, *Output only*, *Code only* or *Hidden*. The choices are saved in the notebook, so the next report looks the same.
- **Preview**: the right side shows the report as you change it.
- **Export HTML…** writes a single web page that opens in any browser, with no app or Python needed. SeraPlot charts stay **live**, with their tooltips and zoom; code keeps its colours; data frames show as tables.
- **Export PDF…** lays the same content out on A4 pages with a footer and page numbers. Charts are drawn as vectors, data frames show their first 25 rows and 8 columns, and long code and outputs wrap and continue on the next page.

![The first page of a PDF report: the title and date, the Markdown text, the printed output, a code cell with its colours and result, a SeraPlot bar chart and a table](../screenshots/features/31-notebook-report-pdf.png)

## Good to know

The memory profiler reads the kernel's own numbers: the resident memory of the Python process, the size of each variable as `sys.getsizeof` or the library reports it, and the objects Python's garbage collector tracks. Small numbers, strings and objects that hold no references are not tracked one by one, but the memory they use still shows in the timeline.

In a [live session](live-sessions.md#notebooks-together), the *Private* or *Shared* button in the header says whether guests see this notebook, and name tags show who is on which cell.

The cells run in one Python process per notebook, started on the first run in the notebook's folder. Variables live as long as that process, and *Restart kernel* (header, kernel dialog or *Notebook* menu) clears them. Only the computer that opens the notebook runs it.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Run cell and move on | <kbd>Shift</kbd> <kbd>Enter</kbd> |
| Run cell and stay | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Run all cells | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd> |
| Edit a Markdown cell | <kbd>Enter</kbd> or double-click |
| Indent | <kbd>Tab</kbd> |

The notebook follows the app theme:

![The same notebook in the dark theme, with highlighted code and the chart output in dark colours](../screenshots/features/25-notebook-dark.png)

Every *Notebook* menu command can get its own key in [Keyboard shortcuts](shortcuts.md).

## See also

- [Python](python.md) to run a single script against the open table
- [Chart to code and back](export.md#chart-to-code-and-back)
