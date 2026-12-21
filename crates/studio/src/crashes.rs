use std::{
    any::Any,
    backtrace::Backtrace,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::Settings;

const FOLDER: &str = "crashes";
const ISSUES: &str = "https://github.com/SeraWorkspace/sera-desktop/issues/new";
const URL_LIMIT: usize = 6000;
const TEXT_LIMIT: usize = 8000;
const BROWSERS: [(&str, &str); 3] = [
    ("windows", "explorer"),
    ("macos", "open"),
    ("linux", "xdg-open"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub id: String,
    pub at: u128,
    pub kind: String,
    pub version: String,
    pub os: String,
    pub arch: String,
    pub message: String,
    pub location: String,
    pub trace: String,
}

#[derive(Default)]
pub struct Crashes(OnceLock<PathBuf>);

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn clip(text: &str, limit: usize) -> String {
    text.char_indices()
        .take_while(|(at, _)| *at < limit)
        .map(|(_, c)| c)
        .collect()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

impl Report {
    pub fn new(kind: &str, message: &str, location: &str, trace: &str) -> Self {
        let at = now();
        Self {
            id: format!("{at}-{}", std::process::id()),
            at,
            kind: kind.to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            message: clip(message, TEXT_LIMIT),
            location: clip(location, 400),
            trace: clip(trace, TEXT_LIMIT),
        }
    }

    fn panicked(payload: &(dyn Any + Send), location: String) -> Self {
        let message = payload
            .downcast_ref::<&str>()
            .map(|m| m.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_owned();
        Self::new(
            "panic",
            &format!("{message} (thread {thread})"),
            &location,
            &Backtrace::force_capture().to_string(),
        )
    }

    pub fn text(&self) -> String {
        format!(
            "Sera Desktop {} on {} {}\nKind: {}\nMessage: {}\nWhere: {}\n\n{}",
            self.version, self.os, self.arch, self.kind, self.message, self.location, self.trace
        )
    }

    pub fn issue(&self) -> String {
        let title = format!("Crash: {}", clip(&self.message, 80));
        let body = format!("```\n{}\n```", clip(&self.text(), URL_LIMIT));
        format!(
            "{ISSUES}?labels=crash&title={}&body={}",
            encode(&title),
            encode(&body)
        )
    }

    fn save(&self, folder: &Path) -> std::io::Result<()> {
        fs::create_dir_all(folder)?;
        fs::write(
            folder.join(format!("{}.json", self.id)),
            serde_json::to_vec_pretty(self)?,
        )
    }
}

pub fn browse(url: &str) -> std::io::Result<()> {
    let program = BROWSERS
        .iter()
        .find(|(os, _)| *os == std::env::consts::OS)
        .map_or("xdg-open", |(_, program)| *program);
    Command::new(program).arg(url).spawn().map(drop)
}

impl Crashes {
    pub fn attach(&self, settings: &Settings) {
        let folder = settings.directory().join(FOLDER);
        let _ = self.0.set(folder.clone());
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let location = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_default();
            let _ = Report::panicked(info.payload(), location).save(&folder);
            previous(info);
        }));
    }

    fn folder(&self) -> Option<&Path> {
        self.0.get().map(PathBuf::as_path)
    }

    pub fn record(&self, report: &Report) -> std::io::Result<()> {
        self.folder().map_or(Ok(()), |folder| report.save(folder))
    }

    pub fn pending(&self) -> Vec<Report> {
        let mut reports: Vec<Report> = self
            .folder()
            .and_then(|folder| fs::read_dir(folder).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| fs::read(entry.path()).ok())
            .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
            .collect();
        reports.sort_by_key(|r| std::cmp::Reverse(r.at));
        reports
    }

    pub fn find(&self, id: &str) -> Option<Report> {
        self.pending().into_iter().find(|r| r.id == id)
    }

    pub fn forget(&self, id: &str) {
        let safe = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if let Some(folder) = self.folder().filter(|_| safe && !id.is_empty()) {
            let _ = fs::remove_file(folder.join(format!("{id}.json")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_reports_until_they_are_sent_or_discarded() {
        let crashes = Crashes::default();
        let folder = std::env::temp_dir().join(format!("sera-crashes-{}", std::process::id()));
        let _ = crashes.0.set(folder.clone());
        let report = Report::new("ui", "boom & bust", "main.js:3", "at boot");
        crashes.record(&report).unwrap();
        assert_eq!(crashes.pending(), vec![report.clone()]);
        assert!(report.text().contains("Message: boom & bust"));
        let issue = report.issue();
        assert!(
            issue.starts_with(ISSUES)
                && issue.contains("boom%20%26%20bust")
                && !issue.contains(' ')
        );
        crashes.forget(&report.id);
        assert!(crashes.pending().is_empty());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_panic_leaves_a_report() {
        let settings = Settings::default();
        let folder = std::env::temp_dir().join(format!("sera-panics-{}", std::process::id()));
        settings.attach(&folder.join("settings.json"));
        let crashes = Crashes::default();
        crashes.attach(&settings);
        let _ = std::thread::Builder::new()
            .name("doomed".into())
            .spawn(|| panic!("the chart had no axis"))
            .unwrap()
            .join();
        let report = crashes
            .pending()
            .into_iter()
            .find(|r| r.message.contains("the chart had no axis"))
            .unwrap();
        assert_eq!(report.kind, "panic");
        assert!(report.message.contains("doomed") && report.location.contains("crashes.rs"));
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn long_messages_are_clipped() {
        let report = Report::new("ui", &"é".repeat(9000), "", "");
        assert!(report.message.len() <= TEXT_LIMIT + 2);
        assert!(report.issue().len() < URL_LIMIT * 4);
    }
}
