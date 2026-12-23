# Chart catalog

[Feature guide](../FEATURES.md) › Chart catalog

Every chart family and every variant of the SeraPlot installed with your Python, in 2D, in 3D and on maps, pictured by SeraPlot itself. The catalog is the quickest way to see how much SeraPlot can draw and to pick the right chart for your data.

![Scrolling the gallery of SeraPlot pictures, switching between 2D, 3D and maps, opening the pie and going through its variants, then finding the treemap by name](../gifs/chart-catalog.gif)

## What you can do

- See every chart family as a card: a picture drawn by SeraPlot from its own demo data, with the name under it.
- Open a family to see all its variants the same way, and switch between them with a click.
- Narrow the gallery to **2D**, **3D** or **Map** charts.
- Search by chart name, variant or alias; the search narrows the variants too.
- Fold the **Type** and **Variants** galleries, or drag them taller or shorter; the app remembers both.

## The gallery

| 2D | 3D | Maps |
| --- | --- | --- |
| ![The 2D chart families of SeraPlot as pictures, with the bar chart and its variants](../screenshots/features/48-catalog-2d.png) | ![The 3D chart families of SeraPlot as pictures, with the 3D bar chart and its variants](../screenshots/features/49-catalog-3d.png) | ![The map families of SeraPlot as pictures, with a choropleth and its variants](../screenshots/features/50-catalog-map.png) |

![The pie chart and its variants as SeraPlot pictures](../screenshots/features/51-catalog-variants.png)

Each picture is the real chart, drawn by the same SeraPlot that draws your data, from the example SeraPlot ships for that variant. A variant without an example of its own is drawn from sample data built from its parameters. The pictures are bare (no title, axes, legend, grid, labels or background) so you compare the marks, and they follow the app's light or dark theme. 3D charts are pictured as a still frame of their scene, and maps from their region demo.

## How to

### Browse the catalog

1. Switch to **Chart** mode with a dataset open. The **Type** gallery sits at the top of the **Inspector**.
2. Scroll the gallery, or click **2D**, **3D** or **Map** to see one kind. Cards that fit the columns of the dataset carry a dot.
3. Click a card to draw your data with that chart. The **Variants** gallery under it pictures every variant of the family; click one to switch to it.
4. Use the arrow keys to move between cards.

### Search

Type in the search box above the gallery: it matches chart names, variant names and their aliases, so *donut*, *bivariate* or *stacked* finds the families that offer them, and the **Variants** gallery keeps only the matching variants.

## Where the catalog comes from

Nothing in the catalog is written by hand. The app asks the `seraplot` package of your Python for its chart registry, its demos, its documentation and its chart methods, and builds the catalog in Rust from them. When your Python has no SeraPlot, it reads the wheel of the latest [Sera-workspace release](https://github.com/SeraWorkspace/Sera-workspace/releases/latest), and without Python at all, the registry of the engine bundled with the app. The line under the search names the SeraPlot in use, such as *SeraPlot 2.8.9 · .venv*; click it to pick another one (see [Choose the SeraPlot library](charts.md#choose-the-seraplot-library)).

A family or variant that your SeraPlot has and the engine bundled with the app does not is pictured by your own SeraPlot, in the Python process the app keeps warm for charts.

Pictures are drawn when their card scrolls into view, a few at a time in the background, and kept in the app's settings folder for that SeraPlot version and theme. Opening the catalog again and scrolling back are instant. Updating SeraPlot brings its new families and variants to the catalog and draws their pictures again.

## See also

- [Charts](charts.md) to bind columns, set parameters and add chart methods
- [3D charts](3d-charts.md)
