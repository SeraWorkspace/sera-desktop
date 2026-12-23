# Languages

[Feature guide](../FEATURES.md) › Languages

Sera Desktop speaks English and French. The whole app switches at once, menus included, without a restart, and your data stays exactly as it is.

![Switching the app to French from the command palette, then back to English](../gifs/languages.gif)

![The chart view in French: Données, Graphique and Tableau de bord in the toolbar, the Traitements and Scripts panels, and the chart types listed as Aire and Barres](../screenshots/features/52-languages.png)

## What you can do

- Use the app in English or French.
- Switch at any time, with no restart; the choice is kept for the next launches.
- Find a command in the palette by its English or its French name.
- Read the chart method descriptions in either language, from the SeraPlot documentation.

## How to

1. Open *View › Langue : français* to switch to French.
2. Open *Affichage › Language: English* to switch back.

The same commands are in the [command palette](workspace.md#command-palette-and-menus): type `français` or `english` and press <kbd>Enter</kbd>. The native menus, the panels, the dialogs, the messages and the chart type names change at once.

On its first launch, Sera Desktop starts in the language of your system when it is English or French, and in English otherwise.

### What is translated

Everything the app writes is translated. Nothing you bring is: column names, values, file names, dataset names, scripts and notebook text stay as they are. Chart method descriptions come from the SeraPlot documentation, which ships in both languages.

### Adding a language

Translations live in one dictionary per language, `ui/locales/<id>.json`, keyed by the English text. A key can hold slots such as `{name}`, so `"Opened {name}": "{name} ouvert"` covers every file. Adding a language is one file and one line in the locale registry of `ui/js/core/i18n.js`.

## Good to know

- A text missing from a dictionary shows in English, so a partial translation never breaks the app.
- The language is kept with the app's settings, next to the layout and the theme.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette, then `français` or `english` | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |

## See also

- [Workspace](workspace.md)
- [Keyboard shortcuts](shortcuts.md)
