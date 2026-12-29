use super::{Area, Scope};

inventory::submit! { Area("datasets", "Datasets", 0, "", Scope::Origin) }
inventory::submit! { Area("data", "Data", 1, "", Scope::Data) }
inventory::submit! { Area("processes", "Processes", 2, "/processes", Scope::Dataset) }
inventory::submit! { Area("pipeline", "Script steps", 3, "/pipeline", Scope::Dataset) }
inventory::submit! { Area("formats", "Column formats", 4, "/formats", Scope::Dataset) }
inventory::submit! { Area("paints", "Conditional formatting", 5, "/paints", Scope::Dataset) }
inventory::submit! { Area("chart", "Chart", 6, "/chart", Scope::Project) }
inventory::submit! { Area("tabs", "Tabs", 7, "/tabs", Scope::Project) }
inventory::submit! { Area("board", "Dashboard", 8, "/board", Scope::Project) }
inventory::submit! { Area("filters", "Dashboard filters", 9, "/filters", Scope::Project) }
inventory::submit! { Area("canvas", "Canvas", 10, "/canvas", Scope::Project) }
inventory::submit! { Area("themes", "Themes", 11, "/themes", Scope::Project) }
inventory::submit! { Area("active", "Active dataset", 12, "/active", Scope::Project) }
