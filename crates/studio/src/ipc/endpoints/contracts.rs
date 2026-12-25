use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Value};

use sera_desktop_core::{
    contract::{self, Context, Contract},
    Fingerprint,
};

use super::explore::Snapshot;
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const FOLDER: &str = "contracts";
const KEPT: usize = 500;

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

pub fn beside(data: &Path) -> PathBuf {
    let stem = data.file_stem().unwrap_or_default().to_string_lossy();
    data.with_file_name(format!("{stem}.{}", contract::FILE))
}

struct Place {
    data: PathBuf,
    fingerprint: Fingerprint,
    file: PathBuf,
    history: PathBuf,
}

impl Place {
    fn of(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let session = studio.session();
        let found = dataset(&session, arg(args, "id")?)?;
        let data = found.path.clone();
        let key = Fingerprint::of(&data.to_string_lossy());

        Ok(Self {
            fingerprint: found.fingerprint,
            file: beside(&data),
            history: studio
                .settings
                .directory()
                .join(FOLDER)
                .join(format!("{key}.jsonl")),
            data,
        })
    }

    fn name(&self) -> String {
        let name = self.data.file_name().unwrap_or_default();

        name.to_string_lossy().into_owned()
    }

    fn contract(&self) -> Result<Option<Contract>, Fault> {
        match fs::read_to_string(&self.file) {
            Ok(text) => Contract::read(&text).map(Some).map_err(Fault::new),
            Err(_) => Ok(None),
        }
    }

    fn history(&self) -> Vec<Value> {
        let text = fs::read_to_string(&self.history).unwrap_or_default();

        let lines: Vec<Value> = text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();

        lines[lines.len().saturating_sub(KEPT)..].to_vec()
    }

    fn append(&self, entry: &Value) -> Result<(), Fault> {
        self.history.parent().map(fs::create_dir_all).transpose()?;

        let mut out = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.history)?;

        writeln!(out, "{entry}")?;

        Ok(())
    }
}

fn rules(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(contract::all()
        .iter()
        .map(|r| json!({ "id": r.id(), "title": r.title(), "scope": r.scope() }))
        .collect())
}

fn get(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let place = Place::of(studio, args)?;
    let found = place.contract()?;

    Ok(json!({
        "file": place.file,
        "exists": found.is_some(),
        "contract": found.unwrap_or_default(),
    }))
}

fn set(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let place = Place::of(studio, args)?;
    let given: Contract = arg(args, "contract")?;

    let unknown = given
        .clauses
        .iter()
        .find(|c| contract::find(&c.rule).is_none());

    if let Some(unknown) = unknown {
        return Err(Fault::new(format!("no rule named {}", unknown.rule)));
    }

    let removed = |error: std::io::Error| match error.kind() {
        std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    };

    match given.clauses.is_empty() {
        true => fs::remove_file(&place.file).or_else(removed)?,
        false => fs::write(&place.file, given.write())?,
    }

    Ok(json!({
        "file": place.file,
        "clauses": given.clauses.len(),
        "name": place.name(),
    }))
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let Snapshot(table, ..) = Snapshot::take(studio, args)?;

    Ok(json!(contract::suggest(&table, now())))
}

fn check(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let place = Place::of(studio, args)?;

    let Some(found) = place.contract()? else {
        return Ok(json!({ "exists": false, "outcomes": [], "passed": true }));
    };

    let snapshot = Snapshot::take(studio, args)?;
    let at = now();
    let outcomes = contract::check(&snapshot.0, &found, &Context { now: at });

    let failed: Vec<String> = outcomes
        .iter()
        .filter(|o| !o.passed)
        .map(|o| o.title.clone())
        .collect();

    let reason: String = arg::<Option<String>>(args, "reason")?.unwrap_or_else(|| "check".into());

    let state: Vec<(bool, usize, &str)> = outcomes
        .iter()
        .map(|o| (o.passed, o.failing, o.message.as_str()))
        .collect();

    let rows = snapshot.0.shape().0;
    let key = Fingerprint::of(&(place.fingerprint, found.write(), state, rows)).to_string();

    let repeated = reason != "check"
        && place
            .history()
            .last()
            .is_some_and(|last| last["key"] == key.as_str());

    let entry = json!({
        "at": at,
        "reason": reason,
        "passed": outcomes.len() - failed.len(),
        "failed": failed.len(),
        "rows": rows,
        "key": key,
    });

    if !repeated {
        place.append(&entry)?;
    }

    if !repeated && !failed.is_empty() {
        let detail = format!("{}: {} failed", place.name(), failed.join(", "));

        studio
            .journal
            .record(&studio.actor(), "contract.failed", &detail)?;
    }

    let outcomes: Vec<Value> = outcomes
        .into_iter()
        .map(|o| {
            let origin: Vec<u32> = o.rows.iter().map(|&r| snapshot.source(r)).collect();
            let mut value = json!(o);

            value["origin"] = json!(origin);
            value
        })
        .collect();

    Ok(json!({
        "exists": true,
        "at": at,
        "passed": failed.is_empty(),
        "outcomes": outcomes,
    }))
}

