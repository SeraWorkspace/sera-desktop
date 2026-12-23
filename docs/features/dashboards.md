# Dashboards

[Feature guide](../FEATURES.md) › Dashboards

The **Dashboard** is the third mode next to Data and Chart: pin charts to it, arrange them on a grid, and link them so that a click in one chart highlights or filters the others.

![Linked selection on a dashboard: Highlight lights East up on the bar chart and the treemap, then Filter narrows the treemap and the line chart to East](../gifs/dashboards.gif)

![A dashboard with a bar, a pie and a line chart arranged on the grid](../screenshots/features/32-dashboard.png)

## What you can do

- Pin any chart, with its data, variant, theme and methods, to the dashboard.
- Pin the output of a notebook cell, which follows each run of the cell ([notebooks](notebooks.md#pin-outputs-to-the-dashboard)).
- Move and resize charts on a twelve-column grid with snapping and alignment guides.
- Link the charts of a dataset: highlight or filter them all from one click.
- Save the dashboard in the project.
- [Present](presentation.md) the dashboard full screen.

## How to

### Build a dashboard

1. Make a chart in **Chart** mode.
2. *Chart › Pin chart to the dashboard* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd>) copies it onto the dashboard.
3. Repeat for every chart you want, then open the dashboard with *View › Dashboard*.

Drag a chart's title bar to move it and its bottom-right corner to resize it. Positions and sizes snap to the grid, blue guides show when an edge lines up with another chart's edge, and charts that would overlap are pushed down. Each chart is redrawn at its own size: when a chart gets too narrow for its x-axis labels, they turn at an angle instead of running into each other. The × in its title bar removes it. The dashboard is saved in the [project](projects-and-recovery.md).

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
- A new chart takes the first free spot of six columns by six rows; charts are 2 to 12 columns wide.
- From the keyboard, focus a chart's title bar, then use the arrow keys to move it and <kbd>Shift</kbd> with the arrows to resize it.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Pin chart to the dashboard | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |

## See also

- [Charts](charts.md)
- [Tabs and windows](tabs-and-windows.md)
