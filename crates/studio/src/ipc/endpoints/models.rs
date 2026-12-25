use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
};

use serde_json::{json, Value};

use sera_desktop_core::model::{self, Design, Options, Refusal, Task, Watch, FOLDS, SEED};

use super::explore::Snapshot;
use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    Studio,
};

static RUNS: Mutex<BTreeMap<String, Arc<Watch>>> = Mutex::new(BTreeMap::new());

fn runs() -> MutexGuard<'static, BTreeMap<String, Arc<Watch>>> {
    RUNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn refused(refusal: Refusal) -> Fault {
    Fault::new(refusal.0)
}

struct Asked {
    snapshot: Snapshot,
    target: String,
    task: Option<Task>,
    options: Options,
}

impl Asked {
    fn read(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let seed: Option<u64> = arg(args, "seed")?;
        let folds: Option<usize> = arg(args, "folds")?;
        let learners: Option<Vec<String>> = arg(args, "learners")?;

        let options = Options {
            seed: seed.unwrap_or(SEED),
            folds: folds.unwrap_or(FOLDS).clamp(2, 10),
            learners: learners.unwrap_or_default(),
        };

        Ok(Self {
            snapshot: Snapshot::take(studio, args)?,
            target: arg(args, "target")?,
            task: arg(args, "task")?,
            options,
        })
    }

    fn design(&self) -> Result<Design, Fault> {
        Design::new(&self.snapshot.0, &self.target, self.task).map_err(refused)
    }
}

fn learners(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(model::learners()
        .iter()
        .map(|learner| json!({ "id": learner.id(), "title": learner.title() }))
        .collect())
}

fn train(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = Asked::read(studio, args)?;
    let ticket: Option<String> = arg(args, "ticket")?;
    let design = asked.design()?;
    let watch = Arc::new(Watch::default());

    if let Some(ticket) = &ticket {
        runs().insert(ticket.clone(), watch.clone());
    }

    let found = model::lab(&design, &asked.options, &watch);

    if let Some(ticket) = &ticket {
        runs().remove(ticket);
    }

    let mut lab = found.map_err(refused)?;

    lab.residuals
        .rows
        .iter_mut()
        .for_each(|row| *row = asked.snapshot.source(*row));

    Ok(json!(lab))
}

fn progress(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;

    Ok(runs().get(&ticket).map_or(Value::Null, |watch| {
        let (done, total) = watch.progress();
        json!({ "done": done, "total": total })
    }))
}

fn cancel(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let ticket: String = arg(args, "ticket")?;

    Ok(json!(runs()
        .get(&ticket)
        .map(|watch| watch.cancel())
        .is_some()))
}

fn python(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let asked = Asked::read(studio, args)?;
    let id: String = arg(args, "learner")?;
    let learner = model::find(&id).ok_or_else(|| Fault::new(format!("no model named {id}")))?;
    let design = asked.design()?;

    let lines = model::python(&design, learner, asked.options.seed, asked.options.folds);

    Ok(json!({ "code": lines.join("\n") }))
}

inventory::submit! { Endpoint("models.learners", learners) }
inventory::submit! { Endpoint("models.train", train) }
inventory::submit! { Endpoint("models.progress", progress) }
inventory::submit! { Endpoint("models.cancel", cancel) }
inventory::submit! { Endpoint("models.python", python) }
inventory::submit! { Grant("models.learners", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn opened(studio: &Studio) -> Value {
        let dir = std::env::temp_dir().join(format!("sera-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("houses.csv");

        let rows: String = (0..120)
            .map(|i| {
                let area = 40 + (i * 37) % 160;
                let rooms = 1 + (i * 13) % 6;
                let side = ["east", "west"][i % 2];
                let price = area * 3 + rooms * 10 + if side == "east" { 50 } else { 0 };

                format!("{area},{rooms},{side},{price}\n")
            })
            .collect();

        std::fs::write(&path, format!("area,rooms,side,price\n{rows}")).unwrap();

        dispatch(studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone()
    }

    #[test]
    fn trains_a_seeded_leaderboard_and_writes_python() {
        let studio = Studio::default();
        let id = opened(&studio);

        let listed = dispatch(&studio, "models.learners", &json!({})).unwrap();

        assert_eq!(listed.as_array().unwrap().len(), 5);

        let ask = json!({
            "id": id,
            "target": "price",
            "seed": 3,
            "learners": ["baseline", "linear"],
            "ticket": "lab-1",
        });

        let lab = dispatch(&studio, "models.train", &ask).unwrap();

        assert_eq!(lab["task"], "regression");
        assert_eq!(lab["best"], "linear");
        assert_eq!(lab["seed"], 3);
        assert_eq!(lab["leaderboard"].as_array().unwrap().len(), 2);
        assert_eq!(lab["importance"][0]["input"], "area");

        let gone = dispatch(&studio, "models.progress", &json!({ "ticket": "lab-1" })).unwrap();

        assert!(gone.is_null());

        let code = dispatch(
            &studio,
            "models.python",
            &json!({ "id": id, "target": "price", "learner": "linear", "seed": 3 }),
        )
        .unwrap();

        assert!(code["code"].as_str().unwrap().contains("Ridge("));

        let wrong = json!({ "id": id, "target": "nope" });

        assert!(dispatch(&studio, "models.train", &wrong).is_err());
    }
}
