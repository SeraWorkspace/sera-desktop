# Presentation

[Feature guide](../FEATURES.md) › Presentation

Present your charts and your dashboard full screen, one slide at a time, without leaving the app or exporting anything.

![Presenting a line chart, a bar chart, a pie chart and the dashboard full screen, one slide after the other](../gifs/presentation.gif)

![The dashboard presented full screen, with the slide title, the slide count and the navigation dots](../screenshots/features/37-presentation.png)

## What you can do

- Walk through every chart open in a tab, then the dashboard, full screen.
- Move between slides with the keyboard, the arrows or the dots.
- Keep everything live: each slide is drawn by SeraPlot at the size of the screen, with its theme, brand kit and methods.

## How to

### Start and end

*View › Present* (<kbd>F5</kbd>), or **Present** in the toolbar, opens the first slide and switches the window to full screen. <kbd>Esc</kbd>, <kbd>F5</kbd> again or the × at the bottom ends the presentation and puts the window back.

### The slides

Every [tab](tabs-and-windows.md) that holds a chart is a slide, in the order of the tabs, titled with the chart's title and showing its type and dataset under it. When the [dashboard](dashboards.md) has charts, it comes as one slide that keeps its layout, each chart redrawn at its share of the screen. Each [notebook output pinned to the dashboard](notebooks.md#pin-outputs-to-the-dashboard) then gets a slide of its own, titled with the first line of its cell, with the output of the cell's last run.

### Move around

| Key | Goes to |
| --- | --- |
| <kbd>→</kbd>, <kbd>↓</kbd>, <kbd>Page Down</kbd>, <kbd>Space</kbd>, <kbd>Enter</kbd> | Next slide |
| <kbd>←</kbd>, <kbd>↑</kbd>, <kbd>Page Up</kbd>, <kbd>Backspace</kbd> | Previous slide |
| <kbd>Home</kbd> / <kbd>End</kbd> | First / last slide |

The bar at the bottom fades out while you present and comes back under the pointer: the arrows step through the slides and each dot jumps to one.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Present / end the presentation | <kbd>F5</kbd> |
| End the presentation | <kbd>Esc</kbd> |

## See also

- [Dashboards](dashboards.md)
- [Tabs and windows](tabs-and-windows.md)
- [Export and copy](export.md) to share a chart as a file
