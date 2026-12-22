# Workspace

[Feature guide](../FEATURES.md) › Workspace

Arrange the panels the way you work, switch between light and dark, and reach any command from the keyboard. The layout is restored on the next launch.

![The data grid in the dark theme](../screenshots/features/15-dark-theme.png)

## What you can do

- Drag panels between the left and right docks, fold them and resize them, side to side and top to bottom.
- Switch between the data, the chart and the dashboard from the keyboard.
- Reorder the toolbar.
- Switch between the light and dark themes.
- Find any command by name in the command palette, or in the native menus.

## How to

### Arrange the panels

Drag a panel by its header to the other dock, click the header to fold it, and drag the splitters to resize: the one beside a dock sets its width, the thin line between two panels of a dock shares the height between them. Double-click a splitter to give it back its default size. The toolbar can be reordered too. The layout, the panel heights and the theme are saved and restored on the next launch, and *View › Reset layout* puts everything back.

### Switch views

The **Data**, **Chart** and **Dashboard** switch in the toolbar shows each view's shortcut in its tooltip: <kbd>Ctrl</kbd> <kbd>1</kbd>, <kbd>Ctrl</kbd> <kbd>2</kbd> and <kbd>Ctrl</kbd> <kbd>3</kbd>.

### Switch the theme

*View › Toggle light and dark theme*, or the contrast button at the top right. Chart themes are separate: see [Themes and brand kits](themes-and-brand-kits.md).

### Command palette and menus

![The command palette filtered on the word export](../screenshots/features/06-command-palette.png)

*View › Command palette* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) finds any command by typing words from its name or its menu, in any order (`export png`, `data find`), and shows its menu and its shortcut. <kbd>Escape</kbd> closes it and every other dialog, wherever the focus is. The native menus (File, Edit, Data, Chart, Notebook, View, Live, Help) are generated from the same command list and grey out whatever does not apply yet. [Plugin](plugins.md) commands join them. *Help › Open SeraPlot documentation* (<kbd>F1</kbd>) opens the chart library's documentation.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| Data, chart, dashboard | <kbd>Ctrl</kbd> <kbd>1</kbd>, <kbd>Ctrl</kbd> <kbd>2</kbd>, <kbd>Ctrl</kbd> <kbd>3</kbd> |
| SeraPlot documentation | <kbd>F1</kbd> |

## See also

- [Keyboard shortcuts](shortcuts.md)
- [Tabs and windows](tabs-and-windows.md)
