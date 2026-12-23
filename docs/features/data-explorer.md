# Data Explorer

[Feature guide](../FEATURES.md) › Data Explorer

The **Explorer** panel sums up the open dataset as it stands after its scripts and processes: types, missing values, duplicates and correlations, instant even on files of several gigabytes. It is also where the cleaned rows are exported.

![Right-clicking the revenue column to find its anomalies, then opening the pandas code that computes them](../gifs/data-explorer.gif)

![The Explorer panel on the retail sample, with the column types, missing values, duplicates and a correlation matrix of the numeric columns](../screenshots/features/31-explorer.png)

## What you can do

- See how many columns were detected as numbers, text or dates.
- Find the share of empty cells and the columns with the most gaps.
- Count the rows that repeat an earlier row, and jump to them in the grid.
- Read a correlation matrix of the numeric columns and the strongest pairs.
- Right-click a column for its distribution, statistics, outliers, a chart or Python code.
- Export the filtered and sorted rows to CSV, TSV, JSON, JSON lines, Parquet or an Excel workbook.

## How to

Open the panel with *Data › Explore data*; it sits under the Inspector.

- **Rows, columns and types**: the size of the table and its column types.
- **Missing values**: the share of empty cells in the whole table, and the columns with the most gaps, each with its share and a SeraPlot bar on the same row. Click a column name to profile it in the Inspector.
- **Duplicates**: how many rows repeat an earlier row, in how many groups. Every row is hashed in parallel, so 3 million rows take about 65 ms. Click a row number to jump to it in the grid.
- **Correlations**: a Pearson matrix of the numeric columns drawn as a SeraPlot heatmap in the theme's accent, darker for a stronger link whatever its sign, with |r| in each cell when there is room and the signed value on hover. The strongest pairs are listed below it with their sign. On very large tables the matrix is measured on an evenly spaced sample of up to a million rows, and the panel says so.

Search and sorting come from the [grid](grid-and-profiles.md), filters from [processes](processes.md), and each column's histogram from the Inspector.

### Column menu

![The column menu opened by a right click on the revenue header, listing Visualize distribution, Statistics, Find anomalies, Chart this column and Python code](../screenshots/features/32-column-menu.png)

Right-click a column header in the grid, or a column card in the Inspector, to act on that column. The arrow keys move through the menu and <kbd>Esc</kbd> closes it; actions that do not apply to the column, such as statistics on text, are greyed out.

| Action | What it does |
| --- | --- |
| Visualize distribution | Shows the column's histogram or most frequent values, with its range, nulls and memory |
| Statistics | Count, missing values, mean, standard deviation, minimum, quartiles, median and maximum. Dates are shown as days. On more than a million values the quartiles come from an evenly spaced sample, and the dialog says so |
| Find anomalies | Flags values more than one and a half interquartile ranges outside the middle half (Tukey's fences), counts all of them in parallel, and lists the first rows. Click a row number to jump to it in the grid |
| Chart this column | Switches to Chart mode with a histogram of a numeric column, or a bar chart counting the values of a text or date column |
| Python code | Writes a pandas or Polars script that reads the file, describes the column, selects its outliers and draws the same chart with SeraPlot. **Copy** puts it on the clipboard and **Run in Python…** opens it in the [Python](python.md) dialog |

![The anomalies of the revenue column: the two fences, three outliers and their row numbers](../screenshots/features/33-column-anomalies.png)

![The pandas script written for the revenue column, with the library picker, Copy and Run in Python buttons](../screenshots/features/34-column-code.png)

### Export the data

*Data › Export data…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd>), or **Export data…** at the bottom of the panel, saves the filtered and sorted rows to CSV, TSV, JSON, JSON lines, Parquet (compressed with Zstandard) or Excel (`.xlsx`), or to any format a [plugin](plugins.md) adds. On 3 million rows, Parquet takes about 0.6 s and CSV about 2 s.

## Good to know

- Duplicates compare whole rows, every column of the table, by hash then value; the count covers every row and the list keeps the first 1,000 to jump to.
- Exports keep the column types: in Parquet, numbers are written as 64-bit floats, dates as millisecond timestamps and text as strings.
- An Excel workbook has typed cells: numbers stay numbers, dates are Excel dates shown as `yyyy-mm-dd` (with the time when the column has one), a column holding only `true` and `false` becomes TRUE and FALSE, and text stays text. The header is bold and frozen with a filter on it, and each column is as wide as its content. A column with a [format](grid-and-profiles.md#format-a-column) keeps it as its Excel number format: currencies, percents, decimals, thousands separators and date patterns show in Excel as in the grid. A sheet holds at most 1,048,575 rows, so a longer table continues on *Data (2)*, *Data (3)*. One million rows write in about 2 s and open in Excel without a repair prompt.
- Everything in the panel follows the dataset as it stands after its scripts and processes, so a filter changes the counts, the correlations and the export at once.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Export data | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd> |
| Find in table | <kbd>Ctrl</kbd> <kbd>F</kbd> |

## See also

- [Grid and column profiles](grid-and-profiles.md)
- [Export and copy](export.md) for charts
