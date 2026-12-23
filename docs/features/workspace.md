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

![The appearance dialog over the data grid, with a gradient background behind the workspace and Georgia headings](../screenshots/features/34-appearance.png)

*View › Appearance…* dresses the app itself. Under **Background**, choose an image or animated GIF to show behind the workspace (a thumbnail shows the one in use), then how it fits (fill, fit, tile or center), its opacity and its blur, each slider showing its value. The opacity is capped so that text stays readable. Under **Type**, a small table gives each text role (interface, headings, table and code) its own font, size and weight on one row; empty sizes stay automatic. Every change shows on the app as you edit; *Cancel* puts back what was there and *Apply* keeps it for the next launches. The background fades into the light or dark theme's own colors, so both modes stay legible.

The bar at the top saves the look as a named app theme. You can rename, duplicate or delete it, and *Import…* and *Export…* share it as a `.json` file. App themes are stored next to chart themes but are listed apart from them.

### Command palette and menus

![The command palette filtered on the word export](../screenshots/features/06-command-palette.png)

*View › Command palette* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) finds any command by typing words from its name or its menu, in any order (`export png`, `data find`), and shows its menu and its shortcut. <kbd>Escape</kbd> closes it and every other dialog, wherever the focus is. The native menus (File, Edit, Data, Chart, Notebook, View, Live, Help) are generated from the same command list and grey out whatever does not apply yet. [Plugin](plugins.md) commands join them. *Help › Open SeraPlot documentation* (<kbd>F1</kbd>) opens the chart library's documentation.

### Change the language

Sera Desktop starts in the language of your system when it is English or French, and in English otherwise. *View › Langue : français* switches to French and *Affichage › Language: English* switches back; the native menus, the panels, the dialogs and the messages change at once, with no restart, and the choice is kept for the next launches. The command palette finds a command by its English or its French name. Your data is never translated: column names, values, file names and notebook text stay as they are. Chart method descriptions come from the SeraPlot documentation, which ships in both languages.

Translations live in one dictionary per language, `ui/locales/<id>.json`, keyed by the English text. A key can hold slots such as `{name}`, so `"Opened {name}": "{name} ouvert"` covers every file. Adding a language is one file and one line in the locale registry of `ui/js/core/i18n.js`.

## Good to know

- The background opacity goes from 5 to 60 % and the blur up to 20 px; font sizes go from 8 to 32 px.
- The layout, the theme, the appearance and the shortcuts are kept in the app's settings folder. Set `SERA_DESKTOP_CONFIG` to another folder to run Sera Desktop with separate settings, for example from a USB stick.
- Chart themes and app themes are separate: changing the app's look never changes how charts are exported.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| Data, chart, dashboard | <kbd>Ctrl</kbd> <kbd>1</kbd>, <kbd>Ctrl</kbd> <kbd>2</kbd>, <kbd>Ctrl</kbd> <kbd>3</kbd> |
| SeraPlot documentation | <kbd>F1</kbd> |

## See also

- [Keyboard shortcuts](shortcuts.md)
- [Tabs and windows](tabs-and-windows.md)
