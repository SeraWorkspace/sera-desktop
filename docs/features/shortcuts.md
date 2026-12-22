# Keyboard shortcuts

[Feature guide](../FEATURES.md) › Keyboard shortcuts

Every command can be bound to a key. Shortcuts are written for Windows and Linux; on macOS, <kbd>Ctrl</kbd> is <kbd>Cmd</kbd>.

![The keyboard shortcuts dialog listing every command grouped by menu with its keycaps](../screenshots/features/12-shortcuts.png)

## Change a shortcut

*View › Keyboard shortcuts…* lists every command, grouped by menu, with its keys drawn as keycaps. Type in the filter to narrow the list; every word must match the command, its menu or its id. Click a shortcut and press new keys to rebind it, press <kbd>Backspace</kbd> to leave the command without one, or hover a command without a shortcut and click **Add**. A changed shortcut shows a reset button that restores its default, and the footer counts how many you changed. A key already used elsewhere is refused with the name of the command that owns it. Changes apply at once to the palette, the toolbar hints and the native menus, and **Reset** restores the defaults.

## Default shortcuts

| Area | Command | Default |
| --- | --- | --- |
| File | Open dataset or project | <kbd>Ctrl</kbd> <kbd>O</kbd> |
| File | Open from URL | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd> |
| File | Save project / Save as | <kbd>Ctrl</kbd> <kbd>S</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd> |
| File | Export chart | <kbd>Ctrl</kbd> <kbd>E</kbd> |
| File | New window | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| Edit | Undo / Redo a process change | <kbd>Ctrl</kbd> <kbd>Z</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Z</kbd> |
| Data | Find in table | <kbd>Ctrl</kbd> <kbd>F</kbd> |
| Data | Run scripts | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd> |
| Data | Export data | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>E</kbd> |
| Chart | New chart | <kbd>Ctrl</kbd> <kbd>N</kbd> |
| Chart | Copy chart as image | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>C</kbd> |
| Chart | Reset the 3D camera | <kbd>Ctrl</kbd> <kbd>0</kbd> |
| Chart | Pin chart to the dashboard | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |
| Notebook | Run all cells | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd> |
| View | Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| View | Data view / Chart view / Dashboard | <kbd>Ctrl</kbd> <kbd>1</kbd> / <kbd>Ctrl</kbd> <kbd>2</kbd> / <kbd>Ctrl</kbd> <kbd>3</kbd> |
| View | New tab / Close tab | <kbd>Ctrl</kbd> <kbd>T</kbd> / <kbd>Ctrl</kbd> <kbd>W</kbd> |
| View | Next / Previous tab | <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>Ctrl</kbd> <kbd>PageUp</kbd> |
| Help | SeraPlot documentation | <kbd>F1</kbd> |

## Keys in context

These keys work where you are and are not rebindable:

| Where | Key | Does |
| --- | --- | --- |
| Anywhere outside a text field | <kbd>Ctrl</kbd> <kbd>V</kbd> | Paste a table as a new dataset |
| SQL query field | <kbd>Ctrl</kbd> <kbd>Enter</kbd> | Open the ticked tables and the query |
| Script and Python editors | <kbd>Ctrl</kbd> <kbd>Enter</kbd> | Run |
| Notebook cell | <kbd>Shift</kbd> <kbd>Enter</kbd> / <kbd>Ctrl</kbd> <kbd>Enter</kbd> | Run and move on / run and stay |
| Notebook Markdown cell | <kbd>Enter</kbd> | Edit |
| 3D chart | <kbd>Space</kbd> | Toggle the automatic rotation |
| 3D chart | <kbd>Shift</kbd>-drag, double-click | Pan, reset the camera |
| Tab bar | Middle click | Close the tab |
| Column menu | Arrow keys, <kbd>Escape</kbd> | Move through the actions, close the menu |
| Dialogs | <kbd>Escape</kbd> | Close |

## See also

- [Workspace](workspace.md) for the command palette
