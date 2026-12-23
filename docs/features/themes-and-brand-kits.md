# Themes and brand kits

[Feature guide](../FEATURES.md) › Themes and brand kits

The theme studio is a visual editor for the look of a chart, with a live preview. Themes can be saved for yourself, stored in a project or shared as a file, and a brand kit puts your palette, font and logo on every chart.

![Building a chart theme: three palette colors, Georgia as the font and gridlines, with the preview redrawing](../gifs/themes-and-brand-kits.gif)

![The theme studio with a three-color palette, the Georgia font and gridlines, and a live preview of the bar chart](../screenshots/features/31-theme-studio.png)

## What you can do

- Edit the color palette, the font, the text and title sizes, the title color, the background, the gridlines and the entrance animation's duration.
- See the current chart redrawn with the draft as you edit.
- Save themes for yourself or inside a project, export them to a file and import other people's.
- Turn a theme into a brand kit with a logo, applied to every chart in every tab, export and project.

## How to

### Edit a theme

*Chart › Theme studio…*, or *Open the theme studio…* in the Inspector's **Style** section, opens the studio. Add, change or remove swatches, pick the font and sizes, and watch the preview on the right. *Apply* keeps the theme on the chart, *Reset* clears it.

The theme is saved with the chart in tabs and projects, applies before the chart's own [methods](charts.md#add-methods), and is used by every [export](export.md), including the code export.

### Save and share themes

Name the theme in the bar at the top of the studio, then press *Save*; the other actions sit in the **⋯** menu next to it:

| Action | What it does |
| --- | --- |
| *Save* | Keeps it as a JSON file in the `themes` folder next to your settings, available in every project |
| *Save in project* | Stores it inside the current `.sera` project, so it travels with it |
| *Saved themes…* | Lists both kinds and loads one into the editor |
| *Export…* | Writes the theme to any JSON file to send to someone |
| *Import…* | Adds such a file to your themes |
| *Delete* | Removes the selected theme |

### Use a brand kit

1. Switch the kind at the top of the studio to *Brand kit*.
2. Pick the colors and the font, and choose a logo image (PNG, JPEG, SVG or WebP).
3. Press *Use as brand kit*.

![The theme studio set to a brand kit named Harbor, with a teal, amber and crimson palette, the Georgia font and the Harbor logo in the corner of the preview](../screenshots/features/40-brand-kit.png)

From then on every chart, in every tab, export and project, draws with the kit's palette and font, with the logo in its top-right corner, under any chart theme of its own. Brand kits are saved, shared and imported like themes, the kit in use is remembered between launches, and *Stop using the brand kit* turns it off.

![A bar chart in a new tab drawn with the Harbor brand kit: its palette, its font and its logo in the top-right corner](../screenshots/features/41-brand-kit-chart.png)

## Good to know

- A theme is a list of SeraPlot chart methods (`palette`, `set_font_size`, `title_size`, `title_color`, `set_bg`, `gridlines`, `animate`, and `add_media` for a brand kit's logo), so a themed chart exported as code carries the same calls and looks the same outside the app.
- Fields left on *Default* add no method: the chart keeps SeraPlot's own default for them.
- On screen, a chart without its own background is drawn on the app's colors (see [Appearance](appearance.md)); exports and the generated code keep SeraPlot's own colors unless the app look opts in. A theme or brand kit that sets a background always wins.
- A brand kit sits under any chart theme: a chart with its own theme keeps the theme's choices and takes the rest, logo included, from the kit.

## Shortcuts

The theme studio has no default shortcut; give it one in [Keyboard shortcuts](shortcuts.md).

## See also

- [Appearance](appearance.md) for the app's own look, and charts that follow it
- [Charts](charts.md)
