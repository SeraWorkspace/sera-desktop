use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};

use super::{Job, Run};
use crate::cache::Fingerprint;

const CONFIG: &str = "SERA_DESKTOP_CONFIG";
const IDENTIFIER: &str = "io.github.seraworkspace.desktop";
const FOLDER: &str = "schedules";
const JOBS: &str = "jobs.json";
const RUNS: &str = "runs.jsonl";
const CLAIMS: &str = "claims";
const KEPT: usize = 2_000;

static WRITING: Mutex<()> = Mutex::new(());

fn held() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(|p| p.into_inner())
}

fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        read => read.map_err(|error| format!("{} cannot be read: {error}", path.display())),
    }
}

fn unwritten(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |error| format!("{} cannot be written: {error}", path.display())
}

fn home(variable: &str, below: &[&str]) -> Option<PathBuf> {
    let root = std::env::var_os(variable).map(PathBuf::from)?;

    Some(below.iter().fold(root, |path, part| path.join(part)))
}

fn platform() -> Option<PathBuf> {
    match std::env::consts::OS {
        "windows" => home("APPDATA", &[]),
        "macos" => home("HOME", &["Library", "Application Support"]),
        _ => home("XDG_CONFIG_HOME", &[]).or_else(|| home("HOME", &[".config"])),
    }
}

pub fn folder() -> PathBuf {
    std::env::var_os(CONFIG)
        .map(PathBuf::from)
        .or_else(|| platform().map(|root| root.join(IDENTIFIER)))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(FOLDER)
}

#[derive(Serialize, Deserialize, Default)]
struct Jobs {
    jobs: Vec<Job>,
}

pub struct Book(PathBuf);

impl Book {
    pub fn at(folder: &Path) -> Self {
        Self(folder.join(JOBS))
    }

    pub fn jobs(&self) -> Result<Vec<Job>, String> {
        let text = read(&self.0)?;

        if text.trim().is_empty() {
            return Ok(Vec::new());
        }

        serde_json::from_str::<Jobs>(&text)
            .map(|jobs| jobs.jobs)
            .map_err(|error| {
                format!(
                    "the schedules in {} cannot be read, fix or move the file: {error}",
                    self.0.display()
                )
            })
    }

    pub fn job(&self, id: &str) -> Result<Option<Job>, String> {
        Ok(self.jobs()?.into_iter().find(|job| job.id == id))
    }

    fn store(&self, jobs: Vec<Job>) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&Jobs { jobs }).map_err(|e| e.to_string())?;

        if let Some(parent) = self.0.parent() {
            fs::create_dir_all(parent).map_err(unwritten(parent))?;
        }

        let temporary = self.0.with_extension("json.tmp");

        fs::write(&temporary, text).map_err(unwritten(&temporary))?;
        fs::rename(&temporary, &self.0).map_err(unwritten(&self.0))
    }

    pub fn save(&self, job: Job) -> Result<(), String> {
        let _held = held();
        let mut jobs = self.jobs()?;

        match jobs.iter_mut().find(|kept| kept.id == job.id) {
            Some(kept) => *kept = job,
            None => jobs.push(job),
        }

        self.store(jobs)
    }

    pub fn remove(&self, id: &str) -> Result<bool, String> {
        let _held = held();
        let mut jobs = self.jobs()?;
        let before = jobs.len();

        jobs.retain(|job| job.id != id);

        let removed = jobs.len() != before;

        self.store(jobs).map(|_| removed)
    }

    pub fn shift(&self, offset: i32) -> Result<bool, String> {
        let _held = held();
        let mut jobs = self.jobs()?;
        let moved = jobs.iter().any(|job| job.offset != offset);

        if moved {
            jobs.iter_mut().for_each(|job| job.offset = offset);
            self.store(jobs)?;
        }

        Ok(moved)
    }
}

pub struct History(PathBuf);

impl History {
    pub fn at(folder: &Path) -> Self {
        Self(folder.join(RUNS))
    }

    pub fn all(&self) -> Result<Vec<Run>, String> {
        Ok(read(&self.0)?
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect())
    }

    pub fn of(&self, job: &str) -> Result<Vec<Run>, String> {
        let mut runs = self.all()?;

        runs.retain(|run| run.job == job);
        Ok(runs)
    }

    fn claims(&self) -> PathBuf {
        self.0.with_file_name(CLAIMS)
    }

