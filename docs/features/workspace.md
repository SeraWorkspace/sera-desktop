# Workspace

[Feature guide](../FEATURES.md) › Workspace

Arrange the panels the way you work, switch between light and dark, and reach any command from the keyboard. The layout is restored on the next launch.

![The Appearance dialog: naming a theme, adding a background image, raising its opacity and setting the headings font and size, with the app changing behind it](../gifs/workspace.gif)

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

*View › Toggle light and dark theme*, or the contrast button at the top right. The dark theme is graphite ink, the light theme warm drafting paper, and both share one brass accent for primary actions, focus and selection. The interface is set in IBM Plex Sans and code in IBM Plex Mono, both bundled with the app, with figures that line up in the grid and the stats. Chart themes are separate: see [Themes and brand kits](themes-and-brand-kits.md).

### Change the appearance

*View › Appearance…* changes the accent, the surface colors, the density, the fonts and a background picture or GIF behind the whole window, with presets, a contrast check and app themes you can share. See [Appearance](appearance.md).

### Command palette and menus

![The command palette filtered on the word export](../screenshots/features/06-command-palette.png)

*View › Command palette* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>) finds any command by typing part of its name and shows its shortcut. The native menus (File, Edit, Data, Chart, Notebook, View, Live, Help) are generated from the same command list and grey out whatever does not apply yet. [Plugin](plugins.md) commands join them. *Help › Open SeraPlot documentation* (<kbd>F1</kbd>) opens the chart library's documentation.

### Change the language

Sera Desktop starts in the language of your system when it is English or French, and in English otherwise. *View › Langue : français* switches to French and *Affichage › Language: English* switches back; the native menus, the panels, the dialogs and the messages change at once, with no restart, and the choice is kept for the next launches. The command palette finds a command by its English or its French name. Your data is never translated: column names, values, file names and notebook text stay as they are. Chart method descriptions come from the SeraPlot documentation, which ships in both languages.

Translations live in one dictionary per language, `ui/locales/<id>.json`, keyed by the English text. A key can hold slots such as `{name}`, so `"Opened {name}": "{name} ouvert"` covers every file. Adding a language is one file and one line in the locale registry of `ui/js/core/i18n.js`.

## Good to know

- The layout, the theme, the appearance and the shortcuts are kept in the app's settings folder. Set `SERA_DESKTOP_CONFIG` to another folder to run Sera Desktop with separate settings, for example from a USB stick.
- Chart themes and app themes are separate. Charts follow the app's colors on screen and in exports unless the look is set to keep SeraPlot's own colors; see [Appearance](appearance.md).

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| SeraPlot documentation | <kbd>F1</kbd> |

## See also

- [Keyboard shortcuts](shortcuts.md)
- [Tabs and windows](tabs-and-windows.md)
