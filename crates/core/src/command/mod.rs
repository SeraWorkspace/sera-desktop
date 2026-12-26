mod catalog;
pub mod shortcut;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    File,
    Edit,
    Data,
    Chart,
    Notebook,
    View,
    Live,
    Help,
}

impl Group {
    pub const ALL: [Group; 8] = [
        Group::File,
        Group::Edit,
        Group::Data,
        Group::Chart,
        Group::Notebook,
        Group::View,
        Group::Live,
        Group::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::File => "File",
            Group::Edit => "Edit",
            Group::Data => "Data",
            Group::Chart => "Chart",
            Group::Notebook => "Notebook",
            Group::View => "View",
            Group::Live => "Live",
            Group::Help => "Help",
        }
    }
}

pub struct Command(
    pub &'static str,
    pub Group,
    pub u8,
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

    pub fn order(&self) -> u8 {
        self.2
    }

    pub fn title(&self) -> &'static str {
        self.3
    }

    pub fn shortcut(&self) -> Option<&'static str> {
        self.4
    }
}

inventory::collect!(Command);

pub fn all() -> Vec<&'static Command> {
    let mut commands: Vec<_> = inventory::iter::<Command>
        .into_iter()
        .chain(crate::plugin::commands())
        .collect();
    commands.sort_by_key(|c| (c.group(), c.order(), c.id()));
    commands
}

pub fn grouped() -> Vec<(Group, Vec<&'static Command>)> {
    let commands = all();
    Group::ALL
        .into_iter()
        .map(|group| {
            (
                group,
                commands
                    .iter()
                    .copied()
                    .filter(|c| c.group() == group)
                    .collect(),
            )
        })
        .collect()
}

pub fn find(id: &str) -> Option<&'static Command> {
    all().into_iter().find(|c| c.id() == id)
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
    fn orders_commands_within_their_group() {
        let file: Vec<_> = grouped()[0].1.iter().map(|c| c.id()).collect();
        assert_eq!(
            file,
            [
                "file.open",
                "file.open-url",
                "file.save",
                "file.save-as",
                "file.export",
                "file.publish",
                "file.window",
                "file.notebook",
                "file.connect",
                "file.open-folder",
                "file.export-dashboard"
            ]
        );
    }

    #[test]
    fn groups_every_command_once_in_menu_order() {
        let grouped = grouped();
        assert_eq!(
            grouped.iter().map(|(g, _)| g.title()).collect::<Vec<_>>(),
            ["File", "Edit", "Data", "Chart", "Notebook", "View", "Live", "Help"]
        );
        assert_eq!(
            grouped.iter().map(|(_, c)| c.len()).sum::<usize>(),
            all().len()
        );
        assert!(grouped
            .iter()
            .all(|(group, commands)| commands.iter().all(|c| c.group() == *group)));
    }

    #[test]
    fn finds_and_searches_commands() {
        assert_eq!(
            find("file.open").map(Command::title),
            Some("Open dataset or project…")
        );
        assert!(search("chart").iter().any(|c| c.id() == "chart.suggest"));
        assert!(search("nothing-matches").is_empty());
    }
}
