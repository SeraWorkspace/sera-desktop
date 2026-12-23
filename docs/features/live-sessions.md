# Live sessions

[Feature guide](../FEATURES.md) › Live sessions

Like Live Share, a live session lets others on your network see and work on your data with you. The files never leave your computer: guests see your datasets, grid, profiles, processes and chart through you.

![Starting to host a live session: letting guests edit and keeping the session to the local network](../gifs/live-sessions.gif)

![The Start hosting dialog with the host name, the guests' role and who can join](../screenshots/features/13-live-host.png)

## What you can do

- Host a session with a join code, on this computer only or on your local network.
- Let guests read only, or edit processes, scripts and the chart.
- Follow the host, or stop following and look around.
- See who is connected, change a guest's role or remove them.
- Work on the same Jupyter notebooks together: share some, keep others private, and see who is on which cell.

## How to

### Host

1. *Live › Start hosting this session…*.
2. Enter your name, what guests can do (read-only, or edit) and who can join (only this computer, or people on your local network).
3. Share the join code. *Live › Copy the join code* copies it again.

Nothing listens before you start hosting, and *Live › Stop hosting or leave the session* closes the server. The **Live session** panel shows who is connected and lets you change a guest's role or remove them, which renews the join code.

### Join

*Live › Join a session…* with the code. You follow what the host does until you stop following; *Live › Follow the host* picks it up again.

### Notebooks together

![Ada hosting with Bob in the same notebook: Bob's name tag on the cell he just changed, the Shared button in the header, and the Live session panel with two shared notebooks, one private notebook and Bob in retail-review.ipynb](../screenshots/features/32-live-notebooks.png)

The **Live session** panel has a *Notebooks* section with two groups:

- **Shared with the session**: guests see these notebooks and open them from the panel.
- **Private**: the other notebooks you opened recently. Guests do not see them, and a guest who asks for one by its path is refused.

Drag a notebook from one group to the other, use the button beside it, or click the *Private* / *Shared* button in the notebook header (*Notebook › Share in live sessions*). The groups are remembered on this computer, so you can prepare them before hosting.

In a shared notebook:

- Everyone works on the host's file and the host's Python, so variables and outputs are the same for all. Guests who can edit run cells and edit them; read-only guests follow along without changing anything.
- Each person's **name tag** sits on the cell they are on, and the panel shows who is in which notebook.
- Edits reach the others within a moment, cell by cell: a cell you are typing in keeps your text when someone else saves another cell.
![The same notebook in Bob's window: the In Ada's session label in the header, Ada's name tag on the cell she is on, and the shared notebooks in the Live session panel](../screenshots/features/33-live-notebooks-guest.png)

- Guests can browse the [run history](notebooks.md#go-back-to-an-earlier-run) and go back to an earlier run if they can edit; only the host chooses the Python, installs packages and shares notebooks.

## Good to know

- Guests' actions are recorded in the host's [activity journal](activity-journal.md) under their own name.
- [Scripts](scripts.md) run on the host, and only the host's own runs write files. Only the host can run [Python](python.md).
- Traffic is plain HTTP guarded by a random token and per-guest secrets, so host on networks you trust.
- A cell a guest runs has a minute to finish; after that the guest gets a timeout and that run's output is lost, so run long cells from the host.

## See also

- [Activity journal](activity-journal.md)
