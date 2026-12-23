# Grid and column profiles

[Feature guide](../FEATURES.md) › Grid and column profiles

**Data** mode shows every row of the active dataset, and the **Inspector** profiles every column next to it. Both stay fast whatever the size of the file.

![Picking columns in the grid to see their profiles in the inspector and scrolling through the rows](../gifs/grid-and-profiles.gif)

![The data grid of the retail sample with the inspector showing a profile for every column](../screenshots/features/02-grid-profiles.png)

## What you can do

- Scroll through every row of a file of any size: the grid is virtualized and only draws the visible rows.
- Compare numbers at a glance: they are right-aligned in a monospaced face, and every value of a column shows the same number of decimals, up to four.
- Sort by any column, and find a value with *Find in table*.
- Read a profile of each column: type, nulls, distinct values, memory, minimum, mean and maximum with a histogram for numbers, the most frequent values for text, each with its count and a SeraPlot bar on the same row, the date range for dates. Every small chart is drawn by SeraPlot and follows the app theme; the selected column's chart is drawn in the accent color.
- Switch a column between number and text with one click.
- Show a column as a number with a set number of decimals and a thousands separator, a percent, an amount in a currency, or a date in your own pattern and language, without changing its values.
- Colour cells with conditional formats: a colour scale, data bars, values above, below or between thresholds, the top or bottom rows, and text that equals or contains a word, saved with the file.
- Hide a row or a column straight from the grid.
- Select a range of cells to see its count, sum, average, minimum and maximum in the status bar, and copy it with its headers, ready to paste in Excel, Google Sheets or a mail.
- Right-click a column header for its distribution, statistics, outliers, conditional formats, a chart or Python code.

## How to

### Sort and find

Click a header to sort by that column. *Data › Find in table* (<kbd>Ctrl</kbd> <kbd>F</kbd>) searches every cell and jumps between matches.

### Read the profiles

