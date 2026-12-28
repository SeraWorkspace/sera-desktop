use std::{path::Path, time::Duration};

use sera_desktop_core::{
    schedule::{
        self, finish, folder, kind, post_with, stamp, Book, History, Job, Run, Status, Target,
        Trigger,
    },
    Session,
};

use ureq::{
    tls::{RootCerts, TlsConfig, TlsProvider},
    Agent,
};

use crate::cli::{render, verb::Verb};

type Action = fn(&[String]) -> Result<String, String>;

const ACTIONS: [(&str, &str, Action); 4] = [
    ("list", "every saved schedule and its next run", list),
    (
        "run",
        "<schedule | file> [--export <file>] [--limit <minutes>]  run now, headless",
        run,
    ),
    ("due", "run every schedule that is due, then exit", due),
    (
        "history",
        "[schedule]  the last runs with their status",
        history,
    ),
];

const SHOWN: usize = 20;
const EXPORT: &str = "--export";
const LIMIT: &str = "--limit";
const PATIENCE: Duration = Duration::from_secs(30);

const EXTENSIONS: [(&str, &str); 3] = [
    ("sera", "project"),
    ("ipynb", "notebook"),
    ("json", "project"),
];

fn post(url: &str, body: &str) -> Result<(), String> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();

    let agent: Agent = Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(PATIENCE))
        .build()
        .into();

    agent
        .post(url)
        .header("content-type", "application/json")
        .send(body)
        .map(drop)
        .map_err(|error| error.to_string())
}

fn book() -> (Book, History) {
    let folder = folder();

    post_with(Box::new(post));

    (Book::at(&folder), History::at(&folder))
}

fn list(_: &[String]) -> Result<String, String> {
    let (book, _) = book();
    let at = schedule::now();

    let jobs = book.jobs()?;

    if jobs.is_empty() {
        return Ok(format!(
            "no schedule in {}: add one in View > Scheduled runs",
            folder().display()
        ));
    }

    let rows = jobs.into_iter().map(|job| {
        let cron = schedule::Cron::parse(&job.cron);

        let next = cron
            .as_ref()
            .ok()
            .filter(|_| job.enabled)
            .and_then(|cron| cron.next(at, job.offset))
            .map_or_else(|| "off".to_owned(), stamp);

        [
            job.id.clone(),
            job.name.clone(),
            cron.map(|c| c.describe()).unwrap_or_else(|e| e),
            format!("next {next}"),
        ]
    });

    Ok(format!(
        "schedules in {}\n{}",
        folder().display(),
        render::grid(rows)
    ))
}

fn option(args: &[String], name: &str, sample: &str) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|arg| arg == name) else {
        return Ok(None);
    };

    args.get(at + 1)
        .cloned()
        .map(Some)
        .ok_or_else(|| format!("{name} needs a value, such as {name} {sample}"))
}

fn limit(args: &[String]) -> Result<Option<f64>, String> {
    option(args, LIMIT, "90")?
        .map(|text| {
            text.parse()
                .map_err(|_| format!("{text} is not a number of minutes"))
                .and_then(schedule::bounded)
        })
        .transpose()
}

fn adhoc(path: &str, export: Option<String>) -> Result<Job, String> {
    let extension = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let kind = EXTENSIONS
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, kind)| *kind)
        .ok_or_else(|| {
            format!(
                "{path} is not a schedule, a project (.sera) or a notebook (.ipynb): \
                 `schedule list` shows the schedules"
            )
        })?;

    Ok(Job {
        id: format!("cli:{path}"),
        name: Path::new(path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        target: Target {
            kind: kind.to_owned(),
            path: path.to_owned(),
            export,
            ..Target::default()
        },
        ..Job::default()
    })
}

fn line(run: &Run) -> String {
    let status = match run.status {
        Status::Ok => "ok",
        Status::Failed => "failed",
        Status::Skipped => "skipped",
    };

    format!(
        "{} {status} · {} rows · {:.0} ms · {}",
        run.name,
        run.rows,
        run.elapsed,
        match run.fingerprint.is_empty() {
            true => "no fingerprint".to_owned(),
            false => format!("fingerprint {}", run.fingerprint),
        }
    )
}

