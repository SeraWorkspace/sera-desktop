# Sera Desktop feature guide

Everything Sera Desktop can do today, one section per feature, with a screenshot of the real app and the shortcuts that drive it. Shortcuts are written for Windows and Linux; on macOS, <kbd>Ctrl</kbd> is <kbd>Cmd</kbd>. Every action is also in the command palette and the native menus.

- [Start screen](#start-screen)
- [Opening data](#opening-data)
  - [Delimited and JSON files](#delimited-and-json-files)
  - [Spreadsheets](#spreadsheets)
  - [SQLite databases](#sqlite-databases)
  - [Data from a URL](#data-from-a-url)
  - [Pasting a table](#pasting-a-table)
- [The grid and column profiles](#the-grid-and-column-profiles)
- [Data Explorer](#data-explorer)
- [Processes](#processes)
- [Scripts](#scripts)
- [Charts](#charts)
- [Chart methods](#chart-methods)
- [Theme studio](#theme-studio)
- [3D charts](#3d-charts)
- [Dashboard](#dashboard)
- [Export and copy](#export-and-copy)
- [Tabs](#tabs)
- [Activity journal](#activity-journal)
- [Projects](#projects)
- [Crash recovery](#crash-recovery)
- [Live sessions](#live-sessions)
- [Command palette and menus](#command-palette-and-menus)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Workspace and themes](#workspace-and-themes)
- [Updating this guide](#updating-this-guide)

## Start screen

![The start screen with Open file, Open from URL, the command palette and the bundled samples](screenshots/features/01-welcome.png)

The start screen lists what you can do before any data is open: open a file, open one from a URL, show every command, or try one of the bundled samples (flower measurements, server latency, retail sales). It also lists every file extension the app reads. Dropping files anywhere on the window opens them too.

## Opening data

*File › Open dataset or project…* (<kbd>Ctrl</kbd> <kbd>O</kbd>) opens one or several files at once. Each file becomes a dataset in the **Datasets** panel; opening a file that is already open just selects it.

Files are read in the background: the window stays usable while a large file loads, and the status bar shows how far the read has got with a **Cancel** button that stops it at once.

Files of 1 MiB or more are also saved in a parsed form in the cache folder, so reopening an unchanged file, even after a restart, skips parsing. The **Cache** panel shows how much is saved on disk (up to 4 GiB, oldest first out) and *Data › Clear disk cache* empties it.

### Delimited and JSON files

`.csv`, `.tsv`, `.txt`, `.dat`, `.psv`, `.ssv`, `.tab`, `.json`, `.ndjson` and `.jsonl` are read with the delimiter, the encoding (UTF-8, UTF-16, Windows-1252) and the header row detected for you. Nested JSON objects become dotted columns such as `metrics.latency`. Files over 1 MiB are memory-mapped and large files are parsed on every core.

### Parquet and Arrow

`.parquet` files and Arrow IPC files (`.arrow`, `.feather`, `.ipc`, and `.arrows` for the streaming format) load column by column straight into the columnar store. Numbers, dates and timestamps keep their type, text and booleans become categories, and Snappy, LZ4, Zstandard and gzip compressed files are read as they are.

### Spreadsheets

![The sections dialog listing the Sales, Grid and Empty sheets of a workbook](screenshots/features/09-excel-sheets.png)

`.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods` workbooks are read with the header row detected and dates kept as dates. When a workbook has several sheets, Sera Desktop asks which ones to open: tick one or more and press **Open**. Each sheet becomes its own dataset, named `book.xlsx › Sheet`, with its own processes, and a saved project remembers the sheet.

### SQLite databases

![The sections dialog listing the tables and views of a SQLite database with a SQL query typed below](screenshots/features/10-sqlite-query.png)

`.sqlite`, `.sqlite3`, `.db` and `.db3` files open the same dialog with the database's tables and views, plus a **SQL query** field. Tick tables, type a query, or both; <kbd>Ctrl</kbd> <kbd>Enter</kbd> in the query field opens everything. Each table or query becomes its own dataset; long queries get a short name such as `shop.db › SELECT region, ROUND(SUM(amount)…`.

The database is read from a private in-memory copy and only statements that read data are allowed, so the file on disk is never modified. A query that writes, or that names a missing table, shows *the query cannot run* with SQLite's reason.

### Data from a URL

![The Open from URL dialog with an HTTPS address typed in](screenshots/features/11-open-url.png)

*File › Open from URL…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd>) downloads any file the app can read over HTTPS, using the operating system's certificates. While it downloads, a progress bar shows how much has arrived; **Cancel** stops it at once and removes the partial file. Server errors are shown in the dialog, so you can fix the address and try again. Recent addresses are suggested as you type.

An address without an extension, such as an API endpoint, is named from the server's content type (`text/csv` becomes a `.csv` file). Downloaded workbooks and databases still ask for their sheets or tables. Downloads are kept in the `downloads` folder next to the settings and every download is written to the activity journal.

### Pasting a table

Copy a range in Excel, LibreOffice or Google Sheets and press <kbd>Ctrl</kbd> <kbd>V</kbd> anywhere outside a text field, or run *Data › Paste table from clipboard*. The table opens as a new dataset.

## The grid and column profiles

![The data grid of the retail sample with the inspector showing a profile for every column](screenshots/features/02-grid-profiles.png)

**Data** mode shows every row in a virtualized grid: only the visible rows are drawn, whatever the size of the file. Click a header to sort, and use *Data › Find in table* (<kbd>Ctrl</kbd> <kbd>F</kbd>) to jump between matches.

The **Inspector** profiles each column: its type (number, text, date), nulls, distinct values, memory, the minimum, mean and maximum with a histogram for numbers, and the most frequent values for text. *Data › Column statistics* and *Data › Show cache usage* open the same information from the palette.

## Data Explorer

![The Explorer panel on the retail sample, with the column types, missing values, duplicates and a correlation matrix of the numeric columns](screenshots/features/31-explorer.png)

The **Explorer** panel, under the Inspector, sums up the open dataset as it stands after its processes, and stays instant on files of several gigabytes:

- **Rows, columns and types**: how many columns were detected as numbers, text or dates.
- **Missing values**: the share of empty cells in the whole table, and the columns with the most gaps. Click one to profile it in the Inspector.
- **Duplicates**: how many rows repeat an earlier row, in how many groups. Every row is hashed in parallel, so 3 million rows take about 65 ms. Click a row number to jump to it in the grid.
- **Correlations**: a Pearson matrix of the numeric columns, blue for positive and red for negative, and the strongest pairs below it. On very large tables the matrix is measured on an evenly spaced sample of up to a million rows, and the panel says so.

Search, filters and multi-column sorts come from [Find in table](#the-grid-and-column-profiles) and [Processes](#processes); the distribution and histogram of each column are in the Inspector. *Data › Explore data* opens the panel.

*Data › Export data…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd>), or **Export data…** at the bottom of the panel, saves the filtered and sorted rows to CSV, TSV, JSON, JSON lines or Parquet (compressed with Zstandard), or to any format a plugin adds. On 3 million rows, Parquet takes about 0.6 s and CSV about 2 s.

## Processes

![The processes panel keeping rows where region is not North and hiding the margin column, with the grid showing 96 of 120 rows](screenshots/features/03-processes.png)

Processes are an ordered list of steps applied to a dataset without touching the file: keep or drop rows where a condition holds, hide columns, force columns or rows back in, keep only some columns. Add one with **Add a process…**; each step can be switched off with its checkbox, reordered, removed, or copied to another dataset. You can also hide a row or a column straight from the grid.

The counter at the top shows how many rows and columns remain (*96 of 120 rows · 5 of 6 columns*), and the grid, the profiles and the charts all follow at once. *Edit › Undo* (<kbd>Ctrl</kbd> <kbd>Z</kbd>) and *Edit › Redo* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd>) step through process changes. Processes are saved with each file and restored when it is opened again.

## Scripts

![The script editor with line numbers and the verb reference, over the Scripts panel holding a two-step pipeline](screenshots/features/16-scripts.png)

Scripts clean and reshape a dataset with a few lines of code, and run before its processes. The **Scripts** panel (*View › Scripts*) holds the dataset's pipeline: an ordered list of scripts, each with an on/off checkbox, a drag handle to reorder it and a button to remove it. *Data › New script…* or **New script…** opens the editor; **Save and run** (<kbd>Ctrl</kbd> <kbd>Enter</kbd>) adds the script and runs the whole pipeline, and *Data › Run scripts* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd>) runs it again on demand.

A script receives the data as `table` and changes it in place:

```rust
table.rename("Region", "region");
table.drop_empty();
table.fill("Sales", 0);
table.add("tax", |row| row.Sales * 0.2);
table.keep_where("Sales", ">", 100);
table.save("clean.csv");
```

The editor lists every verb with an example — rename, drop, keep, filter, keep_where, drop_where, group, pivot, melt, join, map, add, set, column, fill, trim, replace, lower, upper, cast, sort, dedupe, drop_empty, head, save, export, print — and the dataset's columns; click one to insert it. Scripts are written in [Rhai](https://rhai.rs), built into the app, so there is nothing to install.

- **Errors point at the line.** A broken script is marked in the panel with its line and message, and the editor highlights that line. The other scripts still run on the last good table. A script that runs longer than 30 seconds is stopped.
- **Saving the result.** `table.save("clean.csv")` or `table.export("clean", "json")` asks the app to write the table, as CSV, TSV, JSON or JSON lines, into the pipeline's output folder: by default the folder of the file, or the one picked with **Change…**. An output never replaces the file it was read from. Each write is listed under the pipeline and recorded in the activity journal.
- **Live.** With **Re-run when the file changes** ticked, the pipeline runs again, and saves its outputs again, whenever the file changes on disk.
- **Safe by design.** Scripts cannot read or write files, reach the network or start programs: they can only change the table and ask the app to save it.
- **Reshaping.** `table.group(["region"], #{ revenue: "sum", orders: "count revenue" })` groups rows and aggregates them (sum, mean, min, max, count, distinct, first, last), `table.pivot("region", "month", "revenue", "sum")` makes one column per month, `table.melt(["region"], "month", "revenue")` turns columns back into rows, and `table.join("managers.csv", "region")` adds the columns of another open dataset where the keys match (`"inner"` keeps only matching rows). Computed columns come from `table.add`.
- **Your library.** **Save to library** keeps a script in your personal library, stored with your settings; add it to any other dataset with **From library…**, edit or remove it under **Your library**. A pipeline keeps its own copy of each script, so a project opens the same on another computer.

Pipelines are saved with each file and restored when it is opened again, and stored in projects with their output folder. In a live session, scripts run on the host: read-only guests can read them, guests who can edit can change and run them, and only the host's own runs write output files.

## Charts

![A bar chart of revenue by region with the inspector listing the chart types and their data bindings](screenshots/features/04-chart-builder.png)

**Chart** mode draws the active dataset with the SeraPlot engine, the same one used by the Python, JavaScript, C#, C++ and Java libraries. The **Inspector** lists the chart types and marks the ones that fit the data; pick one, then choose the title, the label and value columns, the aggregation (sum, mean, count…) and, when the type has them, its variant and 3D options. *Chart › Suggest a chart for this data* picks a good starting point from the shape of the data, and *Chart › New chart* (<kbd>Ctrl</kbd> <kbd>N</kbd>) starts over.

### Color, group by and chart tools

![Revenue by region grouped by channel, with a note on one bar and the chart tools at the top right](screenshots/features/35-chart-tools.png)

Some chart types take an extra column. Drop a text column on **group** for bar and line charts: bars are drawn side by side for each group, and lines become one line per group, with the largest 8 groups kept. Drop a text or number column on **color** for scatter plots to color the points by category or along a scale. These roles are never filled in automatically, so a chart only changes when you ask for it.

The tools at the top right of the preview work on the chart itself:

- **Zoom** turns on wheel zoom and drag to pan.
- **Select** highlights the bar, slice or point you click; click it again to clear it.
- **Annotate** asks for a note on the element you click and pins it there as a callout. Notes are listed under **Methods**, where you can edit, hide or remove them.
- **SVG**, **PNG** and **HTML** open the export dialog on that format.

Available types: area, bar, density, funnel, hexbin, histogram, line, lollipop, pie, scatter, treemap and waterfall, each with its 3D twin. The variants (horizontal, stacked, donut, stepped…) and the 3D options (orientation, scene, theme) are read from the SeraPlot engine's own registry, so a SeraPlot update brings its new variants to the picker without a change to the app.

## Chart methods

![A bar chart with a subtitle, a target line and value labels, and the Methods section of the inspector](screenshots/features/30-chart-methods.png)

Below the data bindings, **Methods** adds SeraPlot's chainable methods to the chart: titles and subtitles, axis labels, legends, annotations, reference lines and bands, value labels, gridlines, sorting, highlights and more. Type in *Add a method…* to search them; each one gets a form generated from its documented parameters (text, numbers, on/off flags and lists), with the parameter's description as a tooltip. Methods apply in order, can be switched off with their checkbox without losing their settings, and are saved with the chart in tabs and projects. Exports use them too.

### Huge series

Line and area charts never send more than 1 500 points to the chart, whatever the file size. **Detail** picks how they are reduced: *Largest triangle* keeps the visual shape and its peaks, *Min and max per bucket* keeps every bucket's lowest and highest value. **From** and **To** zoom into part of the x axis: the zoomed range is reduced again from the full data, so the closer you zoom the more detail appears, down to every single row.

## Theme studio

![The theme studio with a three-color palette, the Georgia font and gridlines, and a live preview of the bar chart](screenshots/features/31-theme-studio.png)

*Chart › Theme studio…*, or *Open the theme studio…* in the inspector's **Style** section, opens a visual editor for the look of the chart: the color palette (add, change or remove swatches), the font, the text and title sizes, the title color, the background, the gridlines and the entrance animation's duration. The preview on the right redraws the current chart with the draft as you edit; *Apply* keeps it on the chart, *Reset* clears it. The theme is saved with the chart in tabs and projects, applies before the chart's own methods, and is used by every export, including the code export.

Themes can be kept and shared. Name the theme in the bar at the top of the studio, then *Save* keeps it for you as a JSON file in the `themes` folder next to your settings, available in every project, and *Save in project* stores it inside the current `.sera` project so it travels with it. *Saved themes…* lists both and loads one into the editor; *Export…* writes the theme to any JSON file to send to someone, *Import…* adds such a file to your themes, and *Delete* removes the selected one.

A **brand kit** is a theme with a logo. Switch the kind at the top of the studio to *Brand kit*, pick the colors and the font, choose a logo image (PNG, JPEG, SVG or WebP), then *Use as brand kit*: from then on every chart, in every tab, export and project, draws with the kit's palette, font and logo in its top-right corner, under any chart theme of its own. Brand kits are saved, shared and imported like themes, the kit in use is remembered between launches, and *Stop using the brand kit* turns it off.

## 3D charts

![Revenue by region as a 3D bar chart on a dark stage](screenshots/features/05-chart-3d.png)

Every 3D type is a real 3D scene: drag to rotate, scroll to zoom, <kbd>Shift</kbd>-drag to pan, double-click to reset the camera, <kbd>Space</kbd> to toggle the automatic rotation. The hint at the bottom of the chart lists the controls. The camera pad in the bottom-left corner of every 3D chart does the same with buttons: orbit left, right, up and down, zoom in and out, pan in four directions, toggle the automatic rotation and reset the camera. *Chart › Reset the 3D camera* (<kbd>Ctrl</kbd> <kbd>0</kbd>) and *Chart › Toggle 3D auto-rotation* are also in the menus and the command palette.

## Dashboard

![A dashboard with a bar, a pie and a line chart arranged on the grid](screenshots/features/32-dashboard.png)

*Chart › Pin chart to the dashboard* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd>) copies the current chart, with its data, variant, theme and methods, onto the **Dashboard**, the third mode next to Data and Chart (*View › Dashboard*). Charts sit on a twelve-column grid: drag a title bar to move a chart and the bottom-right corner to resize it; positions and sizes snap to the grid, blue alignment guides show when an edge lines up with another chart's edge, and charts that would overlap are pushed down. Each chart is redrawn at its own size, the × in its title bar removes it, and the dashboard is saved in the project.

### Linked selection

![Clicking East on the bar chart highlights East on the pie chart](screenshots/features/33-linked-selection.png)

The bar above the dashboard links the charts that share a dataset. With **Highlight**, clicking a bar, a slice or a point lights that label up in every chart of the same dataset; with **Filter**, the other charts are redrawn from the matching rows only, while the clicked chart keeps all its rows and highlights its pick. The chip next to the switch shows the pick (for example `region = East`): its × or a second click on the same element clears it, and **Off** turns linking off.

## Export and copy

![The export dialog set to a PNG image at 870 by 728 pixels and twice the scale](screenshots/features/07-export.png)

*File › Export chart…* (<kbd>Ctrl</kbd> <kbd>E</kbd>) saves the chart as:

| Format | What you get |
| --- | --- |
| PNG | A bitmap at any width and height, up to 4× scale for print |
| SVG | A vector image with its styles inlined |
| PDF | A vector PDF with selectable text (3D charts are embedded as an image) |
| HTML | A self-contained interactive page |
| Animated GIF | Four seconds at 12 frames per second: the chart's entrance animation, a Pulse chart running, or a 3D chart turning on its automatic rotation |
| MP4 video | Six seconds of the same at 30 frames per second, encoded as H.264 |
| Python, JavaScript, C#, C++ or Java code | The SeraPlot call that draws the same chart in that language: the family, the shaped data, the variant and options, then every enabled method, ready to run against the `seraplot` package of that language |

The dialog remembers the last format and size. *Chart › Copy chart as image* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd>), or the copy button in the toolbar, puts the chart on the clipboard as an image, ready to paste in a document or a chat.

## Tabs

![Two tabs on the same dataset, one with a 3D bar chart and one with a pie chart, and the activity panel on the right](screenshots/features/08-tabs-activity.png)

Every dataset you open gets a tab above the grid and the chart. *New tab* (<kbd>Ctrl</kbd> <kbd>T</kbd>) opens another view of the same data, so several charts of one file sit side by side; each tab keeps its own mode and chart. Drag tabs to reorder them, close them with the cross, a middle click or <kbd>Ctrl</kbd> <kbd>W</kbd>, and cycle with <kbd>Ctrl</kbd> <kbd>PageDown</kbd> and <kbd>Ctrl</kbd> <kbd>PageUp</kbd>. Tabs are saved with the project and the autosave.

## Windows

![A bar chart opened in its own window, retitled from the main window a moment before](screenshots/features/17-windows.png)

*Chart › Open chart in its own window* moves the current tab's chart into a window of its own, to put it on a second screen. It stays in sync: change the chart in its tab, edit the data, or let a script pipeline rerun when the file changes, and the window redraws at its own size. Running it again on the same tab brings the window to the front.

*File › New window* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd>) starts another Sera Desktop window with its own project, files and undo history, so two projects can be open at once. Both windows share your settings, library and shortcuts, and each one has its own autosave, so a crash in one never touches the other. Starting the app with a `.sera` file as its argument opens that project directly.

## Activity journal

The **Activity** panel (*View › Activity journal*, right of the screenshot above) lists what happened in the session, newest first, with who did it and when: opening and closing files, downloads, process changes, chart changes, copies and exports, project saves, and live-session events. Filter it by text, by kind and by person; it follows new entries live. The whole journal can be exported as CSV, JSON or JSON lines, and it is stored as `activity.jsonl` next to the settings.

## Projects

*File › Save project* (<kbd>Ctrl</kbd> <kbd>S</kbd>) and *Save project as…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd>) write a `.sera` file: the open files with paths relative to the project, bundled samples by name, the sheet or query of each dataset, each dataset's processes, the tabs, the chart and the active dataset. It is plain versioned JSON that diffs cleanly in git.

Open a project like any file, or drop it on the window. A file that moved is searched for below the project folder; if it cannot be found, Sera Desktop asks you to locate it, keeps its processes and updates the project. The status bar shows the name of the open project.

## Crash recovery

![The dialog offering to restore two datasets from sales.sera saved two minutes earlier](screenshots/features/14-recovery.png)

The open files, their processes, the tabs and the chart are autosaved a few seconds after every change. If Sera Desktop does not close normally, the next launch offers to restore the session; **Discard** starts fresh. A normal exit leaves nothing behind.

## Notebooks

![A Jupyter notebook open in Sera Desktop: a Markdown heading, three code cells with their execution counts, printed output, a dictionary result and an HTML output, and a new cell run with Shift+Enter](screenshots/features/21-notebook.png)

Open a `.ipynb` file like any other file (*Open*, drag and drop) or create one with *File › New notebook…*. It opens in the **Notebook** view and stays a standard Jupyter notebook: Sera Desktop reads and writes nbformat 4 as Jupyter does, so the file opens unchanged in Jupyter, VS Code or GitHub.

- **Run** a cell with <kbd>Shift</kbd> <kbd>Enter</kbd>, which moves to the next cell or adds one at the end, or with <kbd>Ctrl</kbd> <kbd>Enter</kbd>, which stays put. **Run all** (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd>) runs every cell in order and stops at the first error. <kbd>Shift</kbd>- or <kbd>Ctrl</kbd>-click cells and **Run selected** runs only those.
- **Edit** code cells in place, with <kbd>Tab</kbd> to indent. Markdown cells show rendered; double-click one, or press <kbd>Enter</kbd> on it, to edit it again.
- **Add, delete, move and duplicate** cells from the buttons beside the selected cell or from the *Notebook* menu, and switch a cell between code and Markdown.
- **Outputs** show under each cell: printed text, warnings, the value of the last line, `display()` calls, HTML (SeraPlot charts and pandas tables), SVG, PNG and matplotlib figures, Markdown, and errors with a traceback that starts in your cell. Each cell shows how long it took.
- **Autosave**: every edit and every run is written back to the same `.ipynb` a moment later, outputs included.

The cells run in one Python process per notebook, started on the first run in the notebook's folder with the interpreter chosen for Python scripts. Variables live as long as that process, and *Restart kernel* clears them. Only the computer that opens the notebook runs it.

### Smart execution

![A notebook after a cell was changed with re-running turned off: the two cells that read the changed variable carry a "Stale: totals" flag, and every cell shows its run time and memory change](screenshots/features/22-notebook-execution.png)

- **Run state**: the gutter shows `[*]` with a pulse while a cell runs, `[…]` for cells waiting their turn in *Run all*, and a red edge on a cell whose last run failed.
- **Run time and memory**: under each cell, how long its last run took, how much the kernel's memory grew or shrank during it, and the kernel's total memory.
- **Interrupt** (header button, the stop button on a running cell, or *Notebook › Interrupt running cell*) stops the cell and keeps every variable. Code stuck in a call that cannot be interrupted is given three seconds; then the kernel is restarted and you are told its variables are cleared.
- **Re-run dependents**: Sera Desktop notes which variables each cell reads and sets. After you run a cell, the cells below it that read what it changed run again, in order, and so on down the chain. Only cells that have already run are re-run. Turn it off with the *Re-run dependents* box; the choice is saved in the notebook.
- **Stale cells**: a cell that read a variable another cell has changed since is flagged *Stale* with the variable names, so you know its output no longer matches.

### Kernel and variables

![The Notebook kernel dialog listing the Python installs found on the computer, a virtual environment, a Jupyter kernel, Conda environments and the system Python, each with its version, above an Install packages field showing pip's output](screenshots/features/23-notebook-kernel.png)

- **Choose the Python** that runs a notebook by clicking the kernel status in the notebook header, or *Notebook › Choose Python…*. Sera Desktop lists the virtual environments beside the notebook and in its parent folders (`.venv`, `venv`, `env`), the active virtual or Conda environment, Conda installs and their environments, Jupyter kernels whose language is Python, and the Pythons on your `PATH`, each with its version. Pick one, or type or browse to any other `python` executable. The choice is remembered for that notebook on this computer, never written into the `.ipynb`, and switching restarts the kernel.
- **Install packages** into that Python from the same dialog (*Notebook › Install packages…*): type names with optional versions, such as `pandas scikit-learn==1.5`, and pip's output shows below. When a cell fails with `ModuleNotFoundError`, an *Install* button appears under the error, with the usual package name for well-known modules (`sklearn` installs `scikit-learn`, `cv2` installs `opencv-python`).
- **Restart the kernel** from the header, the dialog or the *Notebook* menu.

![The variable inspector open under the notebook header, listing each variable with its type, shape, size in memory and a preview of its value](screenshots/features/24-notebook-variables.png)

- **Variables** in the header opens the variable inspector: every variable the kernel holds, with its type, shape (rows × columns for data frames and arrays, length for lists and dicts), size in memory and a preview of its value. It refreshes after each run. Modules, functions and classes are left out.

## Python

![A Python script building a SeraPlot bar chart from the open table, with its chart and printed output beside it](screenshots/features/19-python.png)

*Data › Run Python script…* runs a script with your own Python against the current table, after its scripts and processes. The script gets the rows as `rows` (a list of dicts, numbers already converted), `df` (a pandas DataFrame when pandas is installed and the script uses it) and `table_path` (a CSV copy of the table). Pass SeraPlot charts to `show(chart, "title")`, or leave them in variables, and they appear next to the script; printed text and errors, with their line in your script, show below them. <kbd>Ctrl</kbd> <kbd>Enter</kbd> runs, <kbd>Tab</kbd> indents.

The script runs in the file's folder with your Python and its packages, so it can read and write files: it is your code, run on your computer. The interpreter can be any path, such as a virtual environment's `python`; the last one used is remembered, and so is the script. A run stops after two minutes. In a live session only the host can run Python. Every run is journaled.

## Plugins

![The plugins dialog listing an installed plugin with what it adds, and a broken one with its error line](screenshots/features/18-plugins.png)

A plugin is a folder in the `plugins` folder next to your settings, holding a `plugin.json` that lists what it adds and a `main.rhai` with the functions. Plugins use the same registries as the app itself:

- **sources** open new file formats: `fn read(text)` returns a table built with `table_of(names, rows)`, and the extension joins the open dialog and drag and drop;
- **transforms** add verbs to scripts: `fn zscore(name)` changes `this`, and scripts call it as `table.zscore("Sales")`; the editor's reference lists it;
- **exporters** add formats to `table.save`: `fn markdown(table)` returns the text of the file;
- **commands** appear in the palette and the Data menu: running one adds a step calling the function to the current file's pipeline, so it is reproducible and can be switched off.

Plugins run in the same sandbox as scripts, with no access to files, the network or other programs. *View › Plugins…* lists what each one adds and why a broken one did not load, with its line. Plugins load when Sera Desktop starts. [docs/plugins/pipe-tables](plugins/pipe-tables) is a complete example.

## Crash reports

![The crash reports dialog at start, showing the full text of a report kept from the last session](screenshots/features/20-crashes.png)

When Sera Desktop hits a problem, whether a panic in the engine or a programming error in the interface, it keeps a report in the `crashes` folder next to your settings: the version, the system, the message, where it happened and the stack. Nothing leaves your computer on its own. At the next start, Sera Desktop shows the reports it kept. **Send report…** opens a new GitHub issue in your browser holding exactly the text shown, which you can still edit or cancel. **Discard** deletes the report. Untick *Ask me when Sera Desktop starts* to stop the prompt; *View › Crash reports…* still lists them. Errors you can act on, such as a file that cannot be read, are shown as messages and are not reports.

## Live sessions

![The Start hosting dialog with the host name, the guests' role and who can join](screenshots/features/13-live-host.png)

Like Live Share, a live session lets others see and work on your data with you. *Live › Start hosting this session…* asks for your name, what guests can do (read-only, or edit processes and the chart) and who can join (only this computer, or people on your local network), then starts a small server and shows a join code. Nothing listens before that, and *Live › Stop hosting* closes it.

Guests use *Live › Join a session…* with the code. They see your datasets, grid, profiles, processes and chart through you — the files never leave your computer — and follow what you do until they stop following. The **Live session** panel shows who is connected, lets you change a guest's role or remove them (which renews the join code), and *Live › Copy the join code* copies it again. Guests' actions are recorded in your activity journal under their own name. Traffic is plain HTTP guarded by a random token, so host on networks you trust.

## Command palette and menus

![The command palette filtered on the word export](screenshots/features/06-command-palette.png)

*View › Command palette* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) finds any command by typing part of its name and shows its shortcut. The native menus (File, Edit, Data, Chart, View, Live, Help) are generated from the same command list and grey out whatever does not apply yet. *Help › Open SeraPlot documentation* (<kbd>F1</kbd>) opens the chart library's documentation.

## Keyboard shortcuts

![The keyboard shortcuts dialog listing every command with its key](screenshots/features/12-shortcuts.png)

*View › Keyboard shortcuts…* lists every command. Click a shortcut and press new keys to rebind it, or clear it to leave the command without one. A key already used elsewhere is refused with the name of the command that owns it. Changes apply at once to the palette, the toolbar hints and the native menus, and **Reset** restores the defaults.

| Command | Default |
| --- | --- |
| Open dataset or project | <kbd>Ctrl</kbd> <kbd>O</kbd> |
| Open from URL | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd> |
| Save project / Save as | <kbd>Ctrl</kbd> <kbd>S</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd> |
| Export chart | <kbd>Ctrl</kbd> <kbd>E</kbd> |
| New window | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| Copy chart as image | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd> |
| Undo / Redo a process change | <kbd>Ctrl</kbd> <kbd>Z</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> |
| Find in table | <kbd>Ctrl</kbd> <kbd>F</kbd> |
| Export data | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd> |
| Run scripts | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd> |
| New chart | <kbd>Ctrl</kbd> <kbd>N</kbd> |
| Reset the 3D camera | <kbd>Ctrl</kbd> <kbd>0</kbd> |
| Pin chart to the dashboard | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |
| Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| New tab / Close tab | <kbd>Ctrl</kbd> <kbd>T</kbd> / <kbd>Ctrl</kbd> <kbd>W</kbd> |
| Next / Previous tab | <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>Ctrl</kbd> <kbd>PageUp</kbd> |
| Documentation | <kbd>F1</kbd> |

## Workspace and themes

![The data grid in the dark theme](screenshots/features/15-dark-theme.png)

Panels can be moved between the left and right docks by dragging their header, folded, and resized; the toolbar can be reordered. *View › Toggle light and dark theme*, or the contrast button at the top right, switches the theme. The layout and theme are saved and restored on the next launch, and *View › Reset layout* puts everything back.

### Appearance

![The appearance dialog over the data grid, with a gradient background behind the workspace and Georgia headings](screenshots/features/34-appearance.png)

*View › Appearance…* dresses the app itself. Pick a background image or animated GIF to show behind the workspace, then choose how it fits (fill, fit, tile or center), its opacity and its blur. The opacity is capped so that text stays readable. Each text role (interface, headings, table and code) gets its own font, size and weight. Every change shows on the app as you edit; *Cancel* puts back what was there and *Apply* keeps it for the next launches. The background fades into the light or dark theme's own colors, so both modes stay legible.

The bar at the top saves the look as a named app theme. You can rename, duplicate or delete it, and *Import…* and *Export…* share it as a `.json` file. App themes are stored next to chart themes but are listed apart from them.

## Updating this guide

Every new feature gets a section here and, when it has a visible part, a screenshot. The screenshots are taken from the real app by a script, so they can all be refreshed at once:

```sh
cargo build --release -p sera-desktop-studio
python scripts/screenshots.py
```

The script needs Python with `playwright` and `pillow`. It starts the release build with a throwaway settings folder (`SERA_DESKTOP_CONFIG`), drives it through the WebView2 debugging port, and writes `docs/screenshots/features/*.png` at 1440 pixels wide. It runs on Windows, where the window is drawn by WebView2; the first and second arguments override the binary and the output folder.
