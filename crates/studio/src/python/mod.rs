use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::Value;

use sera_desktop_core::{sink, store::Table};

pub mod flow;

pub use flow::Flows;

const LIMIT: usize = 1 << 16;
const POLL: Duration = Duration::from_millis(40);
const INPUTS: [&str; 2] = ["script.py", "table.csv"];

static RUNS: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Serialize)]
pub struct Chart {
    pub title: String,
    pub html: String,
}

#[derive(Debug, Serialize)]
pub struct Run {
    pub ok: bool,
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub charts: Vec<Chart>,
    pub elapsed: f64,
    pub stopped: bool,
    pub result: Option<Returned>,
}

#[derive(Debug, Serialize, PartialEq)]
pub enum Returned {
    #[serde(rename = "file")]
    File(PathBuf),
    #[serde(rename = "skipped")]
    Skipped(String),
}

pub struct Runner(pub &'static str, pub &'static str);

pub const SCRIPT: Runner = Runner("bridge.py", include_str!("bridge.py"));
pub const FLOW: Runner = Runner("flow.py", include_str!("flow.py"));

pub struct Job<'a> {
    pub runner: &'a Runner,
    pub table: &'a Table,
    pub code: &'a str,
    pub working: Option<&'a Path>,
    pub extra: &'a [String],
}

pub struct Bridge {
    pub interpreter: String,
    pub timeout: Duration,
    pub cancel: Option<Arc<AtomicBool>>,
    pub keep: Option<PathBuf>,
}

pub const SETTING: &str = "python";

pub fn chosen(settings: &crate::Settings, asked: Option<&str>) -> String {
    let saved = settings.get(SETTING);
    let picked = asked.or_else(|| saved.as_ref().and_then(Value::as_str));
    picked
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| interpreter().to_owned(), str::to_owned)
}

pub fn interpreter() -> &'static str {
    match cfg!(windows) {
        true => "python",
        false => "python3",
    }
}

pub(crate) fn clip(text: String) -> String {
    let from = text.len().saturating_sub(LIMIT);
    let from = (from..=text.len())
        .find(|at| text.is_char_boundary(*at))
        .unwrap_or_default();
    text[from..].to_owned()
}

fn returned(output: &Path, keep: Option<&Path>) -> Option<Returned> {
    let found: Value =
        serde_json::from_str(&fs::read_to_string(output.join("result.json")).ok()?).ok()?;
    if let Some(kind) = found["skipped"].as_str() {
        return Some(Returned::Skipped(kind.to_owned()));
    }
    let file = found["file"].as_str()?;
    let keep = keep?;
    fs::create_dir_all(keep).ok()?;
    let stamp = RUNS.fetch_add(1, Ordering::SeqCst);
    let extension = Path::new(file).extension()?.to_string_lossy().into_owned();
    let target = keep.join(format!("result-{}-{stamp}.{extension}", std::process::id()));
    fs::copy(output.join(file), &target).ok()?;
    Some(Returned::File(target))
}

fn charts(output: &Path) -> Vec<Chart> {
    fs::read_to_string(output.join("charts.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|chart| {
            Some(Chart {
                title: chart["title"].as_str()?.to_owned(),
                html: fs::read_to_string(output.join(chart["file"].as_str()?)).ok()?,
            })
        })
        .collect()
}

impl Default for Bridge {
    fn default() -> Self {
        Self {
            interpreter: interpreter().to_owned(),
            timeout: Duration::from_secs(120),
            cancel: None,
            keep: None,
        }
    }
}

impl Bridge {
    pub fn run(&self, table: &Table, code: &str, working: Option<&Path>) -> io::Result<Run> {
        let job = Job {
            runner: &SCRIPT,
            table,
            code,
            working,
            extra: &[],
        };
        self.launch(&job, |_| {})
    }

