# Charts

[Feature guide](../FEATURES.md) › Charts

**Chart** mode draws the active dataset with the SeraPlot engine, the same one used by the Python, JavaScript, C#, C++ and Java libraries. Charts are shaped in Rust, so only a few thousand values reach the window, whatever the size of the file.

![Picking a bar variant and a pie from the gallery of SeraPlot pictures, switching the pie to a donut, then finding the treemap by name in the catalog search](../gifs/charts.gif)

![A bar chart of revenue by region with the inspector showing the chart types and the bar variants as SeraPlot pictures with their names](../screenshots/features/04-chart-builder.png)

## What you can do

- Get a chart suggested from the shape of the data.
- Browse every chart of the SeraPlot installed with your Python, 2D, 3D and maps, as a gallery where each chart and each variant is pictured by SeraPlot itself, and search them by name, variant or alias.
- Pick a chart type and bind columns to its roles by dragging them.
- Set each variant's own parameters with typed inputs (numbers, on/off flags, colors, choices, lists and text), starting from SeraPlot's example values, with the required ones flagged.
- Aggregate with sum, mean, median, minimum, maximum, counts, distinct count, first, last, standard deviation, variance, any percentile, a weighted mean or the share of the total, choose a variant (horizontal, stacked, donut, stepped…) and the 3D options.
- Add any of SeraPlot's chart methods, grouped like its documentation, see which ones change the chart in front of you, reorder them and reset them.
- Color points by a column, group bars and lines by another, then zoom, select and annotate on the preview.
- Group a date axis by calendar period: hour, day, ISO week, month, quarter, year, fiscal year, day of week or month of year.
- Compare each period with the previous one or the same period last year, roll a mean or a sum over N periods, run a total, rank the bars, or show each one as a percent of the total or a cumulative Pareto share.
- Plot millions of points on a line or area chart and zoom into any range.

## Chart types

The picker lists every chart family of the SeraPlot installed on your computer, in 2D, in [3D](3d-charts.md) and on maps, with all their variants, their parameters and its chart methods. Nothing is listed by hand: the app asks the `seraplot` package of your Python for its chart registry (`_chart_variants_json`), each variant's demo call and required parameters, its documentation (`_docs_json`), its chart methods with their aliases and its map regions, then derives the catalog in Rust. Updating SeraPlot in that Python brings its new charts, variants, parameters and methods to the app without a change to the app.

The catalog is cached in the app's settings folder, so the next start is instant, and checked again in the background: a new SeraPlot version, another install or another interpreter swaps it live. When your Python has no SeraPlot, the app downloads the wheel built for it from the latest [Sera-workspace release](https://github.com/SeraWorkspace/Sera-workspace/releases/latest) once and reads the registry from there; without Python at all, it falls back to the registry of the engine bundled with the app.

Everything listed draws. The engine bundled with the app draws instantly in the window; a chart family, variant or chart method that your SeraPlot has and the bundled engine does not (a newer SeraPlot than the app) is drawn by your own SeraPlot, in a Python process the app keeps warm in the background, so it opens just as fast after the first chart.

### The gallery

The [chart catalog](chart-catalog.md) page shows the gallery across 2D, 3D and maps.

Every chart type, and every variant of the chosen type, is a card: a small picture drawn by SeraPlot from its own demo data for that variant, with the name under it. The pictures are bare (no title, axes, legend, grid or background), so the marks are what you compare, and they follow the app's light or dark theme. 3D types show a still frame of their scene and maps their region demo. A variant without a demo of its own is drawn from sample data built from its parameters.

Pictures are drawn only when their card scrolls into view, a few at a time in the background, and kept in the app's settings folder for that SeraPlot version and theme: the next time the gallery opens, and every time you scroll back, they are there at once. A new SeraPlot version draws them again and drops the old ones.

