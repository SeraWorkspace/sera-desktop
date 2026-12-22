# Activity journal

[Feature guide](../FEATURES.md) › Activity journal

The activity journal records what happened in your sessions, with who did it and when, so you can retrace how a chart or a dataset came to be.

![Two tabs on the same dataset with the activity panel on the right listing the latest actions](../screenshots/features/08-tabs-activity.png)

## What you can do

- See opened and closed files, downloads, process and script changes, chart changes, copies and exports, project saves, Python runs and live-session events.
- Filter by text, by kind and by person.
- Export the whole journal as CSV, JSON or JSON lines.

## How to

Open the **Activity** panel with *View › Activity journal*. It lists entries newest first and follows new ones live. In a [live session](live-sessions.md), guests' actions appear on the host under their own name.

The journal is stored as `activity.jsonl` next to the settings, one JSON object per line, so other tools can read it too.

## See also

- [Logs and run metrics](run-logs.md)
- [Live sessions](live-sessions.md)
- [Projects and recovery](projects-and-recovery.md)
