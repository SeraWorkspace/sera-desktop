use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::{
    cache::Fingerprint,
    repro,
    script::{Limits, Script},
    sink, Process, Session, Table,
};

use super::{Outcome, Target};

const FORMAT: &str = "sera-project";
const VERSION: u64 = 1;

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn enabled(value: &Value) -> bool {
    value["enabled"].as_bool().unwrap_or(true)
}

fn process(value: &Value) -> Process {
    Process {
        action: text(value, "action"),
        enabled: enabled(value),
        column: text(value, "column"),
        operator: text(value, "operator"),
        value: text(value, "value"),
        targets: texts(value, "targets"),
        rows: value["rows"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_u64)
                    .map(|r| r as usize)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn script(value: &Value) -> Script {
    Script {
        name: text(value, "name"),
        code: text(value, "code"),
        enabled: enabled(value),
    }
}

fn list<T>(value: &Value, parse: fn(&Value) -> T) -> Vec<T> {
    value
        .as_array()
        .map(|items| items.iter().map(parse).collect())
        .unwrap_or_default()
}

fn resolve(base: &Path, stored: &str) -> PathBuf {
    match Path::new(stored).is_absolute() {
        true => PathBuf::from(stored),
        false => base.join(stored),
    }
}

pub struct Entry {
    pub index: usize,
    pub data: PathBuf,
    pub section: Option<String>,
    pub scripts: Vec<Script>,
    pub processes: Vec<Process>,
    pub folder: PathBuf,
}

impl Entry {
    fn parse(base: &Path, index: usize, value: &Value) -> Option<Self> {
        let data = resolve(base, value["file"].as_str()?);
        let pipeline = &value["pipeline"];

        let folder = match pipeline["folder"].as_str() {
            Some(folder) => resolve(base, folder),
            None => data
                .parent()
                .map_or_else(|| base.to_owned(), Path::to_owned),
        };

        Some(Self {
            index,
            section: value["section"]
                .as_str()
                .or_else(|| value["sheet"].as_str())
                .map(str::to_owned),
            scripts: list(&pipeline["steps"], script),
            processes: list(&value["processes"], process),
            folder,
            data,
        })
    }

    pub fn name(&self) -> String {
        let file = self.data.file_name().unwrap_or_default().to_string_lossy();

        match &self.section {
            Some(section) => format!("{file} › {section}"),
            None => file.into_owned(),
        }
    }

    pub fn refresh(
        &self,
        session: &mut Session,
        log: &mut Vec<String>,
    ) -> Result<Refreshed, String> {
        let id = session
            .open_section(&self.data, self.section.as_deref())
            .map_err(|e| format!("{}: {e}", self.data.display()))?;

        let dataset = session.dataset_mut(id).ok_or("the dataset closed")?;
        let outputs = dataset.run(self.scripts.clone(), Limits::default());

        dataset.process(self.processes.clone());

        let scripts = dataset
            .failures
            .iter()
            .map(|fault| format!("{}: script {}: {fault}", self.name(), fault.index + 1));

        let steps = dataset
            .faults
            .iter()
            .map(|(index, fault)| format!("{}: step {}: {fault}", self.name(), index + 1));

        let faults: Vec<String> = scripts.chain(steps).collect();

        if let Some(first) = faults.first() {
            let error = format!(
                "nothing was saved for {}, {} failed: {first}",
                self.name(),
                counted(faults.len(), "step")
            );

            log.extend(faults);
            return Err(error);
        }

        let mut written = Vec::new();

        for output in outputs {
            let file = self.folder.join(&output.name);

            if same(&file, &self.data) {
                return Err(format!(
                    "{} is the source of {}: save the result under another name",
                    output.name,
                    self.name()
                ));
            }

            write(&file, output.sink, &output.table)?;
            written.push(file.display().to_string());
        }

        let table = dataset.table.clone();

        Ok(Refreshed {
            fingerprint: repro::content(&table),
            table,
            written,
        })
    }
}

pub struct Refreshed {
    pub table: std::sync::Arc<Table>,
    pub fingerprint: Fingerprint,
    pub written: Vec<String>,
}

fn counted(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        _ => format!("{count} {noun}s"),
    }
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn write(file: &Path, sink: &sink::Sink, table: &Table) -> Result<(), String> {
    let bytes = sink
        .bytes(table)
        .map_err(|e| format!("{}: {e}", file.display()))?;

    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }

    fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))
}

