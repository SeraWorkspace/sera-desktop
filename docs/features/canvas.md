# Canvas

[Feature guide](../FEATURES.md) › Canvas

Lay the whole project out on an infinite surface: datasets, the steps that reshape them, their charts, the notebook cells that feed them and your own notes, as cards linked by where their data comes from.

![Panning and zooming the canvas of a project, moving a chart card and adding a note](../gifs/canvas.gif)

![The canvas with a dataset linked to its script step, its process and two SeraPlot charts, and a note beside them](../screenshots/features/81-canvas.png)

## What you can do

- See every open dataset with its live row and column counts, then its script steps and processes in the order they run, then the charts drawn from it.
- See the notebook cells that produce a live dataset, linked to it.
- Write notes anywhere and keep them with the project.
- Pan, zoom and move cards freely; new cards find their own place by lineage.
- Open any card where it lives with a double-click.
- Keep hundreds of cards: the canvas only draws what is on screen.

## How to

1. Open a dataset, add steps, processes and charts as usual.
2. Switch to **Canvas** in the toolbar, or press <kbd>Ctrl</kbd> <kbd>5</kbd>.
3. Drag the background to pan, turn the wheel to zoom around the pointer, and drag a card by its title to move it.

### Cards and links

| Card | Shows | Double-click opens |
| --- | --- | --- |
| Dataset | its name, rows and columns, live | the data grid |
| Script step | its name, dimmed when turned off | the script editor |
| Process | what it keeps or drops, dimmed when turned off | the processes |
| Chart | the chart, drawn by SeraPlot | its chart tab |
| Notebook cell | the notebook and the variable it publishes | the notebook |
| Note | your text | |

The lines follow the data: a notebook cell into the dataset it produces, the dataset into its first step, each step into the next, the last one into the charts. When something changes, its card changes with it: a new process appears in the chain, a chart is drawn again, the row count follows the filters.

### Arranging

Cards are laid out by their depth in the lineage, in columns from left to right. A card you move stays where you put it, and the others flow around it. **Arrange by lineage** in the canvas toolbar lays every card out again, except notes. **Fit everything** brings all the cards into view.

![The same canvas zoomed out, each card reduced to its title so a large project stays readable](../screenshots/features/82-canvas-far.png)

### Notes

**Add a note** in the canvas toolbar, or double-click the background, adds a note where you are. Type in it, move it like any card, and remove it with its cross.

### Saved with the project

Card positions, notes and the view are saved in the `.sera` project and in the crash-recovery snapshot. When the project is opened again, each card finds its dataset, even if the datasets open in another order.

### Large projects

Only the cards on screen and one screen around them are in the page, and charts are drawn only when they are large enough to read. Zoomed far out, cards show their titles only, so a canvas of hundreds of cards pans and zooms smoothly. Panning and zooming never select text.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Show the canvas | <kbd>Ctrl</kbd> <kbd>5</kbd> |
| Pan | Drag the background, or <kbd>←</kbd> <kbd>→</kbd> <kbd>↑</kbd> <kbd>↓</kbd> (<kbd>Shift</kbd> for larger steps) |
| Zoom | Mouse wheel, or <kbd>+</kbd> and <kbd>-</kbd> |
| Fit everything | <kbd>0</kbd> |
| Add a note | Double-click the background, or **Add a note to the canvas** in the command palette |

## See also

- [Dashboards](dashboards.md) to pin charts to a snapping grid.
- [Pipeline visualizer and data debugger](pipelines.md) for the operations inside a script or notebook.
- [Projects and recovery](projects-and-recovery.md) for `.sera` projects.