    pub fn launch(&self, job: &Job, tick: impl FnMut(&Path)) -> io::Result<Run> {
        let folder = std::env::temp_dir().join(format!(
            "sera-python-{}-{}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(folder.join("output"))?;
        let result = self.within(&folder, job, tick);
        let _ = fs::remove_dir_all(&folder);
        result
    }

    fn within(&self, folder: &Path, job: &Job, mut tick: impl FnMut(&Path)) -> io::Result<Run> {
        let csv = sink::find("csv")
            .ok_or_else(|| io::Error::other("no csv writer"))?
            .bytes(job.table)?;
        let files = [job.runner.0, INPUTS[0], INPUTS[1]];
        let contents: [&[u8]; 3] = [job.runner.1.as_bytes(), job.code.as_bytes(), &csv];
        files
            .iter()
            .zip(contents)
            .try_for_each(|(name, bytes)| fs::write(folder.join(name), bytes))?;
        let output = folder.join("output");
        let started = Instant::now();
        let mut child = Command::new(&self.interpreter)
            .args(files.iter().map(|name| folder.join(name)))
            .arg(&output)
            .args(job.extra)
            .current_dir(job.working.filter(|w| w.is_dir()).unwrap_or(folder))
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::null())
            .stdout(fs::File::create(folder.join("stdout.txt"))?)
            .stderr(fs::File::create(folder.join("stderr.txt"))?)
            .spawn()
            .map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("could not start {}: {error}", self.interpreter),
                )
            })?;
        let status = loop {
            tick(&output);
            if let Some(status) = child.try_wait()? {
                break Some(status);
            }
            let cancelled = self
                .cancel
                .as_ref()
                .is_some_and(|cancel| cancel.load(Ordering::SeqCst));
            if cancelled || started.elapsed() > self.timeout {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            thread::sleep(POLL);
        };
        tick(&output);
        let read = |name: &str| clip(fs::read_to_string(folder.join(name)).unwrap_or_default());
        Ok(Run {
            ok: status.is_some_and(|s| s.success()),
            status: status.and_then(|s| s.code()),
            stdout: read("stdout.txt"),
            stderr: read("stderr.txt"),
            charts: charts(&output),
            elapsed: started.elapsed().as_secs_f64(),
            stopped: status.is_none(),
            result: returned(&output, self.keep.as_deref()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sera_desktop_core::store::TableBuilder;

    fn available() -> bool {
        Command::new(interpreter())
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
    }

    fn table() -> Table {
        let mut builder = TableBuilder::new(["region", "sales"]);
        builder.push_row(["north", "120"]);
        builder.push_row(["south", "80"]);
        builder.finish()
    }

    #[test]
    fn runs_a_script_on_the_table_and_returns_its_charts() {
        if !available() {
            return;
        }
        let code = "class Chart:\n    def __init__(self, html):\n        self.html = html\n\nprint(len(rows), sum(r['sales'] for r in rows))\nshow(Chart('<p>one</p>'), 'First')\n";
        let run = Bridge::default().run(&table(), code, None).unwrap();
        assert!(run.ok, "{}", run.stderr);
        assert_eq!(run.stdout.trim(), "2 200.0");
        assert_eq!(run.charts[0].title, "First");
        assert_eq!(run.charts[0].html, "<p>one</p>");
    }

    #[test]
    fn a_result_that_is_not_a_frame_is_named_and_none_is_kept_without_a_folder() {
        if !available() {
            return;
        }
        let listed = Bridge::default()
            .run(&table(), "result = [r['sales'] for r in rows]\n", None)
            .unwrap();
        assert_eq!(listed.result, Some(Returned::Skipped("list".into())));
        let plain = Bridge::default().run(&table(), "x = 1\n", None).unwrap();
        assert_eq!(plain.result, None);
    }

    #[test]
    fn errors_and_endless_scripts_are_reported() {
        if !available() {
            return;
        }
        let failed = Bridge::default()
            .run(&table(), "x = 1\nraise ValueError('bad sales')\n", None)
            .unwrap();
        assert!(
            !failed.ok && failed.stderr.contains("bad sales") && failed.stderr.contains("line 2")
        );
        let endless = Bridge {
            timeout: Duration::from_millis(600),
            ..Bridge::default()
        };
        let stopped = endless
            .run(&table(), "while True:\n    pass\n", None)
            .unwrap();
        assert!(stopped.stopped && !stopped.ok);
        let missing = Bridge {
            interpreter: "sera-no-such-python".into(),
            ..Bridge::default()
        };
        assert!(missing.run(&table(), "", None).is_err());
    }
}
