# Charts

[Feature guide](../FEATURES.md) › Charts

**Chart** mode draws the active dataset with the SeraPlot engine, the same one used by the Python, JavaScript, C#, C++ and Java libraries. Charts are shaped in Rust, so only a few thousand values reach the window, whatever the size of the file.

![A bar chart of revenue by region with the inspector listing the chart types and their data bindings](../screenshots/features/04-chart-builder.png)

## What you can do

- Get a chart suggested from the shape of the data.
- Browse every chart SeraPlot ships, 2D, 3D and maps, and search them by name, variant or alias.
- Pick a chart type and bind columns to its roles by dragging them.
- Set each variant's own parameters, starting from SeraPlot's example values, with the required ones flagged.
- Aggregate (sum, mean, count…), choose a variant (horizontal, stacked, donut, stepped…) and the 3D options.
- Add SeraPlot methods: subtitles, axis labels, legends, annotations, reference lines and bands, value labels, highlights and more.
- Color points by a column, group bars and lines by another, then zoom, select and annotate on the preview.
- Plot millions of points on a line or area chart and zoom into any range.

## Chart types

The picker lists every chart family of the SeraPlot engine, in 2D, in [3D](3d-charts.md) and on maps, with all their variants. Nothing is listed by hand: at startup the app reads the engine's chart registry, then each variant's demo call and its required parameters, so a SeraPlot update brings its new charts, variants and parameters to the app without a change to the app.

Area, bar, density, funnel, hexbin, histogram, line, lollipop, pie, scatter, treemap and waterfall, and their 3D twins, are shaped in Rust: they aggregate, zoom and are suggested from the data. Every other family plots the columns bound to its parameters row by row, up to 4 000 rows.

## How to

### Build a chart

1. Switch to **Chart** mode. *Chart › Suggest a chart for this data* picks a good start; *Chart › New chart* (<kbd>Ctrl</kbd> <kbd>N</kbd>) starts over.
2. In the **Inspector**, pick a type: the ones that fit the data are marked. Click the **Type** header to fold or unfold the list, and drag the line under it (or focus it and press <kbd>↑</kbd> / <kbd>↓</kbd>) to make it taller or shorter; double-click the line to restore its height. The app remembers both.
3. Drag columns from the chip list onto the role wells, or pick them in the selects. A well that accepts the column highlights; one that does not turns red with the kinds it needs (*x needs a date or number column*).
4. Choose the title, the aggregation and, when the type has them, its variant and 3D options.

### Find a chart and set its parameters

![The chart picker searched for bivariate on the Map tab, a bivariate choropleth and the parameters of its variant](../screenshots/features/36-chart-catalog.png)

1. Type in the search box above the chart types: it matches chart names, variants and their aliases, so *bivariate* or *donut* finds the chart that offers it and picking it selects that variant. **All**, **2D**, **3D** and **Map** narrow the list.
2. **Parameters** lists what the chosen variant takes, with the type SeraPlot gives it in its demo: numbers, text, on/off flags, lists, tables of lists and, for maps, the region set.
3. Charts that are not shaped in Rust start from **Library example values**, so they draw at once. Bind a column to any list parameter from its select or by dragging a column chip onto it, or press **Bind my columns** to fill them from the dataset; untick the example to plot only your own data.
4. A parameter marked *required* turns red while it has no column and no value, and the chart says which ones it still needs instead of drawing an empty frame.
5. *Add a parameter…* offers every other parameter name the SeraPlot demos use; an added parameter has a cross to remove it.

### Color, group by and chart tools

![Revenue by region grouped by channel, with a note on one bar and the chart tools at the top right](../screenshots/features/35-chart-tools.png)

Some chart types take an extra column. Drop a text column on **group** for bar and line charts: bars are drawn side by side for each group, and lines become one line per group, with the largest 8 groups kept. Drop a text or number column on **color** for scatter plots to color the points by category or along a scale. These roles are never filled in automatically, so a chart only changes when you ask for it.

The tools at the top right of the preview work on the chart itself:

- **Zoom** turns on wheel zoom and drag to pan.
- **Select** highlights the bar, slice or point you click; click it again to clear it.
- **Annotate** asks for a note on the element you click and pins it there as a callout. Notes are listed under **Methods**, where you can edit, hide or remove them.
- **SVG**, **PNG** and **HTML** open the export dialog on that format.

### Add methods

![A bar chart with a subtitle and a dashed target line, and the Methods section of the inspector](../screenshots/features/30-chart-methods.png)

Below the data bindings, **Methods** adds SeraPlot's chainable methods to the chart. Type in *Add a method…* to search them; each one gets a form generated from its documented parameters (text, numbers, on/off flags and lists), with the parameter's description as a tooltip. Methods apply in order, can be switched off with their checkbox without losing their settings, and are saved with the chart in tabs and projects. [Exports](export.md) use them too, including the code export.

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
