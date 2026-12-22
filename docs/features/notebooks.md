# Notebooks

[Feature guide](../FEATURES.md) › Notebooks

Sera Desktop opens, edits and runs Jupyter notebooks with your own Python. The file stays a standard `.ipynb` (nbformat 4), so it opens unchanged in Jupyter, VS Code or GitHub. On top of that, the runner knows which cells depend on which, so outputs never silently go stale.

![A Jupyter notebook open in Sera Desktop: the header with the notebook name, its cell count and the kernel status, a Markdown heading, highlighted code cells with their execution counts, printed output, a dictionary result and a SeraPlot chart](../screenshots/features/21-notebook.png)

## What you can do

- Open a `.ipynb` like any file, or create one with *File › New notebook…*.
- Edit code and Markdown cells, run one, some or all of them, and see rich outputs: text, tables, SeraPlot charts, images and matplotlib figures.
- See data frames as sortable, filterable tables, open them in the data grid, and save any chart as PNG, SVG, PDF or HTML.
- Re-run the cells that depend on the one you changed, and see which outputs are stale.
- Interrupt a running cell without losing your variables.
- Go back in time: every run is kept with its cells and variables, so you can compare two runs and return to an earlier one.
- Turn the notebook into a report to share: a web page with live charts, or a PDF.
- Work on it with others in a [live session](live-sessions.md#notebooks-together), keeping private notebooks to yourself.
- Choose the Python that runs the notebook, install packages into it, and inspect every variable.
- Open the SeraPlot chart of a cell in the studio, edit it visually and [write it back into the cell](export.md#chart-to-code-and-back).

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
- **Open a data frame in the data grid**: in the variable inspector, data frames have an *Open* button. It loads the data frame as a dataset, with the grid, the inspector, processes and charts, without changing the notebook.

![The Notebook charts panel listing the notebook's charts on the left and showing the selected SeraPlot chart large, with a Save as button](../screenshots/features/27-notebook-charts.png)

- **Charts panel** (*Charts* in the header, *Notebook › Show charts…*, or the *Open* button that appears when you point at a chart output) lists every chart the notebook shows: SeraPlot charts, SVG drawings and images such as matplotlib figures. Select one to see it large.
- **Export a chart** with *Save as…* in the panel, without editing the notebook: SeraPlot charts save as PNG, SVG, PDF or interactive HTML, through the same exporters as the chart builder; drawings save as `.svg` and images as `.png` or `.jpg`.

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

### Go back to an earlier run

![The Run history dialog: a timeline of runs on the left with their time, execution count and first line, and on the right the latest run compared with an earlier one, showing the cell whose code changed side by side and the variables whose values changed](../screenshots/features/28-notebook-history.png)

Every time a cell runs, Sera Desktop keeps a snapshot of the notebook's cells and of the variables the kernel holds. **History** in the header, or *Notebook › Run history…*, opens the timeline of runs, newest first, each with its time, execution count and first line.

- **Browse**: select a run to see when it happened, how many variables were kept and how much space they take.
- **Compare**: the selected run is compared with the latest one, or with any other run you pick in *Compared with*. Cells whose code differs show side by side with Python colours; cells that only exist at one point are marked; variables whose type or value changed are listed with both values.
- **Go back here** puts the cells back as they were at that run and loads its variables into the kernel, dropping those created since. The outputs come back with the cells. The notebook file is saved as usual, so the change is in the next autosave.
- **Clear history** deletes the snapshots of this notebook.

Variables are kept with Python's `pickle`. Open files, connections, generators and values larger than 64 MiB cannot be kept; the run lists them under *Not kept* and going back leaves them out. The last 40 runs of each notebook are kept, in the app's settings folder, never inside the `.ipynb`.

![The Run history dialog in the dark theme](../screenshots/features/29-notebook-history-dark.png)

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
