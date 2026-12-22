# Export and copy

[Feature guide](../FEATURES.md) › Export and copy

A chart leaves Sera Desktop as an image, a vector file, an interactive page, an animation, or the code that draws it again in five languages. The data leaves it from the [Data Explorer](data-explorer.md#export-the-data).

![The export dialog set to a PNG image at 870 by 728 pixels and twice the scale](../screenshots/features/07-export.png)

## What you can do

- Save the chart as PNG, SVG, PDF, HTML, an animated GIF or an MP4 video.
- Get the SeraPlot code that draws the same chart in Python, JavaScript, C#, C++ or Java.
- Copy the chart to the clipboard as an image.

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

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Export chart | <kbd>Ctrl</kbd> <kbd>E</kbd> |
| Copy chart as image | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd> |
| Export data | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd> |

## See also

- [Data Explorer](data-explorer.md) to export rows
- [Scripts](scripts.md#save-the-result) to write the result of a pipeline