fn load(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let project: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{} cannot be read as a project: {e}", path.display()))?;

    if project["format"].as_str() != Some(FORMAT) {
        return Err(format!("{} is not a Sera project", path.display()));
    }

    if project["version"].as_u64().unwrap_or(VERSION) > VERSION {
        return Err(format!(
            "{} was saved by a newer Sera Desktop, please update",
            path.display()
        ));
    }

    Ok(project)
}

fn listed(path: &Path, project: &Value) -> Vec<Entry> {
    let base = path.parent().unwrap_or(Path::new("."));

    project["datasets"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, item)| Entry::parse(base, index, item))
        .collect()
}

pub fn entries(path: &Path) -> Result<Vec<Entry>, String> {
    load(path).map(|project| listed(path, &project))
}

fn slug(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

fn exported(export: &Path, entry: &Entry, taken: &[String]) -> PathBuf {
    let stem = export.file_stem().unwrap_or_default().to_string_lossy();
    let extension = export.extension().unwrap_or_default().to_string_lossy();
    let data = entry.data.file_stem().unwrap_or_default().to_string_lossy();

    let named = match &entry.section {
        Some(section) => format!("{stem}-{data}-{}", slug(section)),
        None => format!("{stem}-{data}"),
    };

    let file = export.with_file_name(format!("{named}.{extension}"));

    match taken.contains(&file.display().to_string()) {
        false => file,
        true => export.with_file_name(format!("{named}-{}.{extension}", entry.index + 1)),
    }
}

fn destination(target: &Target) -> Result<Option<(&Path, &'static sink::Sink)>, String> {
    let Some(export) = target.export.as_deref().filter(|e| !e.trim().is_empty()) else {
        return Ok(None);
    };

    let file = Path::new(export);
    let extension = file.extension().unwrap_or_default().to_string_lossy();

    let sink = sink::find(&extension).ok_or_else(|| {
        format!("{export} cannot be saved: end its name with a format such as .csv or .parquet")
    })?;

    Ok(Some((file, sink)))
}

pub fn refresh(target: &Target, log: &mut Vec<String>) -> Result<Outcome, String> {
    let path = Path::new(&target.path);
    let export = destination(target)?;
    let project = load(path)?;
    let all = listed(path, &project);
    let total = project["datasets"].as_array().map_or(0, Vec::len);

    let chosen: Vec<&Entry> = match target.dataset {
        Some(index) => vec![all
            .iter()
            .find(|entry| entry.index == index)
            .ok_or_else(|| {
                format!(
                    "the project has no dataset {} read from a file, it holds {}",
                    index + 1,
                    counted(total, "dataset")
                )
            })?],
        None => all.iter().collect(),
    };

    if chosen.is_empty() {
        return Err(format!(
            "{} has no data file to refresh: open a file in it and save it again",
            path.display()
        ));
    }

    if target.dataset.is_none() && all.len() < total {
        log.push(format!(
            "{} left out: built-in samples have no file",
            counted(total - all.len(), "dataset")
        ));
    }

    let mut session = Session::default();
    let mut outcome = Outcome::default();
    let mut saved: Vec<String> = Vec::new();

    for entry in &chosen {
        let refreshed = entry.refresh(&mut session, log)?;
        let (rows, columns) = refreshed.table.shape();

        log.push(format!("{}: {rows} rows × {columns} columns", entry.name()));

        if let Some((export, sink)) = export {
            let file = match chosen.len() {
                1 => export.to_owned(),
                _ => exported(export, entry, &saved),
            };

            if same(&file, &entry.data) {
                return Err(format!(
                    "{} is the source of {}: save the result under another name",
                    file.display(),
                    entry.name()
                ));
            }

            write(&file, sink, &refreshed.table)?;
            saved.push(file.display().to_string());
        }

        outcome.rows += rows as u64;
        outcome.columns = outcome.columns.max(columns as u64);
        outcome.outputs.extend(refreshed.written);
        outcome.fingerprints.push(refreshed.fingerprint);
    }

    outcome.outputs.extend(saved);

    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-schedule-{name}-{}", std::process::id()));

        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    pub fn project(folder: &Path) -> PathBuf {
        let rows: String = (0..40)
            .map(|i| format!("{},{}\n", ["north", "south"][i % 2], i * 3))
            .collect();

        fs::write(folder.join("sales.csv"), format!("region,amount\n{rows}")).unwrap();

        let project = json!({
            "format": "sera-project",
            "version": 1,
            "datasets": [{
                "file": "sales.csv",
                "processes": [
                    { "action": "keep_where", "column": "region", "operator": "eq", "value": "north", "enabled": true }
                ],
                "pipeline": { "steps": [
                    { "name": "save", "code": "table.save(\"north.csv\");", "enabled": true }
                ] }
            }]
        });

        let path = folder.join("q4.sera");

        fs::write(&path, project.to_string()).unwrap();
        path
    }

    #[test]
    fn refreshes_a_project_like_the_app_does() {
        let folder = folder("refresh");
        let path = project(&folder);
        let export = folder.join("out").join("north.json");

        let target = Target {
            kind: "project".into(),
            path: path.display().to_string(),
            dataset: None,
            export: Some(export.display().to_string()),
            ..Target::default()
        };

        let mut log = Vec::new();
        let outcome = refresh(&target, &mut log).unwrap();

        let mut session = Session::default();
        let id = session.open(&folder.join("sales.csv")).unwrap();
        let dataset = session.dataset_mut(id).unwrap();

        dataset.run(
            entries(&path).unwrap()[0].scripts.clone(),
            Limits::default(),
        );
        dataset.process(entries(&path).unwrap()[0].processes.clone());

        assert_eq!(outcome.fingerprints, [repro::content(&dataset.table)]);
        assert_eq!(outcome.rows, 20, "{log:?}");
        assert!(export.exists());
        assert!(folder.join("north.csv").exists());
        assert_eq!(
            refresh(&target, &mut Vec::new()).unwrap().fingerprints,
            outcome.fingerprints
        );
    }

    #[test]
    fn explains_missing_projects_and_datasets() {
        let folder = folder("missing");
        let path = project(&folder);

        let target = |dataset| Target {
            kind: "project".into(),
            path: path.display().to_string(),
            dataset,
            ..Target::default()
        };

        assert!(refresh(&target(Some(4)), &mut Vec::new())
            .unwrap_err()
            .contains("no dataset 5"));
        fs::write(&path, "{\"format\":\"other\"}").unwrap();
        assert!(refresh(&target(None), &mut Vec::new())
            .unwrap_err()
            .contains("not a Sera project"));
    }

    fn written(folder: &Path, datasets: Value) -> Target {
        let path = folder.join("many.sera");
        let project = json!({ "format": FORMAT, "version": 1, "datasets": datasets });

        fs::write(&path, project.to_string()).unwrap();

        Target {
            kind: "project".into(),
            path: path.display().to_string(),
            export: Some(folder.join("out.csv").display().to_string()),
            ..Target::default()
        }
    }

    #[test]
    fn a_failing_step_fails_the_run_and_saves_nothing() {
        let folder = folder("failing");

        project(&folder);

        let steps = json!([{ "name": "bad", "code": "table.nothing();", "enabled": true }]);
        let datasets = json!([{ "file": "sales.csv", "pipeline": { "steps": steps } }]);
        let target = written(&folder, datasets);
        let mut log = Vec::new();
        let error = refresh(&target, &mut log).unwrap_err();

        assert!(error.contains("nothing was saved for sales.csv"), "{error}");
        assert_eq!(log.len(), 1);
        assert!(!folder.join("out.csv").exists());
    }

    #[test]
    fn files_of_the_same_name_are_saved_side_by_side() {
        let folder = folder("twins");

        project(&folder);
        fs::create_dir_all(folder.join("old")).unwrap();
        fs::copy(
            folder.join("sales.csv"),
            folder.join("old").join("sales.csv"),
        )
        .unwrap();

        let datasets = json!([
            { "sample": "cars" },
            { "file": "sales.csv" },
            { "file": "old/sales.csv" }
        ]);

        let mut log = Vec::new();
        let outcome = refresh(&written(&folder, datasets), &mut log).unwrap();

        assert_eq!(outcome.outputs.len(), 2);
        assert!(folder.join("out-sales.csv").exists());
        assert!(folder.join("out-sales-3.csv").exists());
        assert!(log[0].contains("1 dataset left out"));
    }

    #[test]
    fn refuses_an_unknown_format_before_reading_and_its_own_source() {
        let folder = folder("formats");

        project(&folder);

        let target = written(&folder, json!([{ "file": "sales.csv" }]));

        let export = |name: &str| Target {
            export: Some(folder.join(name).display().to_string()),
            ..target.clone()
        };

        let refused = |name| refresh(&export(name), &mut Vec::new()).unwrap_err();

        assert!(refused("out.xyz").contains("end its name with a format"));
        assert!(refused("sales.csv").contains("under another name"));
    }
}
