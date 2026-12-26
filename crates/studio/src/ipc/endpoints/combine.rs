use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};

use sera_desktop_core::{
    combine::{self, Diagnosis, Join, Keys, Matches},
    sink, Fingerprint, Table,
};

use super::datasets;
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const FOLDER: &str = "combined";

struct Request {
    left: Arc<Table>,
    right: Arc<Table>,
    names: (String, String),
    keys: Keys,
    join: &'static Join,
    state: (String, String),
}

impl Request {
    fn read(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let how: String = arg::<Option<String>>(args, "how")?.unwrap_or_else(|| "left".into());
        let join = Join::find(&how).ok_or_else(|| Fault::new(format!("no join named {how}")))?;
        let session = studio.session();
        let left = dataset(&session, arg(args, "id")?)?;
        let right = dataset(&session, arg(args, "other")?)?;
        Ok(Self {
            left: left.table.clone(),
            right: right.table.clone(),
            names: (left.name(), right.name()),
            keys: Keys {
                left: arg(args, "left")?,
                right: arg(args, "right")?,
                trim: arg::<Option<bool>>(args, "trim")?.unwrap_or(false),
                fold: arg::<Option<bool>>(args, "fold")?.unwrap_or(false),
            },
            join,
            state: (left.state.to_string(), right.state.to_string()),
        })
    }

    fn matches(&self) -> Result<Matches, Fault> {
        Matches::find(&self.left, &self.right, &self.keys).map_err(Fault::new)
    }

    fn stamp(&self, extra: &str) -> String {
        Fingerprint::of(&(&self.state, &self.keys, self.join.id(), extra)).to_string()
    }
}

