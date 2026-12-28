use std::{collections::BTreeMap, path::Path, time::Instant};

use serde_json::{json, Value};

use sera_desktop_core::{
    analysis::{self, Analysis, Ask},
    sink, Fingerprint, Table,
};

use super::{datasets, scripts, summary};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const FOLDER: &str = "analyses";
const PREVIEW: usize = 50;

fn unknown(id: &str) -> Fault {
    let known: Vec<_> = analysis::all().iter().map(|t| t.id().to_owned()).collect();

    Fault::new(format!(
        "no analysis named {id}: the templates are {}",
        known.join(", ")
    ))
}

fn unwritten(path: &Path, error: std::io::Error) -> Fault {
    Fault::new(format!(
        "the analysis could not be saved in {}: {error}",
        path.display()
    ))
}

struct Request {
    template: &'static dyn analysis::Analyse,
    roles: BTreeMap<String, String>,
    options: BTreeMap<String, String>,
}

impl Request {
    fn read(args: &Value) -> Result<Self, Fault> {
        let id: String = arg(args, "template")?;

        let template = analysis::find(&id).ok_or_else(|| unknown(&id))?;

        Ok(Self {
            template,
            roles: arg::<Option<_>>(args, "roles")?.unwrap_or_default(),
            options: arg::<Option<_>>(args, "options")?.unwrap_or_default(),
        })
    }

    fn run(&self, table: &Table) -> Result<Analysis, Fault> {
        let ask = Ask {
            table,
            roles: &self.roles,
            options: &self.options,
        };

        analysis::run(self.template, &ask).map_err(Fault::new)
    }

    fn stamp(&self, source: &Path) -> String {
        let key = (source, self.template.id(), &self.roles, &self.options);

        Fingerprint::of(&key).to_string()
    }
}

fn rows(table: &Table) -> Vec<Vec<String>> {
    let shown = table.shape().0.min(PREVIEW);

    (0..shown)
        .map(|row| {
            table
                .names()
                .iter()
                .filter_map(|name| table.column(name))
                .map(|column| column.cell(row).to_string())
                .collect()
        })
        .collect()
}

fn described(found: &Analysis) -> Value {
    json!({
        "names": found.table.names(),
        "rows": rows(&found.table),
        "count": found.table.shape().0,
        "picture": found.picture,
        "summary": found.summary,
        "note": found.note,
        "numbers": found.numbers,
        "code": found.code,
    })
}

fn stem(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| match c.is_alphanumeric() || c == '-' || c == '_' {
            true => c,
            false => '-',
        })
        .collect();

    kept.trim_matches('-').to_owned()
}

fn written(studio: &Studio, path: &Path, table: &Table) -> Result<Value, Fault> {
    let parquet = sink::find("parquet").ok_or_else(|| Fault::new("no Parquet writer"))?;
    let bytes = parquet
        .bytes(table)
        .map_err(|e| Fault::new(e.to_string()))?;

    std::fs::write(path, bytes).map_err(|e| unwritten(path, e))?;

    let open = studio
        .session()
        .datasets()
        .iter()
        .find(|d| d.path == path)
        .map(|d| d.id.0);

    match open {
        None => datasets::open(studio, &json!({ "path": path })),
        Some(id) => {
            scripts::reload(studio, &json!({ "id": id }))?;

            Ok(summary(dataset(&studio.session(), id)?))
        }
    }
}

fn saved(
    studio: &Studio,
    request: &Request,
    (source, base): (&Path, &str),
    found: &Analysis,
) -> Result<Value, Fault> {
    let stamp = request.stamp(source);
    let dir = studio.settings.directory().join(FOLDER).join(&stamp[..8]);

    std::fs::create_dir_all(&dir).map_err(|e| unwritten(&dir, e))?;

    let name = format!("{base} {}", request.template.id());
    let path = dir.join(format!("{}.parquet", stem(&name)));

    written(studio, &path, &found.table)
}

