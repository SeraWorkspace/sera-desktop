use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};

use sera_desktop_core::publish::{marked, Content, Format, Options, Piece, Plan};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    Studio,
};

const PARTS: [&str; 2] = ["script", "binary"];
const STAGED: &str = "the SeraPlot engine was not staged for this site";

struct Stage(PathBuf);

impl Stage {
    fn of(args: &Value) -> Self {
        let wanted: String = arg::<Option<String>>(args, "stage")
            .ok()
            .flatten()
            .unwrap_or_default();
        let token: String = wanted.chars().filter(char::is_ascii_alphanumeric).collect();
        let folder = format!("sera-publish-{}-{token}", std::process::id());

        Self(std::env::temp_dir().join(folder))
    }

    fn path(&self, part: &str) -> Result<PathBuf, Fault> {
        match PARTS.contains(&part) {
            true => Ok(self.0.join(part)),
            false => Err(Fault::new(format!("unknown engine part {part}"))),
        }
    }

    fn append(&self, part: &str, at: u64, bytes: &[u8]) -> Result<u64, Fault> {
        let path = self.path(part)?;
        let length = fs::metadata(&path).map_or(0, |meta| meta.len());

        if at > 0 && at != length {
            return Err(Fault::new(STAGED));
        }

        fs::create_dir_all(&self.0)?;

        let mut file = match at {
            0 => fs::File::create(&path)?,
            _ => fs::OpenOptions::new().append(true).open(&path)?,
        };

        file.write_all(bytes)?;

        Ok(at + bytes.len() as u64)
    }

    fn read(&self, part: &str) -> Result<Vec<u8>, Fault> {
        fs::read(self.path(part)?).map_err(|_| Fault::new(STAGED))
    }