Area, bar, density, funnel, hexbin, histogram, line, lollipop, pie, scatter, treemap and waterfall, and their 3D twins, are shaped in Rust: they aggregate, zoom and are suggested from the data. Every other family plots the columns bound to its parameters row by row, up to 4 000 rows. On a table longer than that, those families come after the ones that shape every row, so a large file opens on a chart of all its data rather than a sample.

## How to

### Build a chart

1. Switch to **Chart** mode. *Chart › Suggest a chart for this data* picks a good start; *Chart › New chart* (<kbd>Ctrl</kbd> <kbd>N</kbd>) starts over.
2. In the **Inspector**, pick a type in the **Type** gallery: the ones that fit the data carry a dot. The **Variants** gallery under it pictures every variant of that type (horizontal, stacked, donut, stepped…); click one to switch to it. Arrow keys move between cards. Click a **Type** or **Variants** header to fold or unfold it, and drag the line under it (or focus it and press <kbd>↑</kbd> / <kbd>↓</kbd>) to make it taller or shorter; double-click the line to restore its height. The app remembers both.
3. Drag columns from the chip list onto the role wells, or pick them in the selects. A well that accepts the column highlights; one that does not turns red with the kinds it needs (*x needs a date or number column*).
4. Choose the title, the aggregation and, when the type has them, its 3D options.

### Aggregate the values

When a chart groups rows (bars by category, a line with repeated x values, bars or lines grouped by a column), **Aggregate** in the Inspector decides how the values of each group become one number:

| Aggregate | What each group shows |
| --- | --- |
| Sum, Mean | The total or the average of the values |
| Median, 25th, 75th and 90th percentile, Percentile | The value below which that share of the values falls; **Percentile** asks for any number from 0 to 100 |
| Minimum, Maximum | The smallest or largest value |
| Count of rows, Count of non-empty values | How many rows the group has, or how many of them have a value |
| Distinct count | How many different values the group has; it also counts a text column, such as customers |
| First, Last | The first or last value in the order of the rows |
| Standard deviation, Variance | The spread of the values (sample, as pandas computes it) |
| Weighted mean | The mean weighted by another numeric column picked in **Weight**; without one, every row weighs the same |
| Share of total | The group's sum divided by the sum of every group |

Empty cells are skipped, as pandas does: a group with no value shows 0 on bars and keeps the previous value on lines. Medians and percentiles are exact, with the linear interpolation of pandas `quantile`; they keep the values of each group in memory, 8 bytes per row. The same aggregates are available to the script verbs `group` and `pivot`.

### Group dates by period

When a date column is bound to a chart that aggregates (a line, an area or bars by date), **Grain** in the Inspector buckets the rows by calendar period instead of by date:

| Grain | Label of a bucket |
| --- | --- |
| Minute, Hour | `2025-03-31 14:00` |
| Day | `2025-03-31` |
| Week (ISO) | `2025-W14`, weeks start on Monday and belong to the year of their Thursday |
| Month | `2025-03` |
| Quarter | `Q2 2025` |
| Year | `2025` |
| Fiscal year | `FY2026` for a year that starts in April 2025; **Fiscal year starts** picks the month |
| Day of week, Month of year | `Mon` … `Sun`, `Jan` … `Dec`, to compare seasons |

The chosen aggregate folds each period, so daily rows with **Grain** *Month* and **Aggregate** *Sum* give the same totals as pandas `resample("MS").sum()`. **Empty periods** leaves out the periods with no rows, or shows them as zero so a missing month stands out. **Each date** keeps one point per distinct date, and very long series are thinned for the screen and refined as you zoom.

Dates are kept as the instant they describe: a time with an offset (`2025-03-31T23:30+02:00`) is converted to UTC when the file is read, and a time without one is taken as written. Periods are cut on UTC calendar boundaries.

### Compare periods, running totals and ranks

![Monthly sales over two years switching from the plain sum to the change from last year, then to a three-month rolling mean, while the line redraws](../gifs/period-calculations.gif)

![A line of monthly sales as the percent change from the same month last year, with Calculation set to % change from last year in the inspector](../screenshots/features/54-chart-calculations.png)

