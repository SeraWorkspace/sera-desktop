# Dashboards

[Feature guide](../FEATURES.md) › Dashboards

The **Dashboard** is the third mode next to Data and Chart: pin charts to it, add KPI, text and table tiles, arrange them on a grid, filter every tile at once, and link the charts so that a click in one highlights or filters the others.

![Filtering every tile of a sales dashboard to North and East, refreshing the sources, then adding an Orders per day KPI tile](../gifs/dashboard-tiles.gif)

![A sales dashboard with three KPI tiles comparing the last month with the one before, a note, the monthly revenue, revenue by channel in a table tile and revenue by region](../screenshots/features/59-dashboard-tiles.png)

![Linked selection on a dashboard: Highlight lights East up on the bar chart and the treemap, then Filter narrows the treemap and the line chart to East](../gifs/dashboards.gif)

![A dashboard with a bar, a pie and a line chart arranged on the grid](../screenshots/features/32-dashboard.png)

## What you can do

- Pin any chart, with its data, variant, theme and methods, to the dashboard.
- Add **KPI** tiles: a total, an average or a count, with the change from the previous period and a SeraPlot sparkline.
- Add **text** tiles for notes and headings, and **table** tiles that rank a measure by a column with each row's share.
- Filter every tile of the dashboard by one or several values of a column from the filter bar.
- **Refresh all** reads every source file again and redraws each tile.
- Pin the output of a notebook cell, which follows each run of the cell ([notebooks](notebooks.md#pin-outputs-to-the-dashboard)).
- Move and resize charts on a twelve-column grid with snapping and alignment guides.
- Link the charts of a dataset: highlight or filter them all from one click.
- Save the dashboard and its filter bar in the project.
- Export the dashboard as a PDF, a PNG or a single interactive HTML page, from the app or from the command line.
- [Present](presentation.md) the dashboard full screen.

## How to

### Build a dashboard

1. Make a chart in **Chart** mode.
2. *Chart › Pin chart to the dashboard* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd>) copies it onto the dashboard.
3. Repeat for every chart you want, then open the dashboard with *View › Dashboard*.

Drag a chart's title bar to move it and its bottom-right corner to resize it. Positions and sizes snap to the grid, blue guides show when an edge lines up with another chart's edge, and charts that would overlap are pushed down. Each chart is redrawn at its own size: when a chart gets too narrow for its x-axis labels, they turn at an angle instead of running into each other. The × in its title bar removes it. The dashboard is saved in the [project](projects-and-recovery.md).

### Add KPI, text and table tiles

![The tile dialog adding an Orders per day KPI: dataset, title, measure, aggregate and an optional date to compare periods](../screenshots/features/60-tile-dialog.png)

The **KPI**, **Table** and **Text** buttons above the dashboard open the tile dialog. Pick the dataset, then:

| Tile | Settings | Shows |
| --- | --- | --- |
| KPI | Measure, aggregate, and optionally a date column and a period | Without a date, the measure over every row. With a date, the measure of the last period, the change from the period before it (▲ or ▼ with the two periods named), the total over every period and a sparkline of each period drawn by SeraPlot |
| Table | Rows (a text column), measure, aggregate, rows shown | The rows ranked by the measure, with each row's share of the total |
| Text | Title and text | The text with Markdown: headings, bold, italics, lists, links and code |

The value, the change and the periods are worked out in Rust from the same aggregation as the charts, so a KPI of the sum of revenue by month matches the last point of a line chart of the same measure. The last period is the last one in the data, whether or not it is complete. The **⋯** button of a tile opens the dialog again to change it. Tiles are saved in the project with the charts and [presented](presentation.md) with them.

### Filter every tile

![The filter bar keeping North and East: the KPI tiles, the table and the charts are redrawn from those rows only](../screenshots/features/61-dashboard-filter.png)

*Filter every tile by…* lists the text columns of the datasets on the dashboard. Pick one, then select one or several of its values: every chart and tile whose dataset has that column is redrawn from the matching rows, and the others are left as they are. Add a second column to narrow further; the × of a filter removes it. The filter bar applies on top of the linked selection and of the dataset's processes, and leaves the data itself untouched.

### Refresh all

**Refresh all** reads again every file used by the dashboard. The datasets whose file changed on disk are reloaded, with their scripts, and every tile is redrawn; the bar then says how many sources changed. A source that cannot be read is named with the reason, and its tiles keep their last data.

### Export the dashboard

![The dashboard exported as a PDF page: the KPI tiles, the table and the charts under the project name, with the data date and the active filters in the footer](../screenshots/features/86-dashboard-pdf.png)

![Exporting a filtered sales dashboard as a PDF and as an interactive HTML page, then hovering a chart of the HTML page](../gifs/dashboard-export.gif)

**Export…** in the bar above the dashboard, or *File › Export dashboard…*, saves the dashboard in the format of the file name you pick:

| Format | What you get |
| --- | --- |
| PDF | One landscape page per screen of tiles. Tiles keep their place on the twelve-column grid; a page break falls between rows of tiles, never through one. Charts stay vector |
| PNG | The same pages stacked in one image, drawn at twice the screen resolution |
| HTML | One self-contained page with every tile on the same grid. Charts are the SeraPlot charts of the app, with their tooltips, zoom and legend, and the page works offline |

Each page is headed by the project name and the active filters. The footer gives the date of the data, which is the newest modification time of the files behind the tiles, the active filters and the time of the export. Tiles are drawn as they are on screen, with the filter bar applied and without the linked selection.

### Refresh and export from the command line

```console
$ sera-desktop refresh sales.sera --export report.pdf
exported C:\Reports\report.pdf
```

`refresh` opens the project in a window of its own, reads every source again, redraws each tile and writes the dashboard to the file given after `--export`, as PDF, PNG or HTML depending on its extension. It leaves your other windows and the last session as they are, and exits with an error when a data file of the project is missing or the dashboard is empty, which suits a scheduled task that sends the morning report.

### Link the charts

![Clicking East on the bar chart highlights East on the pie chart](../screenshots/features/33-linked-selection.png)

The bar above the dashboard links the charts that share a dataset:

| Mode | Clicking a bar, a slice or a point |
| --- | --- |
| **Off** | Does nothing |
| **Highlight** | Lights that label up in every chart of the same dataset |
| **Filter** | Redraws the other charts from the matching rows only; the clicked chart keeps all its rows and highlights its pick |

The chip next to the switch shows the pick, for example `region = East`. Its ×, or a second click on the same element, clears it.

## Good to know

- A pinned chart is a copy of the chart's settings: changing the chart in its tab afterwards leaves the dashboard as it was, so pin it again to update it. The data, on the other hand, is live: processes and scripts of the dataset apply to its dashboard charts at once.
- Closing a dataset removes its charts from the dashboard.
- A new chart takes the first free spot of six columns by six rows, a KPI or a text tile three columns by four rows, and a table four by six; tiles are 2 to 12 columns wide.
- The filter bar is saved in the project and in the recovered session, and an export uses it.
- From the keyboard, focus a chart's title bar, then use the arrow keys to move it and <kbd>Shift</kbd> with the arrows to resize it.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Pin chart to the dashboard | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |

## See also

- [Charts](charts.md)
- [Export](export.md)
- [Tabs and windows](tabs-and-windows.md)
