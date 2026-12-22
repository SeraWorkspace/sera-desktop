use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    Studio,
};

const LIMIT: u64 = 1 << 20;

const LANGUAGES: [(&str, &str, &str); 2] = [("python", "Python", "py"), ("rhai", "Rhai", "rhai")];

fn language(path: &Path) -> Result<&'static str, Fault> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    LANGUAGES
        .iter()
        .find(|(_, _, known)| *known == extension)
        .map(|(id, _, _)| *id)
        .ok_or_else(|| {
            let known: Vec<_> = LANGUAGES.iter().map(|(_, _, e)| format!(".{e}")).collect();
            Fault::new(format!(
                "{} is not a script, open a {} file",
                path.display(),
                known.join(" or ")
            ))
        })
}

fn described(path: &Path, language: &str) -> Value {
    let part = |name: Option<&std::ffi::OsStr>| {
        name.map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    json!({
        "path": path,
        "file": part(path.file_name()),
        "name": part(path.file_stem()),
        "language": language,
    })
}

fn languages(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(json!(LANGUAGES
        .iter()
        .map(|(id, title, extension)| json!({ "id": id, "title": title, "extension": extension }))
        .collect::<Vec<_>>()))
}

fn read(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let language = language(&path)?;
    if std::fs::metadata(&path)?.len() > LIMIT {
        return Err(Fault::new(format!(
            "{} is larger than {} KiB",
            path.display(),
            LIMIT >> 10
        )));
    }
    let bytes = std::fs::read(&path)?;
    let code = String::from_utf8(bytes)
        .map_err(|_| Fault::new(format!("{} is not UTF-8 text", path.display())))?;
    let mut file = described(&path, language);
    file["code"] = json!(code.trim_start_matches('\u{feff}').replace("\r\n", "\n"));
    Ok(file)
}

fn write(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let path: PathBuf = arg(args, "path")?;
    let code: String = arg(args, "code")?;
    let language = language(&path)?;
    std::fs::write(&path, &code)?;
    let mut file = described(&path, language);
    file["bytes"] = json!(code.len());
    Ok(file)
}

inventory::submit! { Endpoint("files.languages", languages) }
inventory::submit! { Endpoint("files.read", read) }
inventory::submit! { Endpoint("files.write", write) }
inventory::submit! { Kind("files.write", "Saved a script file") }
inventory::submit! { Trace("files.write", "files.write", Source::Result("/file")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sera-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_and_writes_python_and_rhai_scripts() {
        let dir = folder("round");
        let studio = Studio::default();
        let script = dir.join("clean.py");
        std::fs::write(&script, "\u{feff}import csv\r\nprint(1)\r\n").unwrap();
        let file = dispatch(&studio, "files.read", &json!({ "path": script })).unwrap();
        assert_eq!(file["language"], json!("python"));
        assert_eq!(file["name"], json!("clean"));
        assert_eq!(file["file"], json!("clean.py"));
        assert_eq!(file["code"], json!("import csv\nprint(1)\n"));
        let copy = dir.join("Tidy.RHAI");
        let written = dispatch(
            &studio,
            "files.write",
            &json!({ "path": copy, "code": "table.drop_empty();\n" }),
        )
        .unwrap();
        assert_eq!(written["language"], json!("rhai"));
        assert_eq!(written["bytes"], json!(20));
        assert_eq!(
            std::fs::read_to_string(&copy).unwrap(),
            "table.drop_empty();\n"
        );
        let listed = dispatch(&studio, "files.languages", &json!({})).unwrap();
        assert_eq!(listed[0]["extension"], json!("py"));
        assert_eq!(listed[1]["id"], json!("rhai"));
    }

    #[test]
    fn refuses_other_files_and_large_ones() {
        let dir = folder("refuse");
        let studio = Studio::default();
        let data = dir.join("data.csv");
        std::fs::write(&data, "a\n1\n").unwrap();
        let fault = dispatch(&studio, "files.read", &json!({ "path": data })).unwrap_err();
        assert!(fault.to_string().contains(".py or .rhai"));
        let fault = dispatch(
            &studio,
            "files.write",
            &json!({ "path": dir.join("x.exe"), "code": "" }),
        )
        .unwrap_err();
        assert!(fault.to_string().contains("not a script"));
        assert!(!dir.join("x.exe").exists());
        let big = dir.join("big.py");
        std::fs::write(&big, vec![b'#'; (LIMIT + 1) as usize]).unwrap();
        let fault = dispatch(&studio, "files.read", &json!({ "path": big })).unwrap_err();
        assert!(fault.to_string().contains("larger than 1024 KiB"));
    }
}
