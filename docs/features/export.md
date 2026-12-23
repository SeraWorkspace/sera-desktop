# Export and copy

[Feature guide](../FEATURES.md) › Export and copy

A chart leaves Sera Desktop as an image, a vector file, an interactive page, an animation, or the code that draws it again in five languages. The data leaves it from the [Data Explorer](data-explorer.md#export-the-data).

![Opening the SeraPlot Python code of a chart, then the export dialog](../gifs/export.gif)

![The export dialog set to a PNG image at 870 by 728 pixels and twice the scale](../screenshots/features/07-export.png)

## What you can do

- Save the chart as PNG, SVG, PDF, HTML, an animated GIF or an MP4 video.
- Get the SeraPlot code that draws the same chart in Python, JavaScript, C#, C++ or Java.
- Copy the chart to the clipboard as an image.
- Turn the chart into Python, edit the code, and open it again as a chart, or bring a chart from a notebook into the studio and send it back.

## Formats

| Format | What you get |
| --- | --- |
| PNG | A bitmap at any width and height, up to 4× scale for print |
| SVG | A vector image with its styles inlined |
| PDF | A vector PDF with selectable text (3D charts are embedded as an image) |
| HTML | A self-contained interactive page |
| Animated GIF | Four seconds at 12 frames per second: the chart's entrance animation, a Pulse chart running, or a 3D chart turning |
| MP4 video | Six seconds of the same at 30 frames per second, encoded as H.264 |
| Python, JavaScript, C#, C++ or Java | The SeraPlot call that draws the same chart: the family, the shaped data, the variant and options, then every enabled method, ready to run against that language's `seraplot` package |

Every format includes the chart's [methods](charts.md#add-methods), its [theme and the brand kit](themes-and-brand-kits.md).

## How to

1. *File › Export chart…* (<kbd>Ctrl</kbd> <kbd>E</kbd>).
2. Pick a format and, for images, the size and scale.
3. Choose where to save. The dialog remembers the last format and size.

To paste the chart in a document or a chat, use *Chart › Copy chart as image* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd>) or the copy button in the toolbar.

## Chart to code and back

![The chart code dialog showing the SeraPlot Python call for a bar chart with value labels](../screenshots/features/36-chart-code.png)

The **Python** button in the chart tools, or *Chart › Chart as Python code…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>G</kbd>), shows the SeraPlot code that draws the current chart: the chart type, its title, the shaped data, the variant and options, then every enabled method. Switch the language to get the same call in JavaScript, C#, C++ or Java, then copy it or save it to a file.

The code stays editable. Change a value, a label or a method and press **Open as chart** (<kbd>Ctrl</kbd> <kbd>Enter</kbd>): the studio reads the call back, opens its data as a new table named after the chart, binds the columns to the chart's roles and restores the type, the title, the variant and the methods, so you keep working with the inspector, the chart tools and the theme studio. *Chart › Chart from Python code…* does the same from code you paste, such as a chart from someone else's notebook. Only literal values can be read back: code that computes the data, such as `df["sales"]`, is reported with its line. Every SeraPlot chart opens back this way: for charts drawn by the library, the longest lists of the same length become the table's columns and the other arguments become the variant's parameters.

With a [notebook](notebooks.md) open, **Add to notebook** puts the code in a new cell that ends with the chart, so running it shows the chart under the cell. In a notebook, the chart button of a cell that calls SeraPlot opens that chart in the studio; after editing it, **Update cell** writes the new code back into the same cell.

## Good to know

- Code exports carry the chart's shaped data, after processes, scripts and grouping, so the code runs on its own without the original file. On very long series it carries the reduced points the chart draws.
- GIF and MP4 are recorded by the app's own web view while the chart plays. MP4 uses its H.264 encoder; on a system without one, the export says *this system cannot record MP4 video*: pick GIF instead.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Export chart | <kbd>Ctrl</kbd> <kbd>E</kbd> |
| Copy chart as image | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd> |
| Chart as Python code | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>G</kbd> |
| Export data | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd> |

## See also

- [Data Explorer](data-explorer.md#export-the-data) to export rows, also as an Excel workbook
- [Grid](grid-and-profiles.md#select-and-copy-cells) to copy cells for Excel
- [Notebooks](notebooks.md) to run the generated code
- [Scripts](scripts.md#save-the-result) to write the result of a pipeline