fn report(run: &Run) -> Result<String, String> {
    let text = std::iter::once(line(run))
        .chain(run.outputs.iter().map(|o| format!("wrote {o}")))
        .chain(run.log.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n");

    match run.status {
        Status::Failed => Err(text),
        _ => Ok(text),
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let name = args.first().ok_or("run needs a schedule or a file")?;
    let (book, history) = book();
    let export = option(args, EXPORT, "out/sales.csv")?;
    let limit = limit(args)?;

    let mut job = match book.job(name)? {
        Some(mut job) => {
            job.target.export = export.or(job.target.export);
            job
        }
        None => adhoc(name, export)?,
    };

    job.target.limit = limit.or(job.target.limit);

    kind(&job.target.kind).ok_or_else(|| schedule::unknown(&job.target.kind))?;

    let mut run = schedule::execute(&job, Trigger::Cli, None);

    finish(&job, &mut run, &history);
    report(&run)
}

fn summary(runs: &[Run]) -> Result<String, String> {
    if runs.is_empty() {
        return Ok("nothing is due".to_owned());
    }

    let reports: Vec<_> = runs.iter().map(report).collect();
    let failed = reports.iter().any(Result::is_err);

    let text = reports
        .into_iter()
        .map(|report| report.unwrap_or_else(|error| error))
        .collect::<Vec<_>>()
        .join("\n");

    match failed {
        true => Err(text),
        false => Ok(text),
    }
}

fn due(_: &[String]) -> Result<String, String> {
    let (book, history) = book();

    summary(&schedule::tick(&book, &history, schedule::now())?)
}

fn history(args: &[String]) -> Result<String, String> {
    let (_, history) = book();

    let runs = match args.first() {
        Some(job) => history.of(job)?,
        None => history.all()?,
    };

    let rows = runs.iter().rev().take(SHOWN).map(|run| {
        [
            stamp(run.started),
            format!("{:?}", run.trigger).to_lowercase(),
            line(run),
        ]
    });

    Ok(render::grid(rows))
}

fn usage() -> String {
    let rows = ACTIONS
        .iter()
        .map(|(name, help, _)| [format!("schedule {name}"), help.to_string()]);

    format!("usage:\n{}", render::grid(rows))
}

fn schedule(_: &mut Session, args: &[String]) -> Result<String, String> {
    let Some((name, rest)) = args.split_first() else {
        return Ok(usage());
    };

    ACTIONS
        .iter()
        .find(|(action, _, _)| action == name)
        .map(|(_, _, action)| action(rest))
        .unwrap_or_else(|| Err(format!("no schedule action named {name}\n{}", usage())))
}

inventory::submit! {
    Verb(
        "schedule",
        "<list | run | due | history>",
        "Scheduled runs: list them, run one headless, or run what is due",
        schedule,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_becomes_an_adhoc_job_of_the_right_kind() {
        let job = adhoc("reports/q4.sera", Some("out.csv".into())).unwrap();

        assert_eq!(job.target.kind, "project");
        assert_eq!(job.name, "q4.sera");
        assert_eq!(job.target.export.as_deref(), Some("out.csv"));
        assert_eq!(adhoc("n.ipynb", None).unwrap().target.kind, "notebook");
        assert!(adhoc("photo.png", None).is_err());
    }

    #[test]
    fn unknown_actions_show_the_usage() {
        let mut session = Session::default();
        let error = schedule(&mut session, &["fly".into()]).unwrap_err();

        assert!(error.contains("schedule run"));
        assert!(schedule(&mut session, &[])
            .unwrap()
            .contains("schedule due"));
        assert_eq!(
            option(&["a".into(), EXPORT.into(), "b".into()], EXPORT, "c"),
            Ok(Some("b".into()))
        );
        assert!(option(&["a".into(), EXPORT.into()], EXPORT, "c")
            .unwrap_err()
            .contains("needs a value"));
    }

    #[test]
    fn one_failed_run_fails_the_whole_command() {
        let failed = Run {
            name: "night".into(),
            status: Status::Failed,
            log: vec!["no file".into()],
            ..Run::default()
        };

        assert!(summary(&[]).is_ok());
        assert!(summary(&[Run::default()]).is_ok());

        let error = summary(&[Run::default(), failed]).unwrap_err();

        assert!(error.contains("night failed"));
        assert!(error.contains("no file"));
    }
}