    fn clear(&self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn format(args: &Value) -> Result<&'static Format, Fault> {
    let id: String = arg(args, "format")?;

    Format::find(&id).ok_or_else(|| Fault::new(format!("unknown publish format {id}")))
}

fn plan(args: &Value) -> Result<Plan, Fault> {
    let pieces: Vec<Piece> = arg(args, "pieces")?;
    let options: Options = arg::<Option<Options>>(args, "options")?.unwrap_or_default();

    if pieces.is_empty() {
        return Err(Fault::new("there is no chart to publish"));
    }

    Ok(Plan::of(format(args)?, &pieces, &options))
}

fn summary(plan: &Plan) -> Value {
    let files: Vec<Value> = plan
        .files
        .iter()
        .map(|file| json!({ "path": file.path, "kind": file.kind, "bytes": file.bytes() }))
        .collect();

    json!({
        "format": plan.format.id(),
        "files": files,
        "parts": plan.parts(),
        "total": plan.total(),
        "budget": plan.format.budget(),
        "over": plan.over(),
    })
}

fn formats(_: &Studio, _: &Value) -> Result<Value, Fault> {
    let all: Vec<Value> = Format::all()
        .into_iter()
        .map(|f| json!({ "id": f.id(), "title": f.title(), "budget": f.budget() }))
        .collect();

    Ok(json!(all))
}

fn measure(_: &Studio, args: &Value) -> Result<Value, Fault> {
    Ok(summary(&plan(args)?))
}

fn destination(plan: &Plan, target: &Path, path: &str) -> PathBuf {
    match plan.format.id() {
        "file" => target.to_owned(),
        _ => target.join(path),
    }
}

fn stage(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let part: String = arg(args, "part")?;
    let at: u64 = arg(args, "at")?;
    let encoded: String = arg(args, "base64")?;

    let bytes = STANDARD
        .decode(encoded.trim())
        .map_err(|e| Fault::new(format!("base64: {e}")))?;
    let staged = Stage::of(args).append(&part, at, &bytes)?;

    Ok(json!({ "bytes": staged }))
}

fn save(plan: &Plan, target: &Path, stage: &Stage) -> Result<(), Fault> {
    for file in &plan.files {
        let path = destination(plan, target, &file.path);
        let unwritten = |e: std::io::Error| {
            Fault::new(format!(
                "{} could not be written, choose another place or free it: {e}",
                path.display()
            ))
        };
        let bytes = match &file.content {
            Content::Text(text) => text.clone().into_bytes(),
            Content::Engine(part, _) => stage.read(part)?,
        };

        path.parent()
            .map(fs::create_dir_all)
            .transpose()
            .map_err(unwritten)?;
        fs::write(&path, bytes).map_err(unwritten)?;
    }

    Ok(())
}

fn published(plan: &Plan, target: &Path) -> bool {
    let ours = |name: &&str| {
        fs::read(target.join(name)).is_ok_and(|bytes| marked(&String::from_utf8_lossy(&bytes)))
    };

    plan.format.layout().marks().iter().all(ours)
}

fn conflicts(plan: &Plan, target: &Path, confirmed: &[String]) -> Vec<String> {
    if published(plan, target) {
        return Vec::new();
    }

    plan.files
        .iter()
        .map(|file| &file.path)
        .filter(|path| !confirmed.contains(path))
        .filter(|path| target.join(path).try_exists().unwrap_or(true))
        .cloned()
        .collect()
}

fn write(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let plan = plan(args)?;
    let target: PathBuf = arg(args, "target")?;
    let confirmed: Vec<String> = arg::<Option<_>>(args, "replace")?.unwrap_or_default();
    let stage = Stage::of(args);
    let taken = conflicts(&plan, &target, &confirmed);

    if !taken.is_empty() {
        stage.clear();

        return Ok(json!({ "conflicts": taken, "path": target }));
    }

    let saved = save(&plan, &target, &stage);

    stage.clear();
    saved?;

    let mut value = summary(&plan);

    value["path"] = json!(target);
    value["snippets"] = json!(plan.snippets());
    value["name"] = json!(target.file_name().map(|n| n.to_string_lossy()));

    Ok(value)
}

inventory::submit! { Endpoint("publish.formats", formats) }
inventory::submit! { Endpoint("publish.plan", measure) }
inventory::submit! { Endpoint("publish.stage", stage) }
inventory::submit! { Endpoint("publish.write", write) }

inventory::submit! { Kind("publish", "Published charts") }
inventory::submit! { Trace("publish.write", "publish", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn pieces() -> Value {
        json!([{
            "title": "Revenue by region",
            "html": "<html><body><svg></svg></body></html>",
            "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
            "recipe": { "family": "bar", "kwargs": {}, "methods": [] },
            "width": 640,
            "height": 400,
        }])
    }

    fn call(endpoint: &str, args: Value) -> Result<Value, Fault> {
        dispatch(&Studio::default(), endpoint, &args)
    }

    #[test]
    fn plans_and_writes_a_site_and_a_file() {
        let dir = std::env::temp_dir().join(format!("sera-publish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let listed = call("publish.formats", Value::Null).unwrap();

        assert_eq!(listed[0]["id"], json!("file"));

        let planned = call(
            "publish.plan",
            json!({ "format": "site", "pieces": pieces() }),
        )
        .unwrap();

        assert_eq!(planned["over"], json!(false));
        assert!(planned["total"].as_u64().unwrap() > 0);

        let site = dir.join("q3");
        let args = json!({ "format": "site", "pieces": pieces(), "target": site });
        let written = call("publish.write", args).unwrap();

        assert!(site.join("index.html").exists());
        assert!(site.join("charts/revenue-by-region.svg").exists());
        assert_eq!(written["name"], json!("q3"));
        assert!(written["snippets"][0]["snippets"][0]["text"]
            .as_str()
            .unwrap()
            .contains("charts/revenue-by-region.html"));

        let file = dir.join("q3.html");
        let args = json!({ "format": "file", "pieces": pieces(), "target": file });

        call("publish.write", args).unwrap();

        let text = std::fs::read_to_string(&file).unwrap();

        assert!(text.contains("srcdoc=\"&lt;html&gt;"));

        let _ = std::fs::remove_dir_all(dir);
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sera-publish-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        std::fs::create_dir_all(&dir).unwrap();

        dir
    }

    fn text(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_folder_with_other_files_is_left_alone_until_they_are_confirmed() {
        let dir = folder("taken");

        std::fs::write(dir.join("index.html"), "mine").unwrap();
        std::fs::write(dir.join("style.css"), "mine").unwrap();
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();

        let publish = |replace: Value| {
            let args = json!({
                "format": "site",
                "pieces": pieces(),
                "target": dir,
                "replace": replace,
            });

            call("publish.write", args).unwrap()
        };

        let refused = publish(Value::Null);

        assert_eq!(refused["conflicts"], json!(["index.html", "style.css"]));
        assert!(refused.get("name").is_none());
        assert_eq!(text(dir.join("index.html")), "mine");
        assert!(!dir.join("embed.html").exists());
        assert!(!dir.join("charts").exists());

        let partly = publish(json!(["index.html"]));

        assert_eq!(partly["conflicts"], json!(["style.css"]));
        assert_eq!(text(dir.join("index.html")), "mine");

        let written = publish(refused["conflicts"].clone());

        assert!(written.get("conflicts").is_none());
        assert!(text(dir.join("index.html")).contains("Revenue by region"));
        assert_eq!(text(dir.join("notes.txt")), "mine");

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_site_published_here_is_updated_without_a_question() {
        let dir = folder("again");
        let publish = |title: &str| {
            let mut pieces = pieces();

            pieces[0]["title"] = json!(title);

            let args = json!({ "format": "site", "pieces": pieces, "target": dir });

            call("publish.write", args).unwrap()
        };

        publish("Revenue");

        let updated = publish("Margin");

        assert!(updated.get("conflicts").is_none());
        assert!(text(dir.join("index.html")).contains("Margin"));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn one_published_page_does_not_make_a_folder_a_site() {
        let dir = folder("single");
        let page = json!({
            "format": "file",
            "pieces": pieces(),
            "target": dir.join("index.html"),
        });

        call("publish.write", page).unwrap();
        std::fs::write(dir.join("style.css"), "mine").unwrap();

        let args = json!({ "format": "site", "pieces": pieces(), "target": dir });
        let refused = call("publish.write", args).unwrap();

        assert_eq!(refused["conflicts"], json!(["index.html", "style.css"]));
        assert_eq!(text(dir.join("style.css")), "mine");

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn titles_windows_reserves_still_write_readable_files() {
        let dir = folder("reserved");
        let titles = ["con", "NUL", "aux", "com1"];
        let pieces: Vec<Value> = titles
            .iter()
            .map(|title| {
                let mut piece = pieces()[0].clone();

                piece["title"] = json!(title);

                piece
            })
            .collect();
        let args = json!({ "format": "site", "pieces": pieces, "target": dir });

        call("publish.write", args).unwrap();

        for name in ["chart-con", "chart-nul", "chart-aux", "chart-com1"] {
            let charts = dir.join("charts");

            assert!(text(charts.join(format!("{name}.html"))).contains("srcdoc="));
            assert!(text(charts.join(format!("{name}.svg"))).starts_with("<svg"));
        }

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn refusing_an_empty_plan_or_an_unknown_format() {
        let empty = call("publish.plan", json!({ "format": "site", "pieces": [] }));
        let unknown = call(
            "publish.plan",
            json!({ "format": "pdf", "pieces": pieces() }),
        );

        assert!(empty.is_err());
        assert!(unknown.is_err());
    }

    #[test]
    fn the_engine_is_staged_in_parts_then_written_when_a_site_refreshes() {
        let dir = std::env::temp_dir().join(format!("sera-publish-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let part = |part: &str, at: u64, text: &str| {
            let args = json!({
                "stage": "engine",
                "part": part,
                "at": at,
                "base64": STANDARD.encode(text),
            });

            call("publish.stage", args)
        };

        part("script", 0, "x=1;\n").unwrap();
        part("binary", 0, "wa").unwrap();

        let grown = part("binary", 2, "sm").unwrap();

        assert_eq!(grown["bytes"], json!(4));
        assert!(part("binary", 9, "late").is_err());
        assert!(part("secrets", 0, "no").is_err());

        let options = json!({
            "refresh": "https://example.org/q3/data.json",
            "engine": { "script": 5, "binary": 4 },
        });
        let args = json!({
            "format": "site",
            "pieces": pieces(),
            "options": options,
            "stage": "engine",
            "target": dir,
        });

        call("publish.write", args).unwrap();

        let binary = std::fs::read(dir.join("engine/seraplot_bg.wasm")).unwrap();

        assert_eq!(binary, b"wasm");
        assert!(dir.join("refresh.js").exists());

        let _ = std::fs::remove_dir_all(dir);
    }
}
