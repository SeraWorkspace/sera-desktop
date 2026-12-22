use sera_desktop_core::activity::{self, sink, Level};

use crate::Settings;

pub const EVENT: &str = "activity";
const FOLDER: &str = "logs";
const FILE: &str = "runs.jsonl";
const LEVEL: &str = "SERA_DESKTOP_LOG_LEVEL";

pub fn attach(settings: &Settings) {
    sink::write_to(&settings.directory().join(FOLDER).join(FILE), sink::CAP);
    activity::floor(
        std::env::var(LEVEL)
            .ok()
            .and_then(|name| Level::parse(&name))
            .unwrap_or(Level::Debug),
    );
}
