mod render;
mod verb;
mod verbs;

use std::path::Path;

use sera_desktop_core::{
    activity::{self, sink, Level},
    Dataset, Session,
};

type Flag = fn(&str) -> Result<(), String>;

const FLAGS: [(&str, &str, Flag); 2] = [
    ("--log-level", "<level>", level),
    ("--log-jsonl", "<file>", jsonl),
];

fn level(name: &str) -> Result<(), String> {
    let level = Level::parse(name).ok_or_else(|| format!("no log level named {name}"))?;
    activity::floor(level);
    sink::print_from(Some(level));
    Ok(())
}

fn jsonl(path: &str) -> Result<(), String> {
    sink::write_to(Path::new(path), u64::MAX);
    Ok(())
}

pub fn flags(args: &[String]) -> Result<Vec<String>, String> {
    let mut rest = Vec::new();
    let mut given = args.iter();
    while let Some(arg) = given.next() {
        match FLAGS.iter().find(|(name, _, _)| name == arg) {
            Some((name, value, apply)) => apply(
                given
                    .next()
                    .ok_or_else(|| format!("{name} needs a {value}"))?,
            )?,
            None => rest.push(arg.clone()),
        }
    }
    Ok(rest)
}

pub fn open<'s>(session: &'s mut Session, args: &[String]) -> Result<&'s Dataset, String> {
    let path = args.first().ok_or("missing <dataset> argument")?;
    let id = session
        .open(Path::new(path))
        .map_err(|e| format!("{path}: {e}"))?;
    session.dataset(id).ok_or_else(|| format!("{path}: closed"))
}

pub fn usage() -> String {
    let verbs = render::grid(verb::all().into_iter().map(|v| {
        [
            format!("{} {}", v.name(), v.args()).trim_end().to_owned(),
            v.summary().to_owned(),
        ]
    }));
    let options = render::grid(
        FLAGS
            .iter()
            .map(|(name, value, _)| [format!("{name} {value}"), String::new()]),
    );
    format!(
        "sera-desktop {}\n\nusage: sera-desktop [options] <verb> [args]\n       sera-desktop <dataset>\n\n{verbs}\n\noptions:\n{options}",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn dispatch(args: &[String]) -> Result<String, String> {
    let args = &flags(args)?;
    let mut session = Session::default();
    match args.first().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => Ok(usage()),
        Some("-V" | "--version") => Ok(format!("sera-desktop {}", env!("CARGO_PKG_VERSION"))),
        Some(name) => match verb::find(name) {
            Some(verb) => activity::measure("cli", verb.name(), |span| {
                span.detail(args[1..].join(" "));
                verb.run(&mut session, &args[1..])
            }),
            None => ["describe", "suggest"]
                .iter()
                .filter_map(|v| verb::find(v))
                .map(|v| v.run(&mut session, args))
                .collect::<Result<Vec<_>, _>>()
                .map(|parts| parts.join("\n\n")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn every_verb_is_listed_in_the_usage() {
        let usage = usage();
        assert!(verb::all().iter().all(|v| usage.contains(v.name())));
    }

    #[test]
    fn runs_catalog_verbs_without_a_dataset() {
        assert!(dispatch(&args(&["formats"])).unwrap().contains(".csv"));
        assert!(dispatch(&args(&["commands"]))
            .unwrap()
            .contains("file.open"));
        assert!(dispatch(&args(&["engine"])).unwrap().contains("scalar"));
    }

    #[test]
    fn reports_missing_arguments_and_files() {
        assert_eq!(
            dispatch(&args(&["stats"])).unwrap_err(),
            "missing <dataset> argument"
        );
        assert!(dispatch(&args(&["nope.csv"]))
            .unwrap_err()
            .starts_with("nope.csv:"));
    }

    #[test]
    fn logs_each_verb_as_json_lines_when_asked() {
        let path = std::env::temp_dir().join(format!("sera-cli-log-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let file = path.to_string_lossy().into_owned();
        assert!(dispatch(&args(&["--log-jsonl", &file, "formats"]))
            .unwrap()
            .contains(".csv"));
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.lines().any(|line| [
            r#""source":"cli""#,
            r#""action":"formats""#,
            r#""duration_ms":"#
        ]
        .iter()
        .all(|part| line.contains(part))));
        assert_eq!(
            dispatch(&args(&["--log-level"])).unwrap_err(),
            "--log-level needs a <level>"
        );
        assert!(dispatch(&args(&["--log-level", "loud", "formats"])).is_err());
        assert!(usage().contains("--log-jsonl <file>"));
    }

    #[test]
    fn describes_and_suggests_a_real_file() {
        let path = std::env::temp_dir().join(format!("sera-cli-{}.csv", std::process::id()));
        std::fs::write(&path, "region,sales\nnorth,3\nsouth,5\n").unwrap();
        let path = path.to_string_lossy().into_owned();
        let out = dispatch(&args(&[&path])).unwrap();
        assert!(out.contains("2 rows × 2 columns") && out.contains("labels=region, values=sales"));
        assert!(dispatch(&args(&["stats", &path]))
            .unwrap()
            .contains("mean=4"));
    }
}
