# Projects and recovery

[Feature guide](../FEATURES.md) › Projects and recovery

A `.sera` project saves everything you set up around your files, in plain JSON that diffs cleanly in git. Between saves, autosave keeps the session safe, and crash reports stay on your computer until you choose to send one.

![Restoring the last session after an unexpected close, then reading a crash report kept from an earlier session](../gifs/projects-and-recovery.gif)

![The dialog offering to restore two datasets from sales.sera saved two minutes earlier](../screenshots/features/14-recovery.png)

## What you can do

- Save the open files, their sheets or queries, processes, script pipelines, tabs, charts and project themes in one file.
- Move a project and its data to another folder or computer: files are found again.
- Get the session back after Sera Desktop did not close normally.
- Read crash reports and send one as a GitHub issue, only if you want to.

## How to

### Save and open a project

*File › Save project* (<kbd>Ctrl</kbd> <kbd>S</kbd>) and *Save project as…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd>) write a `.sera` file. It holds the open files with paths relative to the project, bundled samples by name, the sheet or query of each dataset, each dataset's processes and scripts, the tabs, the charts, the dashboard, the themes saved in the project and the active dataset.

Open a project like any file, or drop it on the window; the status bar shows its name. A file that moved is searched for below the project folder; if it cannot be found, Sera Desktop asks you to locate it, keeps its processes and updates the project.

### Recover a session

The open files, their processes, the tabs and the chart are autosaved a few seconds after every change. If Sera Desktop does not close normally, the next launch offers to restore the session; **Discard** starts fresh. A normal exit leaves nothing behind. Each window has its own autosave.

### Crash reports

![The crash reports dialog listing a report kept from an earlier session, with its full text beside it](../screenshots/features/20-crashes.png)

When Sera Desktop hits a problem, whether a panic in the engine or a programming error in the interface, it keeps a report in the `crashes` folder next to your settings: the version, the system, the message, where it happened and the stack. Nothing leaves your computer on its own.

At the next start, Sera Desktop shows the reports it kept. **Send report…** opens a new GitHub issue in your browser holding exactly the text shown, which you can still edit or cancel. **Discard** deletes the report. Untick *Ask me when Sera Desktop starts* to stop the prompt; *View › Crash reports…* still lists them. Errors you can act on, such as a file that cannot be read, are shown as messages and are not reports.

## Good to know

- A project holds paths, not data: share the data files with it. Paths are stored relative to the project with forward slashes, so a project made on Windows opens on macOS and Linux; files on another drive keep their full path.
- A moved file is searched for by name up to four folders below the project folder.
- A project saved by a newer Sera Desktop is refused with a message asking you to update, rather than opened with settings missing.
- Autosave waits three seconds after the last change and writes to the `recovery` folder next to your settings, never to your project file.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Save project | <kbd>Ctrl</kbd> <kbd>S</kbd> |
| Save project as | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd> |
| Open a project | <kbd>Ctrl</kbd> <kbd>O</kbd> |

## See also

- [Tabs and windows](tabs-and-windows.md)
- [Activity journal](activity-journal.md)
