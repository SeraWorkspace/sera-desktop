# Tabs and windows

[Feature guide](../FEATURES.md) › Tabs and windows

Keep several views of the same data side by side in tabs, put a chart on a second screen in its own window, or open two projects at once.

![Opening two more tabs on the same dataset with a pie and a line chart, then going back to the bar chart and the pie](../gifs/tabs-and-windows.gif)

![Two tabs on the same dataset, one with a 3D bar chart and one with a pie chart, and the activity panel on the right](../screenshots/features/08-tabs-activity.png)

## What you can do

- Get a tab for every dataset you open, and open more tabs on the same data.
- Keep a different mode and chart in each tab.
- Move a chart into a window of its own that stays in sync with its tab.
- Open a second Sera Desktop window with its own project.

## How to

### Work with tabs

Every dataset you open gets a tab above the grid and the chart. *View › New tab* (<kbd>Ctrl</kbd> <kbd>T</kbd>) opens another view of the same data, so several charts of one file sit side by side; each tab keeps its own mode and chart.

Drag tabs to reorder them, close them with the cross, a middle click or <kbd>Ctrl</kbd> <kbd>W</kbd>, and cycle with <kbd>Ctrl</kbd> <kbd>PageDown</kbd> and <kbd>Ctrl</kbd> <kbd>PageUp</kbd>. Tabs are saved with the [project](projects-and-recovery.md) and the autosave.

### Put a chart in its own window

![A bar chart opened in its own window, retitled from the main window a moment before](../screenshots/features/17-windows.png)

*Chart › Open chart in its own window* moves the current tab's chart into a window of its own, to put it on a second screen. It stays in sync: change the chart in its tab, edit the data, or let a script pipeline rerun when the file changes, and the window redraws at its own size. Running the command again on the same tab brings the window to the front.

### Open another window

*File › New window* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd>) starts another Sera Desktop window with its own project, files and undo history. Both windows share your settings, library and shortcuts, and each one has its own autosave, so a crash in one never touches the other. Starting the app with a `.sera` file as its argument opens that project directly.

## Good to know

- Closing a tab never closes its dataset: it stays in the **Datasets** panel, ready for a new tab.
- A new window is a separate process, so a heavy file or a long query in one window never slows down the other.
- A chart in its own window is drawn again at the window's size, so a large screen gets a sharper chart, not a stretched one.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| New tab | <kbd>Ctrl</kbd> <kbd>T</kbd> |
| Close tab | <kbd>Ctrl</kbd> <kbd>W</kbd> or middle click |
| Next / previous tab | <kbd>Ctrl</kbd> <kbd>PageDown</kbd> / <kbd>Ctrl</kbd> <kbd>PageUp</kbd> |
| New window | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |

## See also

- [Projects and recovery](projects-and-recovery.md)
- [Workspace](workspace.md) to arrange the panels
