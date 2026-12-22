# Workspace

[Feature guide](../FEATURES.md) › Workspace

Arrange the panels the way you work, switch between light and dark, and reach any command from the keyboard. The layout is restored on the next launch.

![The data grid in the dark theme](../screenshots/features/15-dark-theme.png)

## What you can do

- Drag panels between the left and right docks, fold them and resize them.
- Reorder the toolbar.
- Switch between the light and dark themes.
- Dress the app with a background image or GIF, your own fonts and saved app themes.
- Find any command by name in the command palette, or in the native menus.
- Use the app in English or French.

## How to

### Arrange the panels

Drag a panel by its header to the other dock, click the header to fold it, and drag the splitters to resize. The toolbar can be reordered too. The layout and the theme are saved and restored on the next launch, and *View › Reset layout* puts everything back.

### Switch the theme

*View › Toggle light and dark theme*, or the contrast button at the top right. Chart themes are separate: see [Themes and brand kits](themes-and-brand-kits.md).

### Change the appearance

![The appearance dialog over the data grid, with a gradient background behind the workspace and Georgia headings](../screenshots/features/34-appearance.png)

*View › Appearance…* dresses the app itself. Pick a background image or animated GIF to show behind the workspace, then choose how it fits (fill, fit, tile or center), its opacity and its blur. The opacity is capped so that text stays readable. Each text role (interface, headings, table and code) gets its own font, size and weight. Every change shows on the app as you edit; *Cancel* puts back what was there and *Apply* keeps it for the next launches. The background fades into the light or dark theme's own colors, so both modes stay legible.

The bar at the top saves the look as a named app theme. You can rename, duplicate or delete it, and *Import…* and *Export…* share it as a `.json` file. App themes are stored next to chart themes but are listed apart from them.

### Command palette and menus

![The command palette filtered on the word export](../screenshots/features/06-command-palette.png)

*View › Command palette* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) finds any command by typing part of its name and shows its shortcut. The native menus (File, Edit, Data, Chart, Notebook, View, Live, Help) are generated from the same command list and grey out whatever does not apply yet. [Plugin](plugins.md) commands join them. *Help › Open SeraPlot documentation* (<kbd>F1</kbd>) opens the chart library's documentation.

### Change the language

![The workspace in French, with the native menus and the panels translated](../screenshots/features/35-french.png)

Sera Desktop starts in the language of your system when it is English or French, and in English otherwise. *View › Langue : français* switches to French and *Affichage › Language: English* switches back; the native menus, the panels, the dialogs and the messages change at once, with no restart, and the choice is kept for the next launches. The command palette finds a command by its English or its French name. Your data is never translated: column names, values, file names and notebook text stay as they are. Chart method descriptions come from the SeraPlot documentation, which ships in both languages.

Translations live in one dictionary per language, `ui/locales/<id>.json`, keyed by the English text. A key can hold slots such as `{name}`, so `"Opened {name}": "{name} ouvert"` covers every file. Adding a language is one file and one line in the locale registry of `ui/js/core/i18n.js`.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| SeraPlot documentation | <kbd>F1</kbd> |

## See also

- [Keyboard shortcuts](shortcuts.md)
- [Tabs and windows](tabs-and-windows.md)
