# GeoJSON and maps

[Feature guide](../FEATURES.md) › GeoJSON and maps

Open a GeoJSON file and put its features on a map: points where they are, polygons with their own outlines, each one coloured or sized by a value you pick. The maps are drawn by SeraPlot.

![Opening a GeoJSON file of cities and drawing it as a choropleth with every city placed on the map](../gifs/geojson.gif)

![A choropleth of a GeoJSON file of cities: each city placed at its coordinates and sized by its population, on land drawn in the app's colors](../screenshots/features/53-geojson.png)

## What you can do

- Open a `.geojson` file as a table with one row per feature and its properties as columns.
- Draw points, or a CSV with longitude and latitude columns, at their own coordinates.
- Draw polygons and lines with their own shapes, coloured by a value.
- Colour SeraPlot's built-in countries and regions by matching their names or codes.
- Keep the map land and borders in the colors of the app, light or dark.

## How to

1. Open the file with **Open** or drag it onto the window. Each feature becomes a row with:
   - its `id`;
   - every property as its own column;
   - the `geometry` type (`Point`, `Polygon`, `LineString` and the others);
   - the `longitude` and `latitude` of its centre;
   - a `shape` column for polygons and lines, holding the geometry itself.
2. Switch to **Chart**. The map charts that fit the file are marked *fits* in the chart types.
3. Pick a map and bind the columns in the inspector, or keep the columns the app bound for you.

### Points

A file of points, or any table with `longitude` and `latitude` columns (`lon`, `lng`, `lat` and the plural forms work too), goes on a map at its own coordinates:

- **Bubble map** uses a variant that places latitudes and longitudes. Its hexagons gather nearby points, darker where there are more of them.
- **Choropleth** adds a layer of points over the countries. Each point is named by the *Labels* column and sized by the *Values* column. Countries whose name or code is in *Labels* are coloured too.

Once columns are bound, the chart shows only your data. The library's example data only fills a chart that has no column bound yet.

### Polygons and lines

A **Choropleth** of a file of polygons draws each feature with its own outline, wherever it is in the world. The *Labels* column names the features, and the *Values* column colours them on a scale from low to high. Hover a shape to read its name and value.

When *Labels* holds country names or codes, or the regions of another map chosen in *Map*, SeraPlot colours its own regions as well.

### Colors

The land, the borders and the sea of the globe projections (the *orthographic* choropleth, the *globe* bubble map) follow the app's look, so a map is never a dark block on a light workspace. The colors that carry your values stay SeraPlot's. A chart method you set yourself, such as a palette or your own CSS, always wins. Exports keep SeraPlot's own colors unless the [appearance](appearance.md) asks exports to follow the app.

## Good to know

- Features with no geometry stay in the table with empty coordinates and are left off the map.
- The `shape` column is plain GeoJSON text. Hide it with a [process](processes.md) if you do not need it in the grid.
- A file without any features does not open, and the app says it is empty.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Open a file | <kbd>Ctrl</kbd> <kbd>O</kbd> |
| Search the chart types | Type in the search box above the chart types |

## See also

- [Opening data](opening-data.md)
- [Charts](charts.md)
- [Chart catalog](chart-catalog.md)
- [Appearance](appearance.md)
