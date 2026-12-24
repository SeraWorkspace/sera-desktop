# Chart craft

[Feature guide](../FEATURES.md) › Chart craft

Finish a chart by working on the chart itself: click its title, an axis, the legend, a bar or a note, and change it where it is. Every change is a SeraPlot chart method, so the code you copy draws the same chart.

![Selecting the title of a bar chart, recoloring it, dragging it to the left and annotating a bar](../gifs/chart-craft.gif)

![The craft panel open on the title of a bar chart, with its text, color and size, and the position tools](../screenshots/features/79-chart-craft.png)

## What you can do

- Select the title, the subtitle, either axis or its title, the legend, a mark or an annotation right on the chart.
- Change its text, color, size, angle or side in a small panel beside it.
- Drag the title or the legend, nudge it with the arrow keys, align it on the plot and snap it to a grid.
- Type a note on a bar or a point to annotate it.
- Undo, redo, and reset one element to how SeraPlot draws it.
- Copy the chart as Python, JavaScript, C# or C++ code with every change in it.

## How to

1. Build a chart, then turn on **Craft** in the chart toolbar, or press <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>K</kbd>.
2. Click the element to change. It is outlined, and the craft panel opens on the other side of the chart so it never hides what you are editing.
3. Change a field. The chart is drawn again by SeraPlot with the change.

| Element | What you can change | Chart method |
| --- | --- | --- |
| Title | text, color, size, position, alignment | `title`, `title_color`, `title_size`, `title_offset` |
| Subtitle | text | `subtitle` |
| X and Y axis titles | text | `x_label`, `y_label` |
| X and Y axes | label angle | `axis_label_angle` |
| Legend | side, position | `legend_position`, `legend_offset` |
| Mark | color, note | `highlight`, `callout` |
| Annotation | text, color | `callout` |

Only what the SeraPlot installed with your Python can draw is offered: an element whose method is missing from your version is left out.

### Moving

Drag the title or the legend with the mouse. The arrows of the **Position** group, or the arrow keys, move it by one pixel, ten with <kbd>Shift</kbd>. The alignment buttons put it on the left edge, the center or the right edge of the plot. **Snap to grid** rounds every position to 8 pixels. Dragging never selects text in the app or in the chart.

![A bar annotated from the craft panel, with its note drawn by SeraPlot above it](../screenshots/features/80-chart-craft-mark.png)

### Methods and code

A craft change is a normal chart method. It shows in **Chart methods** in the inspector, where you can turn it off, move it or remove it, and in **Chart as Python code**. Changing the same thing twice updates its method instead of adding another one, and moving adds up. Your methods always win over the app look and the theme.

### Undo and reset

**Undo** and **Redo** in the panel step through craft changes, as do <kbd>Ctrl</kbd> <kbd>Z</kbd> and <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> while craft is on. Typing in a field counts as one change. **Reset this element** removes what was set on the selected element only: resetting the X axis keeps the angle set on the Y axis.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Turn craft on or off | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>K</kbd> |
| Move the selected title or legend | <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd>, with <kbd>Shift</kbd> for 10 pixels |
| Undo, redo | <kbd>Ctrl</kbd> <kbd>Z</kbd>, <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> |
| Reset the selected element | <kbd>Delete</kbd> |
| Clear the selection | <kbd>Esc</kbd> |

## See also

- [Charts](charts.md) for chart methods, zoom, select and annotate.
- [Themes and brand kits](themes-and-brand-kits.md) for the look of every chart at once.
- [Export and copy](export.md) for the chart as code in five languages.
