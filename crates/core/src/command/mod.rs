#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    File,
    Data,
    Chart,
    View,
    Help,
}

pub struct Command(
    pub &'static str,
    pub Group,
    pub &'static str,
    pub Option<&'static str>,
);

impl Command {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn group(&self) -> Group {
        self.1
    }

    pub fn title(&self) -> &'static str {
        self.2
    }

    pub fn shortcut(&self) -> Option<&'static str> {
        self.3
    }
}

inventory::collect!(Command);

inventory::submit! { Command("file.open", Group::File, "Open dataset…", Some("Mod+O")) }
inventory::submit! { Command("file.save", Group::File, "Save project", Some("Mod+S")) }
inventory::submit! { Command("file.export", Group::File, "Export chart…", Some("Mod+E")) }
inventory::submit! { Command("data.preview", Group::Data, "Preview table", None) }
inventory::submit! { Command("chart.new", Group::Chart, "New chart", Some("Mod+N")) }
inventory::submit! { Command("chart.suggest", Group::Chart, "Suggest a chart for this data", None) }
inventory::submit! { Command("view.palette", Group::View, "Command palette", Some("Mod+Shift+P")) }
inventory::submit! { Command("view.theme", Group::View, "Toggle light and dark theme", None) }
inventory::submit! { Command("help.docs", Group::Help, "Open SeraPlot documentation", Some("F1")) }

pub fn all() -> Vec<&'static Command> {
    let mut commands: Vec<_> = inventory::iter::<Command>.into_iter().collect();
    commands.sort_by_key(|c| (c.group(), c.id()));
    commands
}

pub fn find(id: &str) -> Option<&'static Command> {
    inventory::iter::<Command>
        .into_iter()
        .find(|c| c.id() == id)
}

pub fn search(query: &str) -> Vec<&'static Command> {
    let query = query.to_lowercase();
    all()
        .into_iter()
        .filter(|c| c.title().to_lowercase().contains(&query) || c.id().contains(&query))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_ids_are_unique_and_namespaced_by_group() {
        let commands = all();
        assert!(commands
            .iter()
            .all(|c| commands.iter().filter(|o| o.id() == c.id()).count() == 1));
        assert!(commands.iter().all(|c| {
            let prefix = format!("{:?}.", c.group()).to_lowercase();
            c.id().starts_with(&prefix)
        }));
    }

    #[test]
    fn shortcuts_are_never_bound_twice() {
        let keys: Vec<_> = all().iter().filter_map(|c| c.shortcut()).collect();
        assert!(keys
            .iter()
            .all(|k| keys.iter().filter(|o| *o == k).count() == 1));
    }

    #[test]
    fn finds_and_searches_commands() {
        assert_eq!(find("file.open").map(Command::title), Some("Open dataset…"));
        assert!(search("chart").iter().any(|c| c.id() == "chart.suggest"));
        assert!(search("nothing-matches").is_empty());
    }
}