**Calculation** in the Inspector turns the aggregated values into a quick calculation. It runs in Rust on the values the chart shows, after the **Grain**, so it works on months, weeks or quarters as well as on bars:

| Calculation | What each point or bar shows | pandas equivalent |
| --- | --- | --- |
| Running total | The sum of every value up to this one | `cumsum()` |
| Difference from previous | This value minus the previous period's | `diff()` |
| % change from previous | This value over the previous period's, minus 1: month over month at the month grain | `pct_change()` |
| Same period last year | The value of the same period one year earlier | `shift(freq=DateOffset(years=1))` |
| % change from last year | This value over the same period last year, minus 1 (YoY) | |
| Rolling mean, Rolling sum | The mean or the sum of the last N periods, this one included; **Periods in the window** sets N | `rolling(N).mean()`, `rolling(N).sum()` |
| Rank | 1 for the largest value, ties share the smallest rank | `rank(ascending=False, method="min")` |
| Percent of total | The value divided by the sum of every value, as a fraction | `x / x.sum()` |
| Cumulative share (Pareto) | The share of the total reached by this value and every larger one | sorted `cumsum() / sum()` |

Previous periods and last year are calendar periods. With a grain, the values are laid on the full calendar span first, so a month without rows is a gap: the month after it has no change from the previous month, and a rolling window that covers it has no value, as in pandas. With **Empty periods** set to *Show as zero*, the missing month counts as zero instead. Points without a value, such as the first twelve months of a change from last year, are left out of a line; grouped lines keep every period where at least one group has a value. A change from a period worth zero has no value rather than an infinite one.