fn diagnosis(found: &Diagnosis) -> Value {
    json!({
        "leftRows": found.left_rows,
        "rightRows": found.right_rows,
        "matchedLeft": found.matched_left,
        "unmatchedLeft": found.unmatched_left,
        "matchedRight": found.matched_right,
        "unmatchedRight": found.unmatched_right,
        "duplicatedKeys": found.duplicated_keys,
        "fannedRows": found.fanned_rows,
        "rows": found.rows,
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

pub(super) fn written(
    studio: &Studio,
    name: &str,
    stamp: &str,
    table: &Table,
) -> Result<Value, Fault> {
    let dir = studio.settings.directory().join(FOLDER).join(&stamp[..8]);
    std::fs::create_dir_all(&dir).map_err(|e| Fault::new(e.to_string()))?;
    let path = dir.join(format!("{}.parquet", stem(name)));
    let parquet = sink::find("parquet").ok_or_else(|| Fault::new("no Parquet writer"))?;
    let bytes = parquet
        .bytes(table)
        .map_err(|e| Fault::new(e.to_string()))?;
    std::fs::write(&path, bytes).map_err(|e| Fault::new(e.to_string()))?;
    datasets::open(studio, &json!({ "path": path }))
}

fn base(name: &str) -> &str {
    Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
}

fn joins(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(Join::all()
        .into_iter()
        .map(|j| json!({ "id": j.id(), "title": j.title(), "widens": j.widens() }))
        .collect())
}

fn preview(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    Ok(diagnosis(&request.matches()?.diagnose(request.join)))
}

fn joined(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    let matches = request.matches()?;
    let found = matches.diagnose(request.join);
    let pairs = matches.pairs(request.join);
    let table = combine::assemble(
        &request.left,
        &request.right,
        &request.keys,
        request.join,
        &pairs,
    );
    let name = format!(
        "{} {} {}",
        base(&request.names.0),
        request.join.id(),
        base(&request.names.1)
    );
    let opened = written(studio, &name, &request.stamp(""), &table)?;
    Ok(json!({ "dataset": opened, "name": opened["name"], "diagnosis": diagnosis(&found) }))
}

fn unmatched(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    let anti = Join::find("anti").ok_or_else(|| Fault::new("no anti join"))?;
    let side: String = arg::<Option<String>>(args, "side")?.unwrap_or_else(|| "left".into());
    let (table, name) = match side.as_str() {
        "left" => (
            combine::join(&request.left, &request.right, &request.keys, anti),
            &request.names.0,
        ),
        "right" => {
            let flipped = Keys {
                left: request.keys.right.clone(),
                right: request.keys.left.clone(),
                ..request.keys.clone()
            };
            (
                combine::join(&request.right, &request.left, &flipped, anti),
                &request.names.1,
            )
        }
        other => {
            return Err(Fault::new(format!(
                "side must be left or right, not {other}"
            )))
        }
    };
    let table = table.map_err(Fault::new)?;
    let opened = written(
        studio,
        &format!("{} unmatched", base(name)),
        &request.stamp(&side),
        &table,
    )?;
    Ok(json!({ "dataset": opened, "name": opened["name"] }))
}

fn appended(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let folder: PathBuf = arg(args, "path")?;
    let files = combine::files(&folder)?;
    if files.is_empty() {
        return Err(Fault::new(format!(
            "{} has no file the app can read",
            folder.display()
        )));
    }
    let stamps: Vec<(String, u64, u128)> = files
        .iter()
        .map(|path| {
            let meta = std::fs::metadata(path).ok();
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            (
                path.to_string_lossy().into_owned(),
                meta.map_or(0, |m| m.len()),
                modified,
            )
        })
        .collect();
    let table = combine::folder(&folder)?;
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "folder".into());
    let opened = written(studio, &name, &Fingerprint::of(&stamps).to_string(), &table)?;
    Ok(json!({
        "dataset": opened,
        "name": opened["name"],
        "files": files.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()).collect::<Vec<_>>(),
        "folder": folder,
    }))
}

inventory::submit! { Endpoint("combine.joins", joins) }
inventory::submit! { Endpoint("combine.preview", preview) }
inventory::submit! { Endpoint("combine.join", joined) }
inventory::submit! { Endpoint("combine.unmatched", unmatched) }
inventory::submit! { Endpoint("combine.folder", appended) }
inventory::submit! { Grant("combine.joins", Role::Viewer) }
inventory::submit! { Grant("combine.preview", Role::Viewer) }
inventory::submit! { Trace("combine.join", "dataset.open", Source::Result("/name")) }
inventory::submit! { Trace("combine.unmatched", "dataset.open", Source::Result("/name")) }
inventory::submit! { Trace("combine.folder", "dataset.open", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sera-combine-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn studio(dir: &Path) -> Studio {
        let studio = Studio::default();
        std::fs::create_dir_all(dir.join("config")).unwrap();
        studio
            .settings
            .attach(&dir.join("config").join("settings.json"));
        studio
    }

    fn opened(studio: &Studio, dir: &Path, name: &str, text: &str) -> Value {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        dispatch(studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone()
    }

    #[test]
    fn previews_then_joins_with_the_same_numbers() {
        let dir = folder("join");
        let studio = studio(&dir);
        let sales = opened(
            &studio,
            &dir,
            "sales.csv",
            "region,sales\nNorth,10\nSouth,20\nEast,5\nNorth,7\n",
        );
        let managers = opened(
            &studio,
            &dir,
            "managers.csv",
            "region,manager\nNorth,Ada\nSouth,Grace\nSouth,Linus\nWest,Ken\n",
        );
        let args = json!({ "id": sales, "other": managers, "left": ["region"], "right": ["region"], "how": "left" });
        let preview = dispatch(&studio, "combine.preview", &args).unwrap();
        assert_eq!(preview["rows"], 5);
        assert_eq!(preview["unmatchedLeft"], 1);
        assert_eq!(preview["unmatchedRight"], 1);
        assert_eq!(preview["duplicatedKeys"], 1);
        let joined = dispatch(&studio, "combine.join", &args).unwrap();
        assert_eq!(joined["dataset"]["rows"], preview["rows"]);
        assert_eq!(joined["dataset"]["columns"], 3);
        let missing = dispatch(
            &studio,
            "combine.unmatched",
            &json!({ "id": sales, "other": managers, "left": ["region"], "right": ["region"], "side": "right" }),
        )
        .unwrap();
        assert_eq!(missing["dataset"]["rows"], 1);
        let listed = dispatch(&studio, "combine.joins", &Value::Null).unwrap();
        assert_eq!(listed.as_array().map(Vec::len), Some(6));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn appends_a_folder_of_monthly_exports() {
        let dir = folder("append");
        let studio = studio(&dir);
        let exports = dir.join("exports");
        std::fs::create_dir_all(&exports).unwrap();
        (1..=12).for_each(|m| {
            std::fs::write(
                exports.join(format!("2025-{m:02}.csv")),
                format!("region,sales\nNorth,{m}\nSouth,{}\n", m * 2),
            )
            .unwrap()
        });
        let made = dispatch(&studio, "combine.folder", &json!({ "path": exports })).unwrap();
        assert_eq!(made["dataset"]["rows"], 24);
        assert_eq!(made["dataset"]["columns"], 3);
        assert_eq!(made["files"].as_array().map(Vec::len), Some(12));
        let _ = std::fs::remove_dir_all(dir);
    }
}
