use super::{Command, Group};

inventory::submit! { Command("file.open", Group::File, "Open dataset or project…", Some("Mod+O")) }
inventory::submit! { Command("file.save", Group::File, "Save project", Some("Mod+S")) }
inventory::submit! { Command("file.save-as", Group::File, "Save project as…", Some("Mod+Shift+S")) }
inventory::submit! { Command("file.export", Group::File, "Export chart…", Some("Mod+E")) }
inventory::submit! { Command("data.paste", Group::Data, "Paste table from clipboard", None) }
inventory::submit! { Command("data.find", Group::Data, "Find in table", Some("Mod+F")) }
inventory::submit! { Command("edit.undo", Group::Edit, "Undo the last process change", Some("Mod+Z")) }
inventory::submit! { Command("edit.redo", Group::Edit, "Redo the last process change", Some("Mod+Shift+Z")) }
inventory::submit! { Command("data.preview", Group::Data, "Preview table", None) }
inventory::submit! { Command("data.stats", Group::Data, "Column statistics", None) }
inventory::submit! { Command("data.cache", Group::Data, "Show cache usage", None) }
inventory::submit! { Command("chart.new", Group::Chart, "New chart", Some("Mod+N")) }
inventory::submit! { Command("chart.suggest", Group::Chart, "Suggest a chart for this data", None) }
inventory::submit! { Command("chart.copy", Group::Chart, "Copy chart as image", Some("Mod+Shift+C")) }
inventory::submit! { Command("view.palette", Group::View, "Command palette", Some("Mod+Shift+P")) }
inventory::submit! { Command("view.theme", Group::View, "Toggle light and dark theme", None) }
inventory::submit! { Command("view.layout", Group::View, "Reset layout", None) }
inventory::submit! { Command("help.docs", Group::Help, "Open SeraPlot documentation", Some("F1")) }
