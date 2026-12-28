mod book;
mod cadence;
mod cron;
mod notebook;
mod notify;
mod process;
mod project;
mod report;
mod scheduler;

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{cache::Fingerprint, store::date::civil_from_days};

pub use book::{folder, Book, History};
pub use cadence::{all as cadences, find as cadence, Cadence};
pub use cron::{at, Cron};
pub use notify::{all as notifiers, deliver, desktop_with, post_with, Notifier};
pub use project::{entries, refresh};
pub use scheduler::Scheduler;

const GRACE: i64 = 5 * 60_000;
const MISSED: usize = 10_000;

pub const LIMIT: f64 = 60.0;
pub const LONGEST: f64 = 7.0 * 24.0 * 60.0;

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn stamp(at: i64) -> String {
    let minutes = at.div_euclid(60_000);
    let (year, month, day) = civil_from_days(minutes.div_euclid(1_440));
    let clock = minutes.rem_euclid(1_440);

    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02} UTC",
        clock / 60,
        clock % 60
    )
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Target {
    pub kind: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub export: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpreter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
}

pub fn bounded(minutes: f64) -> Result<f64, String> {
    match minutes > 0.0 && minutes <= LONGEST {
        true => Ok(minutes),
        false => Err(format!(
            "{minutes} is not a time limit: give the minutes, up to {LONGEST} (7 days)"
        )),
    }
}

impl Target {
    pub fn minutes(&self) -> f64 {
        self.limit
            .and_then(|minutes| bounded(minutes).ok())
            .unwrap_or(LIMIT)
    }

    pub fn patience(&self) -> Duration {
        Duration::from_secs_f64(self.minutes() * 60.0)
    }