    pub fn claim(&self, job: &str, slot: i64) -> Result<bool, String> {
        let folder = self.claims();
        let path = folder.join(format!("{}-{slot}", Fingerprint::of(&job)));

        fs::create_dir_all(&folder).map_err(unwritten(&folder))?;

        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(unwritten(&path)(error)),
        }
    }

    pub fn release(&self, job: &str, slot: i64) {
        let prefix = format!("{}-", Fingerprint::of(&job));

        fs::read_dir(self.claims())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|claim| {
                claim
                    .file_name()
                    .to_string_lossy()
                    .strip_prefix(&prefix)
                    .and_then(|at| at.parse::<i64>().ok())
                    .is_some_and(|at| at < slot)
            })
            .for_each(|claim| drop(fs::remove_file(claim.path())));
    }

    pub fn append(&self, run: &Run) -> Result<(), String> {
        let _held = held();

        if let Some(parent) = self.0.parent() {
            fs::create_dir_all(parent).map_err(unwritten(parent))?;
        }

        let line = serde_json::to_string(run).map_err(|e| e.to_string())?;

        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0)
            .and_then(|mut file| writeln!(file, "{line}"))
            .map_err(unwritten(&self.0))?;

        self.trim()
    }

    fn trim(&self) -> Result<(), String> {
        let text = read(&self.0)?;
        let lines: Vec<&str> = text.lines().collect();

        if lines.len() > KEPT {
            let kept = lines[lines.len() - KEPT..].join("\n");

            fs::write(&self.0, format!("{kept}\n")).map_err(unwritten(&self.0))?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::{Status, Trigger};

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("sera-book-{name}-{}", std::process::id()));

        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn saves_replaces_and_removes_jobs() {
        let book = Book::at(&scratch("jobs"));
        let job = |id: &str, name: &str| Job {
            id: id.into(),
            name: name.into(),
            ..Job::default()
        };

        assert!(book.jobs().unwrap().is_empty());
        book.save(job("a", "Morning")).unwrap();
        book.save(job("b", "Evening")).unwrap();
        book.save(job("a", "Early")).unwrap();

        let names: Vec<_> = book.jobs().unwrap().into_iter().map(|j| j.name).collect();

        assert_eq!(names, ["Early", "Evening"]);
        assert!(book.remove("a").unwrap());
        assert!(!book.remove("a").unwrap());
        assert_eq!(book.job("b").unwrap().unwrap().name, "Evening");

        assert!(book.shift(60).unwrap());
        assert!(!book.shift(60).unwrap());
        assert_eq!(book.job("b").unwrap().unwrap().offset, 60);
    }

    #[test]
    fn unreadable_schedules_are_reported_and_never_overwritten() {
        let folder = scratch("broken");
        let book = Book::at(&folder);

        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(JOBS), "{ \"jobs\": [").unwrap();

        assert!(book.jobs().unwrap_err().contains(JOBS));
        assert!(book.save(Job::default()).is_err());
        assert!(book.remove("a").is_err());

        let kept = fs::read_to_string(folder.join(JOBS)).unwrap();

        assert_eq!(kept, "{ \"jobs\": [");
    }

    #[test]
    fn a_slot_is_claimed_once() {
        let history = History::at(&scratch("claims"));

        assert!(history.claim("a", 10).unwrap());
        assert!(!history.claim("a", 10).unwrap());
        assert!(history.claim("b", 10).unwrap());
        assert!(history.claim("a", 20).unwrap());

        history.release("a", 20);

        assert!(history.claim("a", 10).unwrap());
        assert!(!history.claim("a", 20).unwrap());
        assert!(!history.claim("b", 10).unwrap());
    }

    #[test]
    fn appends_runs_as_json_lines() {
        let history = History::at(&scratch("runs"));
        let run = |job: &str, status| Run {
            job: job.into(),
            status,
            trigger: Trigger::Cli,
            ..Run::default()
        };

        history.append(&run("a", Status::Ok)).unwrap();
        history.append(&run("b", Status::Failed)).unwrap();
        history.append(&run("a", Status::Failed)).unwrap();

        assert_eq!(history.all().unwrap().len(), 3);
        assert_eq!(history.of("a").unwrap().len(), 2);
        assert_eq!(history.of("a").unwrap()[1].status, Status::Failed);
    }

    #[test]
    fn the_folder_follows_the_scratch_config() {
        assert!(folder().ends_with(FOLDER));
    }
}