Same period last year needs a date axis: at the week grain it is the ISO week holding the same date a year earlier, at the day grain the same calendar date. The calculation is part of the chart, saved with it in tabs, dashboards and projects. The same calculations add a column to the table as a [process](processes.md#add-a-calculated-column).

### Find a chart and set its parameters

![The chart gallery searched for bivariate on the Map tab, with the choropleth pictures and its bivariate variant, and the bivariate choropleth drawn](../screenshots/features/36-chart-catalog.png)

1. Type in the search box above the chart types: it matches chart names, variants and their aliases, so *bivariate* or *donut* finds the chart that offers it, picking it selects that variant, and the **Variants** gallery narrows to the matching variants. **All**, **2D**, **3D** and **Map** narrow the list.
2. **Parameters** lists what the chosen variant takes, with the type SeraPlot gives it in its demo: numbers, text, on/off flags, lists, tables of lists and, for maps, the region set.
3. Charts that are not shaped in Rust start from **Library example values**, so they draw at once. Bind a column to any list parameter from its select or by dragging a column chip onto it, or press **Bind my columns** to fill them from the dataset; untick the example to plot only your own data.
4. A parameter marked *required* turns red while it has no column and no value, and the chart says which ones it still needs instead of drawing an empty frame.
5. Each parameter gets an input of its type: numbers, on/off flags, colors with a picker, lists and text. Text parameters that SeraPlot's demos fill with a small set of values, such as a sort order, suggest those values as you type.
6. *Add a parameter…* offers every other parameter name the SeraPlot demos use; an added parameter has a cross to remove it, and **Reset parameters** goes back to the variant's own values.

### Color, group by and chart tools

![Revenue by region grouped by channel, with a note on one bar and the chart tools at the top right](../screenshots/features/35-chart-tools.png)

Some chart types take an extra column. Drop a text column on **group** for bar and line charts: bars are drawn side by side for each group, and lines become one line per group, with the largest 8 groups kept. Drop a text or number column on **color** for scatter plots to color the points by category or along a scale. These roles are never filled in automatically, so a chart only changes when you ask for it.

The tools at the top right of the preview work on the chart itself:

- **Zoom** turns on wheel zoom and drag to pan. While it is on, the chart also gets SeraPlot's `no_select`, so dragging around never selects its labels.
- **Select** highlights the bar, slice or point you click; click it again to clear it.
- **Annotate** asks for a note on the element you click and pins it there as a callout. Notes are listed under **Chart methods**, where you can edit, hide or remove them.
- **SVG**, **PNG** and **HTML** open the export dialog on that format.

### Choose the SeraPlot library

![The SeraPlot library dialog with the install in use](../screenshots/features/44-seraplot-library.png)

The line under the chart search, and the engine entry of the status bar, name the SeraPlot the catalog comes from, such as *SeraPlot 2.8.9 · .venv*. Click either one, or run *Chart › SeraPlot library…*, to see every Python environment on this computer that has SeraPlot, with its version and interpreter, and pick the one to read from. **Check again** re-reads it after you upgrade, and **Install SeraPlot** runs `pip install seraplot` into the chosen Python when it has none.

### Add chart methods

![A bar chart with a subtitle, value labels and a dashed target line, and the chart methods applied to it in the inspector](../screenshots/features/30-chart-methods.png)

Below the style, **Chart methods** lists every method of the SeraPlot in use, grouped like its documentation (*Chart*, *Compose*, *Export*), with each method's first line of help beside it and its full help and aliases as a tooltip.

1. Type in *Search chart methods* to filter by name, alias or description.
2. **Only what changes this chart** hides the methods that leave the current chart type unchanged. The app measures it in the background by applying each method to the variant's demo chart, and every group shows how many of its methods apply, *30 of 35*.
3. Click a method to add it. Its form is generated from its documented parameters: number fields, on/off switches, color pickers with a hex field, a select for parameters with documented choices, lists separated by commas and text. Documented defaults show as placeholders, and required parameters are marked and filled with a starting value.
4. Applied methods are numbered in the order they run. Drag one by its handle, or press <kbd>Alt</kbd> <kbd>↑</kbd> / <kbd>Alt</kbd> <kbd>↓</kbd> on it, to move it. Its checkbox switches it off without losing its settings, the reset button puts its parameters back to their defaults, and **Clear** removes them all.

The preview redraws as you type, and methods are saved with the chart in tabs and projects. [Exports](export.md) use them too: the Python, JavaScript, C#, C++ and Java code chains them in the same order.

### Plot huge series

Line and area charts never send more than 1 500 points to the chart. **Detail** picks how they are reduced: *Largest triangle* keeps the visual shape and its peaks, *Min and max per bucket* keeps every bucket's lowest and highest value. **From** and **To** zoom into part of the x axis: the zoomed range is reduced again from the full data, so the closer you zoom the more detail appears, down to every single row.

### Style it

Colors, fonts, gridlines and logos come from the [theme studio](themes-and-brand-kits.md).

## Good to know

- Bar, pie and the other category charts keep the 23 largest categories and fold the rest into one *Other (n)* category, so a column with thousands of labels still gives a readable chart.
- A **Group by** column keeps its 8 most frequent groups.
- Scatter and the other point charts send at most 4,000 points, and families plotted row by row read at most 4,000 rows: filter or aggregate first with [processes](processes.md) or [scripts](scripts.md) to chart a precise slice of a larger table.
- A title, legend entry or axis label that would be nearly invisible on the chart background, such as a pale legend on a white pie chart, is drawn in a dark ink instead, in the preview, on the dashboard, in presentations and in every export. Labels drawn on top of bars, slices or bubbles keep their colours.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| New chart | <kbd>Ctrl</kbd> <kbd>N</kbd> |
| Export chart | <kbd>Ctrl</kbd> <kbd>E</kbd> |
| Copy chart as image | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd> |
| SeraPlot documentation | <kbd>F1</kbd> |

## See also

- [3D charts](3d-charts.md)
- [Themes and brand kits](themes-and-brand-kits.md)
- [Dashboards](dashboards.md) to arrange and link several charts
- [Export and copy](export.md)
- [Tabs and windows](tabs-and-windows.md) to keep several charts side by side
