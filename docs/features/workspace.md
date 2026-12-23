# Workspace

[Feature guide](../FEATURES.md) › Workspace

Arrange the panels the way you work, switch between light and dark, and reach any command from the keyboard. The layout is restored on the next launch.

![The Appearance dialog: naming a theme, adding a background image, raising its opacity and setting the headings font and size, with the app changing behind it](../gifs/workspace.gif)

![The data grid in the dark theme](../screenshots/features/15-dark-theme.png)

## What you can do

- Drag panels between the left and right docks, fold them and resize them, side to side and top to bottom.
- Switch between the data, the chart and the dashboard from the keyboard.
- Reorder the toolbar.
- Switch between the light and dark themes.
- Dress the app with a background image or GIF, your own fonts and saved app themes.
- Find any command by name in the command palette, or in the native menus.
- Use the app in English or French.

## How to

### Arrange the panels

Drag a panel by its header to the other dock, click the header to fold it, and drag the splitters to resize: the one beside a dock sets its width, the thin line between two panels of a dock shares the height between them. Double-click a splitter to give it back its default size. The toolbar can be reordered too. The layout, the panel heights and the theme are saved and restored on the next launch, and *View › Reset layout* puts everything back.

### Switch views

The **Data**, **Chart** and **Dashboard** switch in the toolbar shows each view's shortcut in its tooltip: <kbd>Ctrl</kbd> <kbd>1</kbd>, <kbd>Ctrl</kbd> <kbd>2</kbd> and <kbd>Ctrl</kbd> <kbd>3</kbd>.

### Switch the theme

*View › Toggle light and dark theme*, or the contrast button at the top right. The dark theme is graphite ink, the light theme warm drafting paper, and both share one brass accent for primary actions, focus and selection. The interface is set in IBM Plex Sans and code in IBM Plex Mono, both bundled with the app, with figures that line up in the grid and the stats. Chart themes are separate: see [Themes and brand kits](themes-and-brand-kits.md).

### Change the appearance

*View › Appearance…* changes the accent, the surface colors, the density, the fonts and a background picture or GIF behind the whole window, with presets, a contrast check and app themes you can share. See [Appearance](appearance.md).

### Command palette and menus

![The command palette filtered on the word export](../screenshots/features/06-command-palette.png)

*View › Command palette* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) finds any command by typing words from its name or its menu, in any order (`export png`, `data find`), and shows its menu and its shortcut. <kbd>Escape</kbd> closes it and every other dialog, wherever the focus is. The native menus (File, Edit, Data, Chart, Notebook, View, Live, Help) are generated from the same command list and grey out whatever does not apply yet. [Plugin](plugins.md) commands join them. *Help › Open SeraPlot documentation* (<kbd>F1</kbd>) opens the chart library's documentation.

### Change the language

*View › Langue : français* switches the whole app to French and *Affichage › Language: English* switches it back, at once and without a restart. See [Languages](languages.md).

## Good to know

- The layout, the theme, the appearance and the shortcuts are kept in the app's settings folder. Set `SERA_DESKTOP_CONFIG` to another folder to run Sera Desktop with separate settings, for example from a USB stick.
- Chart themes and app themes are separate. Charts follow the app's colors on screen, while exports keep SeraPlot's own colors unless the look opts in; see [Appearance](appearance.md).

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| Data, chart, dashboard | <kbd>Ctrl</kbd> <kbd>1</kbd>, <kbd>Ctrl</kbd> <kbd>2</kbd>, <kbd>Ctrl</kbd> <kbd>3</kbd> |
| SeraPlot documentation | <kbd>F1</kbd> |

## See also

- [Keyboard shortcuts](shortcuts.md)
- [Tabs and windows](tabs-and-windows.md)
- [Languages](languages.md)
