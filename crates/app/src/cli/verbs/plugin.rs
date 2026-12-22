use std::path::{Path, PathBuf};

use sera_desktop_core::{
    plugin::{
        archive,
        catalog::{self, Catalog, Listing},
        check::{self, Report},
        template, Plugin, Runtime,
    },
    Session,
};

use crate::cli::{render, verb::Verb};

type Act = fn(&[String]) -> Result<String, String>;

const ACTIONS: [(&str, &str, &str, Act); 5] = [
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
        "index",
        "[index.json]",
        "Validate a catalog index and check every archive stored next to it",
        index,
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
        "wrote {id} in {}\n{}\nnext: edit {}, run `sera-desktop plugin check {}`, then install the folder from View, Plugins",
        target.display(),
        summary(&report),
        made.language().file(),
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
        (0, _) if report.language.runtime() == Runtime::Hosted => format!(
            "{} checked, its functions run with {} once the plugin is installed",
            report.language.file(),
            report.language.title()
        ),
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
    let sha256 = archive::sha256(&bytes);
    let name = out
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Ok(format!(
        "{}\npacked {} ({})\nsha256 {sha256}\ncatalog entry: \"id\": \"{}\", \"version\": \"{}\", \"download\": \"archives/{name}\", \"sha256\": \"{sha256}\"",
        summary(&report),
        out.display(),
        render::bytes(bytes.len()),
        report.id,
        report.version,
    ))
}

fn audit(index: &Path, listing: &Listing) -> Result<String, String> {
    let address = catalog::resolve(&index.to_string_lossy(), &listing.download);
    if address.starts_with("https://") {
        return Ok("listed, stored elsewhere".into());
    }
    let bytes = std::fs::read(&address).map_err(|e| format!("{address}: {e}"))?;
    listing.verify(&bytes).map_err(|p| p.to_string())?;
    let scratch = std::env::temp_dir().join(format!(
        "sera-index-{}-{}-{}",
        listing.id,
        listing.version,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&scratch);
    let outcome = archive::unpack(&bytes, &scratch)
        .and_then(|root| {
            let plugin = Plugin::load(&root)?;
            listing.agrees(&plugin.manifest)?;
            check::check(&root)
        })
        .map_err(|p| p.to_string())
        .and_then(|report| match report.passed() {
            true => Ok(format!("{} tests passed", report.outcomes.len())),
            false => Err(summary(&report)),
        });
    let _ = std::fs::remove_dir_all(&scratch);
    outcome
}

fn index(args: &[String]) -> Result<String, String> {
    let given = positional(args);
    let path = PathBuf::from(given.first().copied().unwrap_or(catalog::INDEX));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let catalog = Catalog::parse(&text).map_err(|p| format!("{}: {p}", path.display()))?;
    let checked: Vec<_> = catalog
        .listings
        .iter()
        .map(|listing| (listing, audit(&path, listing)))
        .collect();
    let failed = checked
        .iter()
        .filter(|(_, outcome)| outcome.is_err())
        .count();
    let table = render::grid(checked.iter().map(|(listing, outcome)| {
        [
            match outcome {
                Ok(_) => "ok".to_owned(),
                Err(_) => "FAILED".to_owned(),
            },
            listing.id.clone(),
            listing.version.to_string(),
            match outcome {
                Ok(detail) | Err(detail) => detail.clone(),
            },
        ]
    }));
    let verdict = format!("{} plugins listed, {failed} failed", checked.len());
    match failed {
        0 => Ok(format!("{table}\n{verdict}")),
        _ => Err(format!("{table}\n{verdict}")),
    }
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

inventory::submit! { Verb("plugin", "new|check|pack|index|kinds", "Write, test and pack plugins and check catalog indexes", run) }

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
        let bytes = std::fs::read(&out).unwrap();
        std::fs::create_dir_all(root.join("archives")).unwrap();
        std::fs::write(root.join("archives").join("unit.seraplugin"), &bytes).unwrap();
        let entry = |sha: &str| {
            format!(
                r#"{{ "format": 1, "plugins": [{{ "id": "unit-tools", "name": "Unit tools", "version": "0.1.0", "download": "archives/unit.seraplugin", "sha256": "{sha}" }}] }}"#
            )
        };
        let index = root.join(catalog::INDEX);
        std::fs::write(&index, entry(&archive::sha256(&bytes))).unwrap();
        let place = index.to_string_lossy().into_owned();
        assert!(run(&mut session, &given(&["index", &place]))
            .unwrap()
            .contains("1 plugins listed, 0 failed"));
        std::fs::write(&index, entry(&"0".repeat(64))).unwrap();
        assert!(run(&mut session, &given(&["index", &place]))
            .unwrap_err()
            .contains("checksum"));
        assert!(run(&mut session, &given(&["kinds"]))
            .unwrap()
            .contains("exporters"));
    }
}
