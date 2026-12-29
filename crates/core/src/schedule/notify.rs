use std::sync::OnceLock;

use serde_json::json;

use super::{Job, Notice, Run, Status};

pub type Post = Box<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;
pub type Show = Box<dyn Fn(&str, &str) + Send + Sync>;
pub type Deliver = fn(&Notice, &Job, &Run) -> Result<(), String>;

static POST: OnceLock<Post> = OnceLock::new();
static SHOW: OnceLock<Show> = OnceLock::new();

pub fn post_with(post: Post) {
    let _ = POST.set(post);
}

pub fn desktop_with(show: Show) {
    let _ = SHOW.set(show);
}

pub struct Notifier(pub &'static str, pub &'static str, pub Deliver);

inventory::collect!(Notifier);

impl Notifier {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }
}

pub fn all() -> Vec<&'static Notifier> {
    let mut notifiers: Vec<_> = inventory::iter::<Notifier>.into_iter().collect();

    notifiers.sort_by_key(|n| n.0);
    notifiers
}

fn find(id: &str) -> Option<&'static Notifier> {
    inventory::iter::<Notifier>.into_iter().find(|n| n.0 == id)
}

fn headline(job: &Job, run: &Run) -> (String, String) {
    let title = match run.status {
        Status::Ok => format!("{} ran", job.name),
        Status::Failed => format!("{} failed", job.name),
        Status::Skipped => format!("{} was skipped", job.name),
    };

    let body = match run.status {
        Status::Ok => format!("{} rows in {:.0} ms", run.rows, run.elapsed),
        _ => run.log.last().cloned().unwrap_or_default(),
    };

    (title, body)
}

fn desktop(_: &Notice, job: &Job, run: &Run) -> Result<(), String> {
    let (title, body) = headline(job, run);

    match SHOW.get() {
        Some(show) => show(&title, &body),
        None => eprintln!("{title}: {body}"),
    }

    Ok(())
}

fn webhook(notice: &Notice, job: &Job, run: &Run) -> Result<(), String> {
    let address = notice.address.trim();

    if !(address.starts_with("https://") || address.starts_with("http://")) {
        return Err(format!(
            "`{address}` is not a web address, start it with https://"
        ));
    }

    let (title, body) = headline(job, run);

    let payload = json!({
        "text": format!("{title}: {body}"),
        "job": job.id,
        "name": job.name,
        "run": run,
    });

    let post = POST.get().ok_or("this build cannot send web requests")?;

    post(address, &payload.to_string())
}

inventory::submit! { Notifier("desktop", "Desktop notification", desktop) }
inventory::submit! { Notifier("webhook", "Webhook", webhook) }

pub fn deliver(job: &Job, run: &Run) -> Vec<String> {
    job.notices
        .iter()
        .filter(|notice| !notice.failures || run.status == Status::Failed)
        .filter_map(|notice| {
            let sent = find(&notice.kind)
                .ok_or_else(|| {
                    let known: Vec<_> = all().iter().map(|n| n.id()).collect();

                    format!(
                        "no notifier named {}: choose {}",
                        notice.kind,
                        known.join(", ")
                    )
                })
                .and_then(|notifier| (notifier.2)(notice, job, run));

            sent.err()
                .map(|error| format!("{} notification: {error}", notice.kind))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivers_only_what_the_job_asked_for() {
        let notice = |kind: &str, address: &str, failures| Notice {
            kind: kind.into(),
            address: address.into(),
            failures,
        };

        let job = Job {
            name: "Morning".into(),
            notices: vec![
                notice("desktop", "", false),
                notice("webhook", "ftp://nope", true),
                notice("pigeon", "", false),
            ],
            ..Job::default()
        };

        let ok = Run::default();
        let failed = Run {
            status: Status::Failed,
            log: vec!["no file".into()],
            ..Run::default()
        };

        assert_eq!(
            deliver(&job, &ok),
            ["pigeon notification: no notifier named pigeon: choose desktop, webhook"]
        );
        assert_eq!(deliver(&job, &failed).len(), 2);
        assert_eq!(
            headline(&job, &failed),
            ("Morning failed".into(), "no file".into())
        );

        let ids: Vec<_> = all().iter().map(|n| n.id()).collect();

        assert_eq!(ids, ["desktop", "webhook"]);
    }
}
