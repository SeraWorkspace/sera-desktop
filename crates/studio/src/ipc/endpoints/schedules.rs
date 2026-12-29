use std::path::Path;

use serde_json::{json, Value};

use sera_desktop_core::schedule::{
    self, cadence, cadences, finish, kind, kinds, notifiers, Cron, Job, Lane, Run, Trigger,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    Studio,
};

const UPCOMING: usize = 5;
const HISTORY: usize = 200;

fn options(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let kinds: Vec<Value> = kinds()
        .iter()
        .map(|k| json!({ "id": k.id(), "title": k.title(), "limited": k.lane() == Lane::Apart }))
        .collect();

    let cadences: Vec<Value> = cadences()
        .iter()
        .map(|c| json!({ "id": c.id(), "title": c.title(), "fields": c.fields() }))
        .collect();

    let notifiers: Vec<Value> = notifiers()
        .iter()
        .map(|n| json!({ "id": n.id(), "title": n.title() }))
        .collect();

    Ok(json!({
        "kinds": kinds,
        "cadences": cadences,
        "notifiers": notifiers,
        "limit": schedule::LIMIT,
        "longest": schedule::LONGEST,
    }))
}

fn unrepeated(id: &str) -> Fault {
    let known: Vec<_> = cadences().iter().map(|c| c.id()).collect();

    Fault::new(format!(
        "no cadence named {id}: choose {}",
        known.join(", ")
    ))
}

fn cron(args: &Value) -> Result<Cron, Fault> {
    match arg::<String>(args, "cadence") {
        Ok(id) => cadence(&id)
            .ok_or_else(|| unrepeated(&id))?
            .build(&args["params"])
            .map_err(Fault::new),
        Err(_) => Cron::parse(&arg::<String>(args, "cron")?).map_err(Fault::new),
    }
}

fn described(cron: &Cron, offset: i32, after: i64) -> Value {
    json!({
        "cron": cron.text(),
        "words": cron.describe(),
        "upcoming": cron.upcoming(after, offset, UPCOMING),
    })
}

fn preview(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let offset = arg::<i32>(args, "offset").unwrap_or(0);

    Ok(described(&cron(args)?, offset, schedule::now()))
}

fn shown(job: &Job, runs: &[Run], at: i64) -> Value {
    let last = runs.iter().rev().find(|run| run.job == job.id);
    let parsed = Cron::parse(&job.cron);

    let next = parsed
        .as_ref()
        .ok()
        .filter(|_| job.enabled)
        .and_then(|cron| cron.next(at, job.offset));

    json!({
        "job": job,
        "words": parsed.map_or_else(|error| error, |cron| cron.describe()),
        "next": next,
        "last": last,
        "runs": runs.iter().filter(|run| run.job == job.id).count(),
    })
}

fn list(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let runs = studio.schedules.history().all().map_err(Fault::new)?;
    let at = schedule::now();

    let jobs: Vec<Value> = studio
        .schedules
        .book()
        .jobs()
        .map_err(Fault::new)?
        .iter()
        .map(|job| shown(job, &runs, at))
        .collect();

    let recent: Vec<&Run> = runs.iter().rev().take(HISTORY).collect();

    Ok(json!({
        "jobs": jobs,
        "runs": recent,
        "folder": studio.schedules.folder(),
    }))
}

fn identity(name: &str, at: i64) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();

    let slug = slug.trim_matches('-');

    match slug.is_empty() {
        true => format!("job-{at:x}"),
        false => format!("{slug}-{at:x}"),
    }
}

fn checked(mut job: Job, args: &Value) -> Result<Job, Fault> {
    if job.name.trim().is_empty() {
        return Err(Fault::new("give the schedule a name"));
    }

    kind(&job.target.kind).ok_or_else(|| Fault::new(schedule::unknown(&job.target.kind)))?;

    if job.target.path.is_empty() {
        return Err(Fault::new("choose the file to run"));
    }

    if !Path::new(&job.target.path).is_file() {
        return Err(Fault::new(format!(
            "{} is not a file: it may have moved, choose it again",
            job.target.path
        )));
    }

    if let Some(minutes) = job.target.limit {
        schedule::bounded(minutes).map_err(Fault::new)?;
    }

    if args.get("cadence").is_some() {
        job.cron = cron(args)?.text().to_owned();
    }

    Cron::parse(&job.cron).map_err(Fault::new)?;
    Ok(job)
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let at = schedule::now();
    let mut job = checked(arg::<Job>(args, "job")?, args)?;

    if job.id.is_empty() {
        job.id = identity(&job.name, at);
    }

    if job.created == 0 {
        job.created = at;
    }

    studio
        .schedules
        .book()
        .save(job.clone())
        .map_err(Fault::new)?;

    let runs = studio.schedules.history().all().map_err(Fault::new)?;

    Ok(shown(&job, &runs, at))
}

