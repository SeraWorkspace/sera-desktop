use std::path::{Path, PathBuf};

use sera_desktop_core::{
    plugin::{
        archive,
        check::{self, Report},
        template,
    },
    Session,
};

use crate::cli::{render, verb::Verb};

type Act = fn(&[String]) -> Result<String, String>;

const ACTIONS: [(&str, &str, &str, Act); 4] = [
    (
        "new",
        "<name> [--kind <kind>] [--in <folder>]",
        "Write a working plugin with its tests",
        new,
    ),
    (
        "check",
        "[folder]",
        "Validate the manifest and the code and run tests.rhai",
        verify,
    ),
    (
        "pack",
        "[folder] [--out <file>]",
        "Check, then build the .seraplugin archive and print its sha256",
        pack,
    ),
    (
        "kinds",
        "",
        "List the kinds of plugin `new` can write",
        kinds,
    ),
];

fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|at| args.get(at + 1))
        .map(String::as_str)
}

fn positional(args: &[String]) -> Vec<&str> {
    let mut rest = Vec::new();
    let mut given = args.iter();
    while let Some(arg) = given.next() {
        match arg.starts_with("--") {
            true => drop(given.next()),
            false => rest.push(arg.as_str()),
        }
    }
    rest
}

fn folder(args: &[String]) -> PathBuf {
    PathBuf::from(positional(args).first().copied().unwrap_or("."))
}

fn kinds(_: &[String]) -> Result<String, String> {
    Ok(render::grid(template::all().into_iter().map(|t| {
        [
            t.kind().to_owned(),
            t.summary().to_owned(),
            format!("\"{}\"", t.key()),
        ]
    })))
}

fn new(args: &[String]) -> Result<String, String> {
    let name = positional(args)
        .first()
        .copied()
        .ok_or("plugin new needs a <name>")?;
    let kind = option(args, "--kind").unwrap_or("transform");
    let made = template::find(kind).ok_or_else(|| {
        let known: Vec<_> = template::all().iter().map(|t| t.kind()).collect();
        format!("no plugin kind named {kind}, use {}", known.join(", "))
    })?;
    let root = PathBuf::from(option(args, "--in").unwrap_or("."));
    let target = root.join(template::slug(name));
    let id = made.write(&target, name).map_err(|e| e.to_string())?;
    let report = check::check(&target).map_err(|p| p.to_string())?;
    Ok(format!(
        "wrote {id} in {}\n{}\nnext: edit main.rhai, run `sera-desktop plugin check {}`, then install the folder from View, Plugins",
        target.display(),
        summary(&report),
        target.display()
    ))
}

fn summary(report: &Report) -> String {
    let lines = render::grid(report.outcomes.iter().map(|o| {
        [
            match o.error {
                None => "ok".to_owned(),
                Some(_) => "FAILED".to_owned(),
            },
            o.name.clone(),
            format!("{:.1} ms", o.took.as_secs_f64() * 1000.0),
            o.error.clone().unwrap_or_default(),
        ]
    }));
    let verdict = match (report.outcomes.len(), report.failed()) {
        (0, _) => "no test found, add fn test_something() to tests.rhai".to_owned(),
        (all, 0) => format!("{all} passed"),
        (all, failed) => format!("{failed} of {all} failed"),
    };
    format!(
        "{} {} ({})\n{lines}\n{verdict}",
        report.name, report.version, report.id
    )
}

fn checked(folder: &Path) -> Result<Report, String> {
    let report = check::check(folder).map_err(|p| format!("{}: {p}", folder.display()))?;
    match report.passed() {
        true => Ok(report),
        false => Err(summary(&report)),
    }
}

fn verify(args: &[String]) -> Result<String, String> {
    checked(&folder(args)).map(|report| summary(&report))
}

fn pack(args: &[String]) -> Result<String, String> {
    let folder = folder(args);
    let report = checked(&folder)?;
    let bytes = archive::pack(&folder).map_err(|e| e.to_string())?;
    let out = option(args, "--out").map_or_else(
        || {
            PathBuf::from(format!(
                "{}-{}.{}",
                report.id,
                report.version,
                archive::EXTENSION
            ))
        },
        PathBuf::from,
    );
    std::fs::write(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(format!(
        "{}\npacked {} ({})\nsha256 {}",
        summary(&report),
        out.display(),
        render::bytes(bytes.len()),
        archive::sha256(&bytes)
    ))
}

fn run(_: &mut Session, args: &[String]) -> Result<String, String> {
    let usage = || {
        render::grid(ACTIONS.iter().map(|(name, given, summary, _)| {
            [format!("plugin {name} {given}"), summary.to_string()]
        }))
    };
    match args.first() {
        None => Ok(usage()),
        Some(name) => ACTIONS
            .iter()
            .find(|(known, ..)| known == name)
            .map(|(.., act)| act(&args[1..]))
            .unwrap_or_else(|| Err(format!("no plugin action named {name}\n{}", usage()))),
    }
}

inventory::submit! { Verb("plugin", "new|check|pack|kinds", "Write, test and pack plugins", run) }

#[cfg(test)]
mod tests {
    use super::*;

    fn given(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn writes_checks_and_packs_a_plugin() {
        let root = std::env::temp_dir().join(format!("sera-cli-plugin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let place = root.to_string_lossy().into_owned();
        let mut session = Session::default();
        let made = run(
            &mut session,
            &given(&["new", "Unit Tools", "--kind", "command", "--in", &place]),
        )
        .unwrap();
        assert!(made.contains("wrote unit-tools") && made.contains("1 passed"));
        let folder = root.join("unit-tools").to_string_lossy().into_owned();
        assert!(run(&mut session, &given(&["check", &folder]))
            .unwrap()
            .contains("test_lowercases_text"));
        let out = root.join("unit.seraplugin").to_string_lossy().into_owned();
        let packed = run(&mut session, &given(&["pack", &folder, "--out", &out])).unwrap();
        assert!(packed.contains("sha256 ") && std::path::Path::new(&out).is_file());
        std::fs::write(
            root.join("unit-tools").join(check::TESTS),
            "fn test_no() { expect(false, \"never\"); }",
        )
        .unwrap();
        assert!(run(&mut session, &given(&["pack", &folder]))
            .unwrap_err()
            .contains("never"));
        assert!(run(&mut session, &given(&["new", "x", "--kind", "nope"]))
            .unwrap_err()
            .contains("transform"));
        assert!(run(&mut session, &given(&["kinds"]))
            .unwrap()
            .contains("exporters"));
    }
}
