# Keyboard shortcuts

[Feature guide](../FEATURES.md) › Keyboard shortcuts

Every command can be bound to a key. Shortcuts are written for Windows and Linux; on macOS, <kbd>Ctrl</kbd> is <kbd>Cmd</kbd>.

![Typing export in the command palette and moving through the matches, then opening the keyboard shortcuts dialog](../gifs/shortcuts.gif)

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
| Chart | Chart as Python code | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>G</kbd> |
| Notebook | Run all cells | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Enter</kbd> |
| View | Command palette | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| View | Data view / Chart view / Dashboard / Insights / Pivot / Model lab | <kbd>Ctrl</kbd> <kbd>1</kbd> / <kbd>Ctrl</kbd> <kbd>2</kbd> / <kbd>Ctrl</kbd> <kbd>3</kbd> / <kbd>Ctrl</kbd> <kbd>4</kbd> / <kbd>Ctrl</kbd> <kbd>6</kbd> / <kbd>Ctrl</kbd> <kbd>7</kbd> |
| View | New tab / Close tab | <kbd>Ctrl</kbd> <kbd>T</kbd> / <kbd>Ctrl</kbd> <kbd>W</kbd> |
| View | Next / Previous tab | <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>Ctrl</kbd> <kbd>PageUp</kbd> |
| View | Logs and run metrics | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd> |
| View | Present | <kbd>F5</kbd> |
| View | Focus the next / previous area | <kbd>F6</kbd> / <kbd>Shift</kbd> <kbd>F6</kbd> |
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

## Without a mouse

Everything in the app can be reached from the keyboard, and every button, field and tab has a name that screen readers announce.

![A dashboard chart focused from the keyboard, outlined in blue, ready to be moved with the arrow keys](../screenshots/features/38-keyboard.png)

- <kbd>F6</kbd> and <kbd>Shift</kbd> <kbd>F6</kbd> jump between the toolbar, the left panels, the workspace, the right panels and the status bar; <kbd>Tab</kbd> moves inside an area.
- Every command, including the ones in menus and on toolbar buttons, is in the command palette (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd>).
- In a group of tabs (Data, Chart, Dashboard, Insights, Models, the open tabs, segmented switches), the arrow keys, <kbd>Home</kbd> and <kbd>End</kbd> move to the next tab and open it.
- Focus stays on the control you used when the screen around it is redrawn.

| Where | Key | Does |
| --- | --- | --- |
| Panel title (its collapse button focused) | <kbd>Alt</kbd> <kbd>↑</kbd> / <kbd>Alt</kbd> <kbd>↓</kbd> | Move the panel up or down in its dock |
| Panel title | <kbd>Alt</kbd> <kbd>←</kbd> / <kbd>Alt</kbd> <kbd>→</kbd> | Move the panel to the left or right dock |
| Toolbar button | <kbd>Alt</kbd> <kbd>←</kbd> / <kbd>Alt</kbd> <kbd>→</kbd> | Move the button along the toolbar |
| Splitter between a dock and the workspace | <kbd>←</kbd> / <kbd>→</kbd>, <kbd>Home</kbd> / <kbd>End</kbd> | Narrow or widen the panels, smallest or largest |
| Data grid | <kbd>↑</kbd> / <kbd>↓</kbd>, <kbd>Page Up</kbd> / <kbd>Page Down</kbd>, <kbd>Home</kbd> / <kbd>End</kbd> | Scroll by a row, a page, to the top or the bottom |
| Column header | <kbd>Shift</kbd> <kbd>F10</kbd> or the menu key | Open the column menu |
| Dashboard chart title | arrow keys / <kbd>Shift</kbd> and arrow keys | Move the chart / resize it on the grid |

The grid is announced as a table with its row and column counts, and each row with its number. Drag and drop always has a keyboard way: the role selects for chart columns, the keys above for panels, toolbar buttons and dashboard charts.

## See also

- [Workspace](workspace.md) for the command palette
