# Activity journal

[Feature guide](../FEATURES.md) › Activity journal

The activity journal records what happened in your sessions, with who did it and when, so you can retrace how a chart or a dataset came to be.

![Filtering the activity panel to the process changes, then to the chart changes](../gifs/activity-journal.gif)

![Two tabs on the same dataset with the activity panel on the right listing the latest actions](../screenshots/features/08-tabs-activity.png)

## What you can do

- See opened and closed files, downloads, process and script changes, chart changes, copies and exports, project saves, Python runs and live-session events.
- Filter by text, by kind and by person.
- Export the whole journal as CSV, JSON or JSON lines.

## How to

Open the **Activity** panel with *View › Activity journal*. It lists entries newest first and follows new ones live. In a [live session](live-sessions.md), guests' actions appear on the host under their own name.

The journal is stored as `activity.jsonl` next to the settings, one JSON object per line, so other tools can read it too.

## Good to know

- Entries are signed with your system user name, or with the name you type when you host or join a [live session](live-sessions.md).
- The journal stays on your computer and is never trimmed: delete `activity.jsonl` to start over.
- Each line holds the time in milliseconds, the person, their role (`local`, `host` or `guest`), the kind of action and its detail.

## See also

- [Logs and run metrics](run-logs.md)
- [Live sessions](live-sessions.md)
- [Projects and recovery](projects-and-recovery.md)
