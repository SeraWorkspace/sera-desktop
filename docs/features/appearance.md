# Appearance

[Feature guide](../FEATURES.md) › Appearance

*View › Appearance…* dresses the app itself: the mode and accent, the color of each surface, the corners and density, a picture or animated GIF behind the whole window, and the fonts. Every change shows on the app as you edit, a contrast check warns about text that gets hard to read, and the look can be saved, shared as a file and restored on the next launch.

![Loading the Harbor, Paper, Terminal and Atelier presets, then changing the accent and the density while the chart behind follows](../gifs/appearance.gif)

![The appearance dialog with the Harbor preset and a contour-line picture showing through the panels](../screenshots/features/34-appearance.png)

## What you can do

- Start from a preset (Graphite, Paper, Harbor, Terminal, Atelier) or from the default look.
- Pick light or dark for this look, an accent for buttons, focus, selection and chart highlights, and whether the charts follow the app's colors on screen only or in exports too.
- Give the toolbar, the sidebar, the workspace, the inspector and the status bar their own color, and their own opacity over a background picture.
- Set the corner radius and the density (compact, regular, comfortable).
- Put a PNG, JPEG, GIF, WebP, AVIF or SVG picture behind the shell, and set how it fits, where it sits, its strength, blur, brightness and saturation, and how opaque the panels stay over it.
- Choose a font, size and weight for the interface, the headings, the table and the code, and scale all the text at once.
- Reset one section without touching the others.
- Save the look as a named app theme, rename, duplicate or delete it, and export or import it as a `.json` file that carries its picture.

## How to

### Put a picture behind the app

![The chart workspace with the picture behind the toolbar, the docks and the stage, and the bar chart drawn on the app's own colors](../screenshots/features/34-appearance-shell.png)

1. *View › Appearance…*, then *Choose…* under **Background picture**.
2. Pick an image or an animated GIF. It shows at once behind the toolbar, the docks, the workspace and the status bar.
3. Use **Panels opacity** to decide how much of it shows through: 100 % hides it, lower values let more of it in. **Strength**, **Blur**, **Brightness** and **Saturation** tone the picture itself.
4. *Apply*. The picture is copied into the `pictures` folder next to your settings, so it stays even if the original file moves, and it comes back on the next launch.

Menus, dialogs, toasts and sticky table headers stay solid over the picture, so they never become see-through.

![The app in a dark theme named Alaya, with a picture backdrop behind the panels](../screenshots/features/78-appearance-alaya.png)

### Color the surfaces

Under **Surfaces**, each row is one part of the window. A color repaints that surface and everything inside it, and the text on it switches to light or dark ink by itself. The opacity column applies when a picture is set: it lets one surface, for example the workspace, show more of the picture than the docks.

### Check the contrast

The line under the editors lists every surface whose text, muted text or accent falls under the WCAG contrast it needs (4.5:1 for text, 3:1 for muted text and the accent), the buttons whose label is too faint on the accent, and the surfaces where the picture shows through more than half. When nothing is listed, every surface reads well.

### Share a look

Name it in the bar at the top and press *Save*; the **⋯** menu holds *Rename*, *Duplicate*, *Import…*, *Export…* and *Delete*. An exported file embeds its background picture, so whoever imports it gets the same look. The presets are listed first in *Saved themes…*: load one, change it and save it under your own name.

## Good to know

- App themes and chart themes are separate files in the same `themes` folder, listed apart. A chart theme or brand kit with its own background wins over the app's colors.
- **Charts** decides where the app's colors reach the charts. *Follow the app on screen*, the default, draws the chart stage, dashboard tiles and the theme studio preview on the surface color with a matching title ink, and SeraPlot's legibility pass keeps the axis labels readable; PNG, SVG, PDF and HTML exports and the generated code keep SeraPlot's own colors. *Follow the app on screen and in exports* carries the app's colors into the exports and the code as `set_bg` and `title_color` calls. *Keep SeraPlot's own colors* draws every chart as SeraPlot would on its own.
- The mode set in a look wins over the toolbar's contrast button; pressing the button while such a look is in use updates the look.
- Font names can be typed freely: any font installed on the system works, and the list suggests common ones. IBM Plex Sans and IBM Plex Mono ship with the app.
- Sizes go from 8 to 32 px, the text scale from 80 to 140 %, the radius from 0 to 12 px and the blur up to 24 px. Pictures up to 48 MB are accepted.

## See also

- [Workspace](workspace.md) for the panels, the light and dark toggle and the language
- [Themes and brand kits](themes-and-brand-kits.md) for chart themes
