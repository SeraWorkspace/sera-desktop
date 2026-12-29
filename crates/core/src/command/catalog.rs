use super::{Command, Group};

inventory::submit! { Command("file.open", Group::File, 1, "Open dataset or project…", Some("Mod+O")) }
inventory::submit! { Command("file.open-url", Group::File, 2, "Open from URL…", Some("Mod+Shift+O")) }
inventory::submit! { Command("file.connect", Group::File, 9, "Connect to a database…", None) }
inventory::submit! { Command("file.open-folder", Group::File, 10, "Append a folder of files…", None) }
inventory::submit! { Command("file.export-dashboard", Group::File, 11, "Export dashboard…", None) }
inventory::submit! { Command("file.save", Group::File, 3, "Save project", Some("Mod+S")) }
inventory::submit! { Command("file.save-as", Group::File, 4, "Save project as…", Some("Mod+Shift+S")) }
inventory::submit! { Command("file.export", Group::File, 5, "Export chart…", Some("Mod+E")) }
inventory::submit! { Command("file.publish", Group::File, 6, "Publish…", Some("Mod+Shift+U")) }
inventory::submit! { Command("file.window", Group::File, 7, "New window", Some("Mod+Shift+N")) }
inventory::submit! { Command("file.notebook", Group::File, 8, "New notebook…", None) }
inventory::submit! { Command("edit.undo", Group::Edit, 1, "Undo the last process change", Some("Mod+Z")) }
inventory::submit! { Command("edit.redo", Group::Edit, 2, "Redo the last process change", Some("Mod+Shift+Z")) }
inventory::submit! { Command("data.paste", Group::Data, 1, "Paste table from clipboard", None) }
inventory::submit! { Command("data.find", Group::Data, 2, "Find in table", Some("Mod+F")) }
inventory::submit! { Command("data.preview", Group::Data, 3, "Preview table", None) }
inventory::submit! { Command("data.stats", Group::Data, 4, "Column statistics", None) }
inventory::submit! { Command("data.cache", Group::Data, 5, "Show cache usage", None) }
inventory::submit! { Command("data.script-new", Group::Data, 6, "New script…", None) }
inventory::submit! { Command("data.cache-clear", Group::Data, 8, "Clear disk cache", None) }
inventory::submit! { Command("data.scripts-run", Group::Data, 7, "Run scripts", Some("Mod+Shift+R")) }
inventory::submit! { Command("data.scripts-fresh", Group::Data, 7, "Run scripts without the cache", None) }
inventory::submit! { Command("data.python", Group::Data, 8, "Run Python script…", None) }
inventory::submit! { Command("data.flow", Group::Data, 8, "Visualize a Python pipeline…", None) }
inventory::submit! { Command("data.explore", Group::Data, 9, "Explore data", None) }
inventory::submit! { Command("data.export", Group::Data, 10, "Export data…", Some("Mod+Shift+E")) }
inventory::submit! { Command("data.version", Group::Data, 11, "Save a version of the data", None) }
inventory::submit! { Command("data.diff", Group::Data, 12, "Compare data…", None) }
inventory::submit! { Command("view.time-machine", Group::View, 17, "Time machine", Some("Mod+Alt+T")) }
inventory::submit! { Command("edit.checkpoint", Group::Edit, 3, "Save a checkpoint", Some("Mod+Alt+S")) }
inventory::submit! { Command("edit.compare-moments", Group::Edit, 4, "Compare two moments…", None) }
inventory::submit! { Command("edit.previous-moment", Group::Edit, 5, "Previous moment", None) }
inventory::submit! { Command("edit.next-moment", Group::Edit, 6, "Next moment", None) }
inventory::submit! { Command("data.reconcile", Group::Data, 12, "Reconcile two sources…", None) }
inventory::submit! { Command("data.combine", Group::Data, 12, "Combine with another dataset…", None) }
inventory::submit! { Command("data.formula", Group::Data, 12, "Add a formula column…", None) }
inventory::submit! { Command("data.clean", Group::Data, 12, "Clean a column…", None) }
inventory::submit! { Command("data.combine-refresh", Group::Data, 12, "Refresh the appended folder", None) }
inventory::submit! { Command("data.capture", Group::Data, 12, "Record a reproducible run", None) }
inventory::submit! { Command("data.stream", Group::Data, 13, "Open a live stream…", None) }
inventory::submit! { Command("data.stream-stop", Group::Data, 14, "Stop the live stream", None) }
inventory::submit! { Command("data.stream-save", Group::Data, 15, "Save the stream recording…", None) }
inventory::submit! { Command("data.copy", Group::Data, 17, "Copy selected cells for Excel", None) }
inventory::submit! { Command("data.code", Group::Data, 16, "Show the filters as pandas or Polars code", None) }
inventory::submit! { Command("data.notebook", Group::Data, 17, "Send to a notebook…", None) }
inventory::submit! { Command("chart.new", Group::Chart, 1, "New chart", Some("Mod+N")) }
inventory::submit! { Command("chart.suggest", Group::Chart, 2, "Suggest a chart for this data", None) }
inventory::submit! { Command("chart.copy", Group::Chart, 3, "Copy chart as image", Some("Mod+Shift+C")) }
inventory::submit! { Command("chart.camera-reset", Group::Chart, 5, "Reset the 3D camera", Some("Mod+0")) }
inventory::submit! { Command("chart.camera-spin", Group::Chart, 6, "Toggle 3D auto-rotation", None) }
inventory::submit! { Command("chart.theme-studio", Group::Chart, 7, "Theme studio…", None) }
inventory::submit! { Command("chart.pin", Group::Chart, 8, "Pin chart to the dashboard", Some("Mod+Shift+D")) }
inventory::submit! { Command("chart.detach", Group::Chart, 4, "Open chart in its own window", None) }
inventory::submit! { Command("chart.code", Group::Chart, 9, "Chart as Python code…", Some("Mod+Shift+G")) }
inventory::submit! { Command("chart.from-code", Group::Chart, 10, "Chart from Python code…", None) }
inventory::submit! { Command("chart.library", Group::Chart, 11, "SeraPlot library…", None) }
inventory::submit! { Command("chart.craft", Group::Chart, 12, "Craft the chart: edit its elements in place", Some("Mod+Shift+K")) }
inventory::submit! { Command("notebook.run", Group::Notebook, 1, "Run cell", None) }
inventory::submit! { Command("notebook.run-all", Group::Notebook, 2, "Run all cells", Some("Mod+Shift+Enter")) }
inventory::submit! { Command("notebook.run-selected", Group::Notebook, 3, "Run selected cells", None) }
inventory::submit! { Command("notebook.add-code", Group::Notebook, 4, "Add a code cell", None) }
inventory::submit! { Command("notebook.add-markdown", Group::Notebook, 5, "Add a Markdown cell", None) }
inventory::submit! { Command("notebook.duplicate", Group::Notebook, 6, "Duplicate cell", None) }
inventory::submit! { Command("notebook.delete", Group::Notebook, 7, "Delete cell", None) }
inventory::submit! { Command("notebook.move-up", Group::Notebook, 8, "Move cell up", None) }
inventory::submit! { Command("notebook.move-down", Group::Notebook, 9, "Move cell down", None) }
inventory::submit! { Command("notebook.restart", Group::Notebook, 10, "Restart kernel", None) }
inventory::submit! { Command("notebook.interrupt", Group::Notebook, 11, "Interrupt running cell", None) }
inventory::submit! { Command("notebook.rerun", Group::Notebook, 12, "Toggle re-running dependent cells", None) }
inventory::submit! { Command("notebook.kernel", Group::Notebook, 13, "Choose Python…", None) }
inventory::submit! { Command("notebook.install", Group::Notebook, 14, "Install packages…", None) }
inventory::submit! { Command("notebook.variables", Group::Notebook, 15, "Show variables", None) }
inventory::submit! { Command("notebook.charts", Group::Notebook, 16, "Show charts…", None) }
inventory::submit! { Command("notebook.history", Group::Notebook, 17, "Run history…", None) }
inventory::submit! { Command("notebook.report", Group::Notebook, 18, "Export report…", None) }
inventory::submit! { Command("notebook.share", Group::Notebook, 19, "Share in live sessions", None) }
inventory::submit! { Command("notebook.memory", Group::Notebook, 20, "Memory profiler…", None) }
inventory::submit! { Command("notebook.flow", Group::Notebook, 21, "Visualize as a pipeline…", None) }
inventory::submit! { Command("notebook.generate", Group::Notebook, 22, "Add the app's steps as cells…", None) }
inventory::submit! { Command("notebook.data", Group::Notebook, 24, "Add data from the app…", None) }
inventory::submit! { Command("notebook.step", Group::Notebook, 23, "Make a pipeline step from the selected cells…", None) }
inventory::submit! { Command("view.palette", Group::View, 1, "Command palette", Some("Mod+Shift+P")) }
inventory::submit! { Command("view.theme", Group::View, 2, "Toggle light and dark theme", None) }
inventory::submit! { Command("view.layout", Group::View, 3, "Reset layout", None) }
inventory::submit! { Command("view.shortcuts", Group::View, 4, "Keyboard shortcuts…", None) }
inventory::submit! { Command("view.activity", Group::View, 5, "Activity journal", None) }
inventory::submit! { Command("view.logs", Group::View, 5, "Logs and run metrics…", Some("Mod+Shift+L")) }
inventory::submit! { Command("view.tab-new", Group::View, 6, "New tab", Some("Mod+T")) }
inventory::submit! { Command("view.tab-close", Group::View, 7, "Close tab", Some("Mod+W")) }
inventory::submit! { Command("view.tab-next", Group::View, 8, "Next tab", Some("Mod+PageDown")) }
inventory::submit! { Command("view.tab-previous", Group::View, 9, "Previous tab", Some("Mod+PageUp")) }
inventory::submit! { Command("view.scripts", Group::View, 10, "Scripts", None) }
inventory::submit! { Command("view.plugins", Group::View, 11, "Plugins…", None) }
inventory::submit! { Command("view.plugins-browse", Group::View, 11, "Browse plugins…", None) }
inventory::submit! { Command("view.crashes", Group::View, 12, "Crash reports…", None) }
inventory::submit! { Command("view.data", Group::View, 0, "Data view", Some("Mod+1")) }
inventory::submit! { Command("view.chart", Group::View, 1, "Chart view", Some("Mod+2")) }
inventory::submit! { Command("view.board", Group::View, 13, "Dashboard", Some("Mod+3")) }
inventory::submit! { Command("view.insights", Group::View, 13, "Insights", Some("Mod+4")) }
inventory::submit! { Command("view.models", Group::View, 13, "Model lab", Some("Mod+7")) }
inventory::submit! { Command("view.canvas", Group::View, 13, "Canvas", Some("Mod+5")) }
inventory::submit! { Command("view.pivot", Group::View, 13, "Pivot", Some("Mod+6")) }
inventory::submit! { Command("view.canvas-note", Group::View, 13, "Add a note to the canvas", None) }
inventory::submit! { Command("view.canvas-arrange", Group::View, 13, "Arrange the canvas by lineage", None) }
inventory::submit! { Command("view.appearance", Group::View, 14, "Appearance…", None) }
inventory::submit! { Command("view.region-next", Group::View, 15, "Focus the next area", Some("F6")) }
inventory::submit! { Command("view.region-previous", Group::View, 16, "Focus the previous area", Some("Shift+F6")) }
inventory::submit! { Command("view.present", Group::View, 17, "Present", Some("F5")) }
inventory::submit! { Command("view.language-en", Group::View, 20, "Language: English", None) }
inventory::submit! { Command("view.language-fr", Group::View, 21, "Langue : français", None) }
inventory::submit! { Command("live.host", Group::Live, 1, "Start hosting this session…", None) }
inventory::submit! { Command("live.join", Group::Live, 2, "Join a session…", None) }
inventory::submit! { Command("live.copy", Group::Live, 3, "Copy the join code", None) }
inventory::submit! { Command("live.follow", Group::Live, 4, "Follow the host", None) }
inventory::submit! { Command("live.stop", Group::Live, 5, "Stop hosting or leave the session", None) }
inventory::submit! { Command("help.docs", Group::Help, 1, "Open SeraPlot documentation", Some("F1")) }
inventory::submit! { Command("help.updates", Group::Help, 2, "Check for updates…", None) }
