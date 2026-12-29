use std::{
    collections::HashSet,
    sync::{Mutex, MutexGuard},
    thread,
};

use super::{due, finish, kind, last, started, Book, Due, History, Job, Lane, Run};

const STOPPED: &str = "a scheduled run stopped unexpectedly, see the crash reports";

type Name = Option<String>;
type Done<'a> = &'a (dyn Fn(&Run) + Sync);

#[derive(Default)]
pub struct Scheduler(Mutex<HashSet<Name>>);

struct Turn<'a>(&'a Scheduler, Name);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.taken().remove(&self.1);
    }
}

fn lane(job: &Job) -> Lane {
    kind(&job.target.kind).map_or(Lane::Shared, |kind| kind.lane())
}

impl Scheduler {
    fn taken(&self) -> MutexGuard<'_, HashSet<Name>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn take(&self, name: Name) -> Option<Turn<'_>> {
        self.taken().insert(name.clone()).then(|| Turn(self, name))
    }

    fn play(
        &self,
        (job, due): &(Job, Due),
        history: &History,
        done: Done,
    ) -> Result<Option<Run>, String> {
        let (Due::Now(slot) | Due::Missed { slot, .. }) = *due else {
            return Ok(None);
        };

        let Some(_turn) = self.take(Some(job.id.clone())) else {
            return Ok(None);
        };

        if !history.claim(&job.id, slot)? {
            return Ok(None);
        }

        let run = started(job, *due).map(|mut run| {
            finish(job, &mut run, history);
            history.release(&job.id, slot);
            done(&run);
            run
        });

        Ok(run)
    }

    pub fn tick(
        &self,
        book: &Book,
        history: &History,
        at: i64,
        done: Done,
    ) -> Result<Vec<Run>, String> {
        let past = history.all()?;

        let (apart, shared): (Vec<_>, Vec<_>) = book
            .jobs()?
            .into_iter()
            .map(|job| {
                let due = due(&job, last(&past, &job.id), at);

                (job, due)
            })
            .filter(|(_, due)| matches!(due, Due::Now(_) | Due::Missed { .. }))
            .partition(|(job, _)| lane(job) == Lane::Apart);

        let played = thread::scope(|scope| {
            let threads: Vec<_> = apart
                .iter()
                .map(|ready| scope.spawn(move || self.play(ready, history, done)))
                .collect();

            let turn = self.take(None);

            let mut played: Vec<_> = shared
                .iter()
                .filter(|_| turn.is_some())
                .map(|ready| self.play(ready, history, done))
                .collect();

            drop(turn);

            played.extend(
                threads
                    .into_iter()
                    .map(|thread| thread.join().unwrap_or_else(|_| Err(STOPPED.to_owned()))),
            );
            played
        });

        played.into_iter().filter_map(Result::transpose).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
        sync::mpsc,
        time::Duration,
    };

    use serde_json::json;

    use super::*;
    use crate::schedule::{at, Status, Target};

    fn python() -> Option<String> {
        ["python", "python3"]
            .into_iter()
            .find(|name| {
                Command::new(name)
                    .arg("--version")
                    .output()
                    .is_ok_and(|output| output.status.success())
            })
            .map(str::to_owned)
    }

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-scheduler-{name}-{}", std::process::id()));

        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn notebook(folder: &Path, id: &str, code: &str, python: &str, limit: f64) -> Job {
        let path = folder.join(format!("{id}.ipynb"));
        let cells = json!({ "cells": [{ "cell_type": "code", "source": code }] });

        fs::write(&path, cells.to_string()).unwrap();

        Job {
            id: id.into(),
            name: id.into(),
            cron: "0 7 * * *".into(),
            created: at(2026, 12, 1, 0, 0),
            target: Target {
                kind: "notebook".into(),
                path: path.display().to_string(),
                interpreter: Some(python.into()),
                limit: Some(limit),
                ..Target::default()
            },
            ..Job::default()
        }
    }

    #[test]
    fn a_notebook_past_its_limit_fails_while_the_other_jobs_run() {
        let Some(python) = python() else {
            return;
        };

        let folder = scratch("limit");
        let (book, history) = (Book::at(&folder), History::at(&folder));
        let slot = at(2026, 12, 25, 7, 0);

        let endless = "import subprocess, sys\n\
             child = 'import pathlib, time; time.sleep(9); pathlib.Path(\"late.txt\").touch()'\n\
             subprocess.Popen([sys.executable, '-c', child]).wait()";

        book.save(notebook(&folder, "endless", endless, &python, 0.07))
            .unwrap();
        book.save(notebook(&folder, "second", "print('ran')", &python, 5.0))
            .unwrap();

        let (sender, receiver) = mpsc::channel();
        let clock = std::time::Instant::now();
        let runs = Scheduler::default()
            .tick(&book, &history, slot, &|run| {
                sender.clone().send(run.job.clone()).unwrap()
            })
            .unwrap();

        let of = |id: &str| runs.iter().find(|run| run.job == id).unwrap();

        assert_eq!(receiver.recv().unwrap(), "second");
        assert_eq!(of("second").status, Status::Ok, "{:?}", of("second").log);
        assert_eq!(of("endless").status, Status::Failed);
        assert!(of("endless").log.last().unwrap().contains("0.07 minutes"));
        assert_eq!(history.all().unwrap().len(), 2);

        thread::sleep(Duration::from_secs(11).saturating_sub(clock.elapsed()));

        assert!(!folder.join("late.txt").exists());
    }

    #[test]
    fn a_notebook_that_asks_for_input_fails_at_once() {
        let Some(python) = python() else {
            return;
        };

        let folder = scratch("input");
        let job = notebook(&folder, "asks", "input('name? ')", &python, 5.0);
        let run = crate::schedule::execute(&job, crate::schedule::Trigger::Manual, None);

        assert_eq!(run.status, Status::Failed);
        assert!(
            run.log.last().unwrap().contains("EOFError"),
            "{:?}",
            run.log
        );
    }

    #[test]
    fn a_job_still_running_is_not_started_again() {
        let scheduler = Scheduler::default();
        let turn = scheduler.take(Some("daily".into()));

        assert!(turn.is_some());
        assert!(scheduler.take(Some("daily".into())).is_none());
        assert!(scheduler.take(Some("weekly".into())).is_some());
        assert!(scheduler.take(None).is_some());

        drop(turn);

        assert!(scheduler.take(Some("daily".into())).is_some());
    }
}
