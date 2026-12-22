use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use super::{within, Language, Plugin, Problem, Runtime, CODE};
use crate::script::{self, Limits};

pub const TESTS: &str = "tests.rhai";
pub const PREFIX: &str = "test_";
const PRELUDE: &str = "fn expect(ok, message) { if !ok { throw message; } }\n";

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub name: String,
    pub took: Duration,
    pub error: Option<String>,
}

#[derive(Debug)]
pub struct Report {
    pub id: String,
    pub name: String,
    pub version: String,
    pub language: &'static Language,
    pub outcomes: Vec<Outcome>,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.outcomes.iter().all(|outcome| outcome.error.is_none())
    }

    pub fn failed(&self) -> usize {
        self.outcomes.iter().filter(|o| o.error.is_some()).count()
    }
}

struct Joined {
    code: String,
    main: usize,
}

impl Joined {
    fn new(main: &str, tests: &str) -> Self {
        let main = main.trim_end();
        Self {
            code: format!("{PRELUDE}{main}\n{tests}"),
            main: main.lines().count(),
        }
    }

    fn located(&self, fault: &script::Fault) -> String {
        let line = fault.line.map(|line| line.saturating_sub(1));
        match line {
            Some(line) if line > self.main => {
                format!("{TESTS} line {}: {}", line - self.main, fault.message)
            }
            Some(line) if line > 0 => format!("{CODE} line {line}: {}", fault.message),
            _ => fault.message.clone(),
        }
    }
}

pub fn check(folder: &Path) -> Result<Report, Problem> {
    let plugin = Plugin::load(folder)?;
    if plugin.language.runtime() == Runtime::Hosted {
        return Ok(Report {
            id: plugin.manifest.id.clone(),
            name: plugin.manifest.name.clone(),
            version: plugin.manifest.version.clone(),
            language: plugin.language,
            outcomes: Vec::new(),
        });
    }
    let tests = match folder.join(TESTS) {
        path if path.is_file() => {
            fs::read_to_string(&path).map_err(|e| Problem::in_file(TESTS, e.to_string()))?
        }
        _ => String::new(),
    };
    let joined = Joined::new(&plugin.code, &tests);
    let ast = script::compile(&joined.code)
        .map_err(|fault| Problem::in_file(TESTS, joined.located(&fault)))?;
    let names: Vec<String> = ast
        .iter_functions()
        .filter(|f| f.name.starts_with(PREFIX) && f.params.is_empty())
        .map(|f| f.name.to_owned())
        .collect();
    let granted = plugin.manifest.capabilities.clone();
    let plugin: &'static Plugin = Box::leak(Box::new(plugin.grant(&granted)));
    let outcomes = names
        .into_iter()
        .map(|name| {
            let started = Instant::now();
            let result = within(plugin, || {
                script::call(&joined.code, &name, (), Limits::default())
            });
            Outcome {
                took: started.elapsed(),
                error: result.err().map(|fault| joined.located(&fault)),
                name,
            }
        })
        .collect();
    Ok(Report {
        id: plugin.manifest.id.clone(),
        name: plugin.manifest.name.clone(),
        version: plugin.manifest.version.clone(),
        language: plugin.language,
        outcomes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(name: &str, code: &str, tests: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("sera-check-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join(super::super::MANIFEST),
            r#"{ "name": "Checked", "transforms": [{ "function": "half" }] }"#,
        )
        .unwrap();
        fs::write(folder.join(CODE), code).unwrap();
        fs::write(folder.join(TESTS), tests).unwrap();
        folder
    }

    #[test]
    fn runs_each_test_and_points_at_the_failing_line() {
        let folder = plugin(
            "lines",
            "fn half(name) {\n    this.map(name, |v| v / 2.0);\n}\n",
            "fn test_halves() {\n    let t = table_of([\"x\"], [[4.0]]);\n    t.half(\"x\");\n    expect(t.column(\"x\")[0] == 2.0, \"4 halved is 2\");\n}\n\nfn test_wrong() {\n    expect(1 == 2, \"one is not two\");\n}\n\nfn helper() { 1 }\n",
        );
        let report = check(&folder).unwrap();
        assert_eq!(report.outcomes.len(), 2);
        assert_eq!(report.failed(), 1);
        assert!(!report.passed());
        let wrong = report
            .outcomes
            .iter()
            .find(|o| o.name == "test_wrong")
            .unwrap();
        assert!(wrong.error.as_deref().unwrap().contains("one is not two"));
        let broken = plugin(
            "syntax",
            "fn half(name) { this }\n",
            "fn test_x() {\n  let = ;\n}\n",
        );
        assert!(check(&broken).unwrap_err().to_string().contains(TESTS));
    }
}