The **Inspector** lists every column with its profile, in Data and Dashboard mode. Histograms and most frequent values are small SeraPlot charts: no axes, one colour from the theme, the selected column in the accent, and the bin range or value with its count on hover. They follow the light and dark themes and are redrawn to the width of the panel. *Data › Column statistics* and *Data › Show cache usage* open the same information from the [command palette](workspace.md#command-palette-and-menus). For an overview of the whole table, with duplicates and correlations, open the [Data Explorer](data-explorer.md).

### Change a column's type

Columns are typed when the file is read: numbers, text, and dates and times (ISO, day-month-year and month-day-year, with times and offsets). Dates show with a ◷ glyph in the grid and compare as dates in conditions, such as `month ≥ 2025-07`.

Click the `#` or `Aa` glyph in a header to flip a column between number and text. The change is recorded as a *Set column type* [process](processes.md), so it is saved with the file and can be switched off. Profiles, chart suggestions and charts follow the new type: a numeric `units` column treated as text becomes a category for bar and pie charts.

### Format a column

Select a number or date column, by its header or its profile, and choose **Show as** in the **Format** section at the top of the Inspector:

| Show as | Settings | Example |
| --- | --- | --- |
| Number, Whole number | Decimals, thousands separator, locale | `1,234,567.89`, `1.234.568` |
| Percent | Decimals, locale; `0.123` shows as | `12.3%` |
| Currency | ISO code such as EUR, USD or GBP, decimals, locale | `1 234 567,89 €` |
| Scientific | Decimals | `1.23E6` |
| Date, Date and time | A pattern built from `yyyy`, `yy`, `MMMM`, `MMM`, `MM`, `M`, `dd`, `d`, `HH`, `mm`, `ss`, and a locale for month names | `31/03/2025`, `31 mars 2025` |

The grid, the column profiles and the labels of a chart drawn from a formatted date column follow the format at once. **As read** goes back to the values as the file holds them. Formats only change how values look: sorting, filters, chart values and exports keep the real values, and an Excel export carries each format as the column's number format, so `1250` still shows as `1 250 €` in Excel while staying a number. Formats are saved with the file, like its processes, and in [projects](projects-and-recovery.md).

### Colour cells with conditional formats

![Two years of daily sales with data bars and the top 50 days in green on revenue, a colour scale on orders and the Partner channel in amber](../gifs/conditional-formatting.gif)

![The grid with data bars and the top days on revenue, a colour scale on orders and Partner highlighted in the channel column](../screenshots/features/62-conditional-formatting.png)

Right-click a column header and choose **Conditional formatting…**, then **Add a rule**:

| Rule | Settings | Colours |
| --- | --- | --- |
| Colour scale | None | From a faint to a strong accent, from the column's minimum to its maximum |
| Data bar | None | A bar in the accent, its length from the column's range; with negative values the bars start from zero |
| Greater than, Less than | A value | The cells beyond it |
| Between | Two values, inclusive | The cells in the range |
| Top rows, Bottom rows | A number of rows | The cells with the highest or lowest values, ties included |
| Equal to, Contains | A text, compared without case and surrounding spaces | The matching cells |
| Empty | None | The empty cells |

![The rules of the channel column: Partner highlighted in amber](../screenshots/features/63-conditional-rules.png)

Thresholds, top rows and text rules take a colour: green, amber, red or the accent, all from the app theme, so they follow the light and dark themes. A column can have several rules: the first rule that gives a cell a colour wins, and a colour scale or a data bar adds to it. **Clear all** removes the column's rules.

Rules are worked out in Rust from the whole column as it is after the dataset's processes, so a scale or a top 10 stays the same while you scroll, and only the visible rows are coloured. They are saved with the file, like its formats, and in [projects](projects-and-recovery.md), and change how cells look, not their values.

### Act on a column

Right-click a column header, or a column card in the Inspector, to open the column menu: visualize its distribution, read its statistics, find its outliers, chart it, or get pandas or Polars code for it. The [Data Explorer](data-explorer.md#column-menu) page describes each action.

### Select and copy cells

Click a cell, then drag or <kbd>Shift</kbd>-click another one to select the range between them; <kbd>Ctrl</kbd> <kbd>A</kbd> selects the whole table and <kbd>Esc</kbd> clears the selection. <kbd>Ctrl</kbd> <kbd>C</kbd>, or *Data › Copy selected cells for Excel*, copies the range with its column names, both as tab-separated text and as an HTML table: Excel pastes numbers as numbers and dates as dates, with no import step, and a mail or a document gets a real table. Numbers are copied at full precision, without the rounding the grid shows. A copy holds at most 2 million cells.

While two cells or more are selected, the status bar sums them up as Excel does: **Count** of the cells that hold a value, then **Sum**, **Average**, **Min** and **Max** of the numbers among them. Text and dates are counted but not summed. The figures are worked out in the engine, so selecting a whole column of millions of rows answers at once.

### Hide rows and columns

Hide a row or a column from the grid; each one becomes a [process](processes.md) step you can undo or switch off.

## Good to know

- Clicking a header cycles through ascending, descending and unsorted. Each sort is a *Sort rows* [process](processes.md) step, so it is saved with the file and undone with <kbd>Ctrl</kbd> <kbd>Z</kbd>.
- *Find in table* ignores case in text, matches numbers by their value and dates by the text they show, so `2025-07` finds every day of July. It counts every match and jumps between the first 10,000.
- The memory shown in a profile is what the column really takes: 8 bytes per number or date, and each distinct text stored once, so a column that repeats a few labels stays small.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Find in table | <kbd>Ctrl</kbd> <kbd>F</kbd> |
| Copy the selected cells | <kbd>Ctrl</kbd> <kbd>C</kbd> |
| Select every cell | <kbd>Ctrl</kbd> <kbd>A</kbd> |
| Undo / redo a change | <kbd>Ctrl</kbd> <kbd>Z</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> |

## See also

- [Data Explorer](data-explorer.md) for missing values, duplicates and correlations
- [Processes](processes.md) to filter rows and columns
