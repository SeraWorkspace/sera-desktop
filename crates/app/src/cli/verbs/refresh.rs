use std::{
    env, fs,
    path::{absolute, PathBuf},
    process::Command,
};

use sera_desktop_core::Session;

use crate::cli::verb::Verb;

const STUDIO: &str = "sera-studio";
const OVERRIDE: &str = "SERA_DESKTOP_STUDIO";
const STATUS: &str = "SERA_DESKTOP_STATUS";
const EXPORT: &str = "--export";
const FORMATS: [&str; 3] = ["pdf", "png", "html"];

#[derive(Debug, PartialEq)]
struct Request {
    project: PathBuf,
    export: PathBuf,
}

impl Request {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut project = None;
        let mut export = None;
        let mut given = args.iter();

        while let Some(arg) = given.next() {
            match arg.as_str() {
                EXPORT => export = given.next().map(PathBuf::from),
                _ => project = Some(PathBuf::from(arg)),
            }
        }

        let project = project.ok_or("missing <project> argument")?;
        let export = export.ok_or("missing --export <file>")?;

        if !project.is_file() {
            return Err(format!("{}: no such project", project.display()));
        }

        let extension = export
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        if !FORMATS.contains(&extension.as_str()) {
            return Err(format!(
                "export as {}, not .{extension}",
                FORMATS.join(", ")
            ));
        }

        Ok(Self {
            project: absolute(&project).map_err(|e| e.to_string())?,
            export: absolute(&export).map_err(|e| e.to_string())?,
        })
    }
}

fn studio() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os(OVERRIDE) {
        return Ok(PathBuf::from(path));
    }

    let current = env::current_exe().map_err(|e| e.to_string())?;
    let name = format!("{STUDIO}{}", env::consts::EXE_SUFFIX);
    let beside = current.with_file_name(name);

    match beside.exists() {
        true => Ok(beside),
        false => Err(format!(
            "{} was not found next to sera-desktop: set {OVERRIDE} to its path",
            beside.display()
        )),
    }
}

fn run(_: &mut Session, args: &[String]) -> Result<String, String> {
    let request = Request::parse(args)?;
    let status = env::temp_dir().join(format!("sera-refresh-{}.txt", std::process::id()));

    let exit = Command::new(studio()?)
        .arg(&request.project)
        .arg(EXPORT)
        .arg(&request.export)
        .env(STATUS, &status)
        .status()
        .map_err(|e| format!("could not start the studio: {e}"))?;

    let message = fs::read_to_string(&status).unwrap_or_default();
    let _ = fs::remove_file(&status);

    match exit.success() {
        true => Ok(format!("exported {}", request.export.display())),
        false if message.is_empty() => Err(format!(
            "the studio closed before the export was written ({exit}): open {} in the app to see why",
            request.project.display()
        )),
        false => Err(message),
    }
}

inventory::submit! {
    Verb(
        "refresh",
        "<project> --export <file>",
        "Refresh every source of a project and export its dashboard as PDF, PNG or HTML",
        run,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Request, String> {
        let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        Request::parse(&owned)
    }

    #[test]
    fn reads_the_project_and_the_export_file() {
        let dir = std::env::temp_dir().join(format!("sera-refresh-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let project = dir.join("sales.sera");
        fs::write(&project, "{}").unwrap();
        let named = project.to_string_lossy().to_string();

        let request = parse(&[&named, "--export", "report.pdf"]).unwrap();

        assert!(request.project.is_absolute() && request.project.ends_with("sales.sera"));
        assert!(request.export.is_absolute() && request.export.ends_with("report.pdf"));

        let missing = parse(&["--export", "a.pdf"]).err();
        assert_eq!(missing, Some("missing <project> argument".into()));

        let unnamed = parse(&[&named]).err();
        assert_eq!(unnamed, Some("missing --export <file>".into()));

        let format = parse(&[&named, "--export", "a.docx"]).err();
        assert_eq!(format, Some("export as pdf, png, html, not .docx".into()));

        let absent = parse(&["absent.sera", "--export", "a.pdf"]).err().unwrap();
        assert!(absent.ends_with("absent.sera: no such project"));

        fs::remove_dir_all(dir).ok();
    }
}