    pub fn anchored(&self) -> Target {
        let folder = Path::new(&self.path).parent().unwrap_or(Path::new(""));

        let export = self
            .export
            .as_deref()
            .map(|export| match Path::new(export) {
                relative if relative.is_relative() && !export.is_empty() => {
                    folder.join(relative).display().to_string()
                }
                _ => export.to_owned(),
            });

        Target {
            export,
            ..self.clone()
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Notice {
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub address: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub failures: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub target: Target,
    pub cron: String,
    pub offset: i32,
    pub catch_up: bool,
    pub enabled: bool,
    pub notices: Vec<Notice>,
    pub created: i64,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            target: Target::default(),
            cron: "0 7 * * *".to_owned(),
            offset: 0,
            catch_up: false,
            enabled: true,
            notices: Vec::new(),
            created: 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Ok,
    Failed,
    Skipped,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Trigger {
    #[default]
    Schedule,
    CatchUp,
    Manual,
    Cli,
}

impl Trigger {
    fn scheduled(self) -> bool {
        matches!(self, Trigger::Schedule | Trigger::CatchUp)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Run {
    pub job: String,
    pub name: String,
    pub trigger: Trigger,
    pub slot: Option<i64>,
    pub started: i64,
    pub elapsed: f64,
    pub status: Status,
    pub rows: u64,
    pub columns: u64,
    pub fingerprint: String,
    pub outputs: Vec<String>,
    pub log: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub rows: u64,
    pub columns: u64,
    pub outputs: Vec<String>,
    pub fingerprints: Vec<Fingerprint>,
}

impl Outcome {
    pub fn fingerprint(&self) -> String {
        match self.fingerprints.as_slice() {
            [] => String::new(),
            [one] => one.to_string(),
            [first, rest @ ..] => rest
                .iter()
                .fold(*first, |all, next| all.combine(*next))
                .to_string(),
        }
    }
}

pub type Execute = fn(&Target, &mut Vec<String>) -> Result<Outcome, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Shared,
    Apart,
}

pub struct Kind(pub &'static str, pub &'static str, pub Execute, pub Lane);

inventory::collect!(Kind);

impl Kind {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn lane(&self) -> Lane {
        self.3
    }

    fn run(&self, target: &Target, log: &mut Vec<String>) -> Result<Outcome, String> {
        catch_unwind(AssertUnwindSafe(|| (self.2)(target, log)))
            .unwrap_or_else(|_| Err("the run stopped unexpectedly, see the crash reports".into()))
    }
}

pub fn kinds() -> Vec<&'static Kind> {
    let mut kinds: Vec<_> = inventory::iter::<Kind>.into_iter().collect();

    kinds.sort_by_key(|k| k.0);
    kinds
}

pub fn unknown(id: &str) -> String {
    let known: Vec<_> = kinds().iter().map(|k| k.id()).collect();

    format!("no run kind named {id}: choose {}", known.join(", "))
}

pub fn kind(id: &str) -> Option<&'static Kind> {
    inventory::iter::<Kind>.into_iter().find(|k| k.0 == id)
}

inventory::submit! { Kind("project", "Refresh a whole project", refresh, Lane::Shared) }
inventory::submit! { Kind("pipeline", "Run one dataset's pipeline", refresh, Lane::Shared) }
inventory::submit! { Kind("notebook", "Run a notebook", notebook::run, Lane::Apart) }
inventory::submit! { Kind("report", "Refresh a notebook report", report::run, Lane::Apart) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Off,
    Wait(i64),
    Now(i64),
    Missed { slot: i64, count: usize },
}

pub fn due(job: &Job, last: Option<i64>, now: i64) -> Due {
    let Ok(cron) = Cron::parse(&job.cron) else {
        return Due::Off;
    };

    if !job.enabled {
        return Due::Off;
    }

    let since = last.unwrap_or(job.created);

    let slots: Vec<i64> = std::iter::successors(cron.next(since, job.offset), |slot| {
        cron.next(*slot, job.offset)
    })
    .take_while(|slot| *slot <= now)
    .take(MISSED)
    .collect();

    match slots.as_slice() {
        [] => cron
            .next(since.max(now), job.offset)
            .map_or(Due::Off, Due::Wait),
        [.., slot] if now - slot <= GRACE => Due::Now(*slot),
        [.., slot] => Due::Missed {
            slot: *slot,
            count: slots.len(),
        },
    }
}

pub fn last(runs: &[Run], job: &str) -> Option<i64> {
    runs.iter()
        .filter(|run| run.job == job && run.trigger.scheduled())
        .filter_map(|run| run.slot)
        .max()
}

pub fn execute(job: &Job, trigger: Trigger, slot: Option<i64>) -> Run {
    let started = now();
    let clock = Instant::now();
    let mut log = Vec::new();

    let result = kind(&job.target.kind)
        .ok_or_else(|| unknown(&job.target.kind))
        .and_then(|kind| kind.run(&job.target.anchored(), &mut log));

    let mut run = Run {
        job: job.id.clone(),
        name: job.name.clone(),
        trigger,
        slot,
        started,
        elapsed: clock.elapsed().as_secs_f64() * 1000.0,
        ..Run::default()
    };

    match result {
        Ok(outcome) => {
            run.rows = outcome.rows;
            run.columns = outcome.columns;
            run.fingerprint = outcome.fingerprint();
            run.outputs = outcome.outputs;
        }
        Err(error) => {
            run.status = Status::Failed;
            log.push(error);
        }
    }

    run.log = log;
    run
}

pub fn skipped(job: &Job, slot: i64, count: usize) -> Run {
    Run {
        job: job.id.clone(),
        name: job.name.clone(),
        trigger: Trigger::Schedule,
        slot: Some(slot),
        started: now(),
        status: Status::Skipped,
        log: vec![format!(
            "missed {count} scheduled run{} while closed; catching up is off",
            if count == 1 { "" } else { "s" }
        )],
        ..Run::default()
    }
}

pub fn finish(job: &Job, run: &mut Run, history: &History) {
    if run.status != Status::Skipped {
        run.log.extend(deliver(job, run));
    }

    if let Err(error) = history.append(run) {
        run.log
            .push(format!("this run is not in the history: {error}"));
    }
}

fn started(job: &Job, due: Due) -> Option<Run> {
    match due {
        Due::Now(slot) => Some(execute(job, Trigger::Schedule, Some(slot))),
        Due::Missed { slot, .. } if job.catch_up => {
            Some(execute(job, Trigger::CatchUp, Some(slot)))
        }
        Due::Missed { slot, count } => Some(skipped(job, slot, count)),
        Due::Off | Due::Wait(_) => None,
    }
}

pub fn tick(book: &Book, history: &History, at: i64) -> Result<Vec<Run>, String> {
    Scheduler::default().tick(book, history, at, &|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(cron: &str) -> Job {
        Job {
            id: "daily".into(),
            cron: cron.into(),
            created: at(2026, 12, 1, 0, 0),
            ..Job::default()
        }
    }

    #[test]
    fn a_slot_is_due_now_within_the_grace_period() {
        let job = job("0 7 * * *");
        let last = Some(at(2026, 12, 24, 7, 0));

        assert_eq!(
            due(&job, last, at(2026, 12, 25, 6, 0)),
            Due::Wait(at(2026, 12, 25, 7, 0))
        );
        assert_eq!(
            due(&job, last, at(2026, 12, 25, 7, 2)),
            Due::Now(at(2026, 12, 25, 7, 0))
        );
    }

    #[test]
    fn slots_missed_while_closed_are_counted() {
        let job = job("0 7 * * *");

        assert_eq!(
            due(&job, Some(at(2026, 12, 22, 7, 0)), at(2026, 12, 25, 9, 0)),
            Due::Missed {
                slot: at(2026, 12, 25, 7, 0),
                count: 3
            }
        );
    }

    #[test]
    fn a_slot_on_time_runs_even_after_missed_ones() {
        let job = job("0 7 * * *");

        assert_eq!(
            due(&job, Some(at(2026, 12, 22, 7, 0)), at(2026, 12, 25, 7, 1)),
            Due::Now(at(2026, 12, 25, 7, 0))
        );
    }

    #[test]
    fn two_schedulers_share_a_slot_without_running_it_twice() {
        let folder = std::env::temp_dir().join(format!("sera-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (book, history) = (Book::at(&folder), History::at(&folder));
        let slot = at(2026, 12, 25, 7, 0);

        book.save(job("0 7 * * *")).unwrap();
        assert!(history.claim("daily", slot).unwrap());
        assert!(tick(&book, &history, slot).unwrap().is_empty());

        let next = at(2026, 12, 26, 7, 0);
        let runs = tick(&book, &history, next).unwrap();

        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].slot, Some(next));
        assert!(tick(&book, &history, next).unwrap().is_empty());
    }

    #[test]
    fn disabled_or_broken_jobs_never_run() {
        let mut off = job("0 7 * * *");

        off.enabled = false;
        assert_eq!(due(&off, None, at(2026, 12, 25, 7, 0)), Due::Off);
        assert_eq!(due(&job("nope"), None, at(2026, 12, 25, 7, 0)), Due::Off);
    }

    #[test]
    fn manual_runs_do_not_move_the_schedule() {
        let run = |trigger, slot| Run {
            job: "daily".into(),
            trigger,
            slot,
            ..Run::default()
        };

        let runs = [
            run(Trigger::Schedule, Some(10)),
            run(Trigger::Manual, Some(50)),
            run(Trigger::CatchUp, Some(30)),
        ];

        assert_eq!(last(&runs, "daily"), Some(30));
        assert_eq!(last(&runs, "other"), None);
    }

    #[test]
    fn a_relative_export_lands_next_to_the_file() {
        let target = |export: &str| Target {
            path: Path::new("work").join("q4.sera").display().to_string(),
            export: Some(export.into()),
            ..Target::default()
        };

        let anchored = target("out.csv").anchored().export.unwrap();
        let absolute = std::env::temp_dir().join("out.csv").display().to_string();

        assert_eq!(Path::new(&anchored), Path::new("work").join("out.csv"));
        assert_eq!(target(&absolute).anchored().export.unwrap(), absolute);
    }

    #[test]
    fn an_unknown_kind_is_a_failed_run_with_its_reason() {
        let mut job = job("0 7 * * *");

        job.target.kind = "spreadsheet".into();

        let run = execute(&job, Trigger::Manual, None);

        assert_eq!(run.status, Status::Failed);
        assert!(run.log[0].contains("spreadsheet"));
        assert!(kinds().iter().any(|k| k.id() == "project"));
    }
}