fn export(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let place = Place::of(studio, args)?;
    let target: PathBuf = arg(args, "path")?;
    let found = place.contract()?.unwrap_or_default();

    fs::write(&target, found.write())?;

    Ok(json!({ "path": target, "clauses": found.clauses.len() }))
}

fn import(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let place = Place::of(studio, args)?;
    let source: PathBuf = arg(args, "path")?;
    let found = Contract::read(&fs::read_to_string(&source)?).map_err(Fault::new)?;

    fs::write(&place.file, found.write())?;

    Ok(json!({ "contract": found, "name": place.name() }))
}

fn history(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    Ok(json!(Place::of(studio, args)?.history()))
}

inventory::submit! { Endpoint("contracts.rules", rules) }
inventory::submit! { Endpoint("contracts.get", get) }
inventory::submit! { Endpoint("contracts.set", set) }
inventory::submit! { Endpoint("contracts.suggest", suggest) }
inventory::submit! { Endpoint("contracts.check", check) }
inventory::submit! { Endpoint("contracts.history", history) }
inventory::submit! { Endpoint("contracts.export", export) }
inventory::submit! { Endpoint("contracts.import", import) }
inventory::submit! { Grant("contracts.rules", Role::Viewer) }
inventory::submit! { Grant("contracts.get", Role::Viewer) }
inventory::submit! { Grant("contracts.suggest", Role::Viewer) }
inventory::submit! { Grant("contracts.check", Role::Viewer) }
inventory::submit! { Grant("contracts.history", Role::Viewer) }
inventory::submit! { Grant("contracts.set", Role::Editor) }
inventory::submit! { Kind("contract.set", "Changed a data contract") }
inventory::submit! { Kind("contract.failed", "A data contract failed") }
inventory::submit! { Trace("contracts.set", "contract.set", Source::Result("/name")) }
inventory::submit! { Trace("contracts.import", "contract.set", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn stores_checks_and_journals_a_contract_next_to_the_data() {
        let dir = std::env::temp_dir().join(format!("sera-contracts-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("orders.csv");
        fs::write(&path, "id,amount\na,10\nb,20\nc,-5\n").unwrap();
        let studio = Studio::default();

        let id =
            dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();

        assert_eq!(
            dispatch(&studio, "contracts.check", &json!({ "id": id })).unwrap()["exists"],
            false
        );

        let drafted = dispatch(&studio, "contracts.suggest", &json!({ "id": id })).unwrap();

        dispatch(
            &studio,
            "contracts.set",
            &json!({ "id": id, "contract": drafted }),
        )
        .unwrap();

        assert!(dir.join("orders.contract.json").exists());

        assert_eq!(
            dispatch(&studio, "contracts.check", &json!({ "id": id })).unwrap()["passed"],
            true
        );

        let strict =
            json!({ "clauses": [{ "rule": "range", "column": "amount", "params": { "min": 0 } }] });

        dispatch(
            &studio,
            "contracts.set",
            &json!({ "id": id, "contract": strict }),
        )
        .unwrap();

        let failed = dispatch(
            &studio,
            "contracts.check",
            &json!({ "id": id, "reason": "open" }),
        )
        .unwrap();

        assert_eq!(failed["passed"], false);
        assert_eq!(failed["outcomes"][0]["origin"], json!([2]));

        dispatch(
            &studio,
            "contracts.check",
            &json!({ "id": id, "reason": "open" }),
        )
        .unwrap();

        let history = dispatch(&studio, "contracts.history", &json!({ "id": id })).unwrap();
        assert_eq!(history.as_array().unwrap().len(), 2);
        assert_eq!(history[1]["reason"], "open");

        let failures = studio
            .journal
            .entries()
            .iter()
            .filter(|e| e["kind"] == "contract.failed")
            .count();

        assert_eq!(failures, 1);
        let shared = dir.join("shared.json");

        dispatch(
            &studio,
            "contracts.export",
            &json!({ "id": id, "path": shared }),
        )
        .unwrap();

        dispatch(
            &studio,
            "contracts.set",
            &json!({ "id": id, "contract": { "clauses": [] } }),
        )
        .unwrap();

        let back = dispatch(
            &studio,
            "contracts.import",
            &json!({ "id": id, "path": shared }),
        )
        .unwrap();

        assert_eq!(back["contract"], strict);
        let bad = json!({ "clauses": [{ "rule": "nope" }] });

        assert!(dispatch(
            &studio,
            "contracts.set",
            &json!({ "id": id, "contract": bad })
        )
        .is_err());

        dispatch(
            &studio,
            "contracts.set",
            &json!({ "id": id, "contract": { "clauses": [] } }),
        )
        .unwrap();

        assert!(!dir.join("orders.contract.json").exists());
        let rules = dispatch(&studio, "contracts.rules", &json!({})).unwrap();
        assert_eq!(rules.as_array().unwrap().len(), 8);
    }
}