fn remove(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;
    let removed = studio.schedules.book().remove(&id).map_err(Fault::new)?;

    Ok(json!({ "id": id, "removed": removed }))
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let id: String = arg(args, "id")?;

    let job = studio
        .schedules
        .book()
        .job(&id)
        .map_err(Fault::new)?
        .ok_or_else(|| Fault::new(format!("no schedule named {id}: it may have been deleted")))?;

    let mut run = schedule::execute(&job, Trigger::Manual, None);

    finish(&job, &mut run, &studio.schedules.history());
    studio.schedules.announce(std::slice::from_ref(&run));

    Ok(json!(run))
}

fn tick(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!(studio.schedules.tick().map_err(Fault::new)?))
}

fn clock(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let offset: i32 = arg(args, "offset")?;
    let moved = studio.schedules.book().shift(offset).map_err(Fault::new)?;

    Ok(json!({ "moved": moved }))
}

inventory::submit! { Endpoint("schedules.options", options) }
inventory::submit! { Endpoint("schedules.preview", preview) }
inventory::submit! { Endpoint("schedules.list", list) }
inventory::submit! { Endpoint("schedules.save", save) }
inventory::submit! { Endpoint("schedules.remove", remove) }
inventory::submit! { Endpoint("schedules.run", run) }
inventory::submit! { Endpoint("schedules.tick", tick) }
inventory::submit! { Endpoint("schedules.clock", clock) }
inventory::submit! { Kind("schedule.save", "Saved a scheduled run") }
inventory::submit! { Kind("schedule.run", "Ran a schedule now") }
inventory::submit! { Trace("schedules.save", "schedule.save", Source::Result("/job/name")) }
inventory::submit! { Trace("schedules.run", "schedule.run", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-schedules-{name}-{}", std::process::id()));

        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn project(folder: &Path) -> std::path::PathBuf {
        let rows: String = (0..30).map(|i| format!("{},{}\n", i % 3, i)).collect();

        std::fs::write(folder.join("data.csv"), format!("group,value\n{rows}")).unwrap();

        let path = folder.join("weekly.sera");
        let project = json!({
            "format": "sera-project",
            "version": 1,
            "datasets": [{ "file": "data.csv" }]
        });

        std::fs::write(&path, project.to_string()).unwrap();
        path
    }

    #[test]
    fn previews_cadences_in_words_with_the_next_runs() {
        let studio = Studio::default();

        let preview = dispatch(
            &studio,
            "schedules.preview",
            &json!({ "cadence": "weekdays", "params": { "time": "07:30" } }),
        )
        .unwrap();

        assert_eq!(preview["cron"], "30 7 * * 1-5");
        assert_eq!(preview["words"], "Every weekday at 07:30");
        assert_eq!(preview["upcoming"].as_array().unwrap().len(), UPCOMING);

        let options = dispatch(&studio, "schedules.options", &Value::Null).unwrap();

        assert!(options["kinds"].as_array().unwrap().len() >= 4);
        assert!(dispatch(&studio, "schedules.preview", &json!({ "cron": "x" })).is_err());
    }

    #[test]
    fn saves_runs_and_lists_a_schedule_with_its_history() {
        let studio = Studio::default();
        let folder = scratch("flow");
        let path = project(&folder);

        studio.schedules.at(folder.join("book"));

        let saved = dispatch(
            &studio,
            "schedules.save",
            &json!({
                "job": {
                    "name": "Weekly refresh",
                    "target": { "kind": "project", "path": path, "export": folder.join("out.csv") },
                    "notices": [{ "kind": "desktop" }]
                },
                "cadence": "weekly",
                "params": { "weekday": 1, "time": "08:00" }
            }),
        )
        .unwrap();

        let id = saved["job"]["id"].as_str().unwrap().to_owned();

        assert!(id.starts_with("weekly-refresh-"));
        assert_eq!(saved["words"], "Every Monday at 08:00");

        let run = dispatch(&studio, "schedules.run", &json!({ "id": id })).unwrap();

        assert_eq!(run["status"], "ok", "{run}");
        assert_eq!(run["rows"], 30);
        assert!(folder.join("out.csv").exists());

        let listed = dispatch(&studio, "schedules.list", &Value::Null).unwrap();

        assert_eq!(listed["jobs"][0]["runs"], 1);
        assert_eq!(listed["jobs"][0]["last"]["trigger"], "manual");
        assert_eq!(listed["runs"].as_array().unwrap().len(), 1);

        dispatch(&studio, "schedules.remove", &json!({ "id": id })).unwrap();

        let listed = dispatch(&studio, "schedules.list", &Value::Null).unwrap();

        assert!(listed["jobs"].as_array().unwrap().is_empty());
    }

    #[test]
    fn refuses_schedules_without_a_name_or_a_file() {
        let studio = Studio::default();

        let save = |job: Value| dispatch(&studio, "schedules.save", &json!({ "job": job }));

        assert!(save(json!({ "name": "", "target": { "kind": "project" } })).is_err());
        assert!(save(json!({ "name": "x", "target": { "kind": "pigeon" } }))
            .unwrap_err()
            .to_string()
            .contains("pigeon"));
        assert!(
            save(json!({ "name": "x", "target": { "kind": "project", "path": "nope.sera" } }))
                .unwrap_err()
                .to_string()
                .contains("not a file")
        );
    }
}
