pub struct Kind(pub &'static str, pub &'static str);

impl Kind {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn all() -> impl Iterator<Item = &'static Kind> {
        inventory::iter::<Kind>.into_iter()
    }

    pub fn find(id: &str) -> Option<&'static Kind> {
        Self::all().find(|k| k.id() == id)
    }
}

inventory::collect!(Kind);

inventory::submit! { Kind("dataset.open", "Opened a dataset") }
inventory::submit! { Kind("dataset.close", "Closed a dataset") }
inventory::submit! { Kind("processes.change", "Changed processes") }
inventory::submit! { Kind("scripts.change", "Changed scripts") }
inventory::submit! { Kind("scripts.run", "Ran scripts") }
inventory::submit! { Kind("scripts.output", "Saved a script output") }
inventory::submit! { Kind("scripts.library", "Changed the script library") }
inventory::submit! { Kind("dataset.reload", "Reloaded a changed file") }
inventory::submit! { Kind("python.run", "Ran a Python script") }
inventory::submit! { Kind("notebook.open", "Opened a notebook") }
inventory::submit! { Kind("notebook.restart", "Restarted a notebook kernel") }
inventory::submit! { Kind("notebook.kernel", "Changed the Python of a notebook") }
inventory::submit! { Kind("notebook.install", "Installed Python packages") }
inventory::submit! { Kind("notebook.export", "Exported a notebook chart") }
inventory::submit! { Kind("project.save", "Saved the project") }
inventory::submit! { Kind("project.open", "Opened a project") }
inventory::submit! { Kind("chart.change", "Changed the chart") }
inventory::submit! { Kind("chart.copy", "Copied the chart") }
inventory::submit! { Kind("chart.export", "Exported the chart") }
inventory::submit! { Kind("journal.export", "Exported the journal") }
inventory::submit! { Kind("live.host", "Started hosting") }
inventory::submit! { Kind("live.stop", "Stopped hosting") }
inventory::submit! { Kind("live.join", "Joined the session") }
inventory::submit! { Kind("live.leave", "Left the session") }
inventory::submit! { Kind("live.kick", "Removed a guest") }
inventory::submit! { Kind("live.role", "Changed a guest's role") }