fn templates(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(analysis::all()
        .into_iter()
        .map(analysis::describe)
        .collect())
}

fn answer(studio: &Studio, args: &Value, keep: bool) -> Result<Value, Fault> {
    let request = Request::read(args)?;

    let (table, source, base) = {
        let session = studio.session();
        let found = dataset(&session, arg(args, "id")?)?;

        let base = Path::new(&found.name())
            .file_stem()
            .map_or(found.name(), |s| s.to_string_lossy().into_owned());

        (found.table.clone(), found.path.clone(), base)
    };

    let started = Instant::now();
    let found = request.run(&table)?;
    let took = started.elapsed().as_secs_f64() * 1000.0;
    let mut answer = described(&found);

    answer["took"] = json!(took);
    answer["template"] = json!(request.template.id());

    if keep {
        answer["dataset"] = saved(studio, &request, (&source, &base), &found)?;
    }

    Ok(answer)
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    answer(studio, args, false)
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    answer(studio, args, true)
}

inventory::submit! { Endpoint("analyses.templates", templates) }
inventory::submit! { Endpoint("analyses.run", run) }
inventory::submit! { Endpoint("analyses.save", save) }
inventory::submit! { Grant("analyses.templates", Role::Viewer) }
inventory::submit! { Grant("analyses.run", Role::Viewer) }
inventory::submit! { Trace("analyses.save", "analysis.save", Source::Result("/template")) }
inventory::submit! { Kind("analysis.save", "Saved an analysis as a dataset") }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn studio(tag: &str) -> (Studio, Value, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("sera-analyses-{tag}-{}", std::process::id()));

        std::fs::create_dir_all(&dir).unwrap();

        let path = dir.join("orders.csv");
        let rows = "p1,50\np2,30\np3,15\np4,5\n";

        std::fs::write(&path, format!("item,value\n{rows}")).unwrap();

        let studio = Studio::default();
        let id =
            dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();

        (studio, id, path)
    }

    #[test]
    fn lists_templates_and_runs_one_on_the_open_table() {
        let (studio, id, _) = studio("run");
        let listed = dispatch(&studio, "analyses.templates", &json!({})).unwrap();

        assert!(listed
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["id"] == "pareto" && t["roles"][1]["fit"] == "number"));

        let ask = json!({
            "id": id,
            "template": "pareto",
            "roles": { "item": "item", "value": "value" },
        });

        let found = dispatch(&studio, "analyses.run", &ask).unwrap();

        assert_eq!(
            found["names"],
            json!(["item", "value", "share", "cumulative", "class"])
        );
        assert_eq!(found["rows"][0], json!(["p1", "50", "50", "50", "A"]));
        assert_eq!(found["picture"]["family"], "bar");
        assert!(found["code"]
            .as_str()
            .unwrap()
            .contains("groupby(\"item\")"));
        assert!(found.get("dataset").is_none());

        let wrong = json!({ "id": id, "template": "nope" });

        let refused = dispatch(&studio, "analyses.run", &wrong).unwrap_err();

        assert!(refused.to_string().starts_with("no analysis named nope"));
    }

    #[test]
    fn saves_a_dataset_that_follows_its_source() {
        let (studio, id, path) = studio("save");

        let ask = json!({
            "id": id,
            "template": "pareto",
            "roles": { "item": "item", "value": "value" },
        });

        let first = dispatch(&studio, "analyses.save", &ask).unwrap();

        assert_eq!(first["dataset"]["rows"], 4);

        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "item,value\np1,50\np2,30\np3,15\np4,5\np5,1\n").unwrap();
        dispatch(&studio, "datasets.reload", &json!({ "id": id })).unwrap();

        let again = dispatch(&studio, "analyses.save", &ask).unwrap();

        assert_eq!(again["dataset"]["id"], first["dataset"]["id"]);
        assert_eq!(again["dataset"]["rows"], 5);
    }
}
