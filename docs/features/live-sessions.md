# Live sessions

[Feature guide](../FEATURES.md) › Live sessions

Like Live Share, a live session lets others on your network see and work on your data with you. The files never leave your computer: guests see your datasets, grid, profiles, processes and chart through you.

![The Start hosting dialog with the host name, the guests' role and who can join](../screenshots/features/13-live-host.png)

## What you can do

- Host a session with a join code, on this computer only or on your local network.
- Let guests read only, or edit processes, scripts and the chart.
- Follow the host, or stop following and look around.
- See who is connected, change a guest's role or remove them.

## How to

### Host

1. *Live › Start hosting this session…*.
2. Enter your name, what guests can do (read-only, or edit) and who can join (only this computer, or people on your local network).
3. Share the join code. *Live › Copy the join code* copies it again.

Nothing listens before you start hosting, and *Live › Stop hosting or leave the session* closes the server. The **Live session** panel shows who is connected and lets you change a guest's role or remove them, which renews the join code.

### Join

*Live › Join a session…* with the code. You follow what the host does until you stop following; *Live › Follow the host* picks it up again.

## Good to know

- Guests' actions are recorded in the host's [activity journal](activity-journal.md) under their own name.
- [Scripts](scripts.md) run on the host, and only the host's own runs write files. Only the host can run [Python](python.md).
- Traffic is plain HTTP guarded by a random token and per-guest secrets, so host on networks you trust.

## See also

- [Activity journal](activity-journal.md)
