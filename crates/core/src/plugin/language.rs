use std::{path::Path, sync::RwLock};

use serde_json::Value;

use super::{Plugin, Problem};
use crate::{
    script::{self, Fault},
    store::Table,
};

pub type Scan = fn(&str) -> Result<Vec<(String, Option<usize>)>, Fault>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    Embedded,
    Hosted,
}

#[derive(Debug)]
pub struct Language(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Option<&'static str>,
    pub Runtime,
    pub Scan,
);

impl Language {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn file(&self) -> &'static str {
        self.2
    }

    pub fn capability(&self) -> Option<&'static str> {
        self.3
    }

    pub fn runtime(&self) -> Runtime {
        self.4
    }

    pub fn scan(&self, code: &str) -> Result<Vec<(String, Option<usize>)>, Fault> {
        (self.5)(code)
    }
}

inventory::collect!(Language);

pub fn all() -> Vec<&'static Language> {
    let mut all: Vec<_> = inventory::iter::<Language>.into_iter().collect();
    all.sort_by_key(|language| language.id());
    all
}

pub fn find(id: &str) -> Option<&'static Language> {
    inventory::iter::<Language>
        .into_iter()
        .find(|language| language.id() == id)
}

pub fn of(folder: &Path) -> Result<&'static Language, Problem> {
    let found: Vec<_> = all()
        .into_iter()
        .filter(|language| folder.join(language.file()).is_file())
        .collect();
    let files = || {
        all()
            .iter()
            .map(|language| language.file())
            .collect::<Vec<_>>()
            .join(" or ")
    };
    match found.as_slice() {
        [only] => Ok(only),
        [] => Err(Problem::in_file(
            super::MANIFEST,
            format!("the plugin needs a {} next to it", files()),
        )),
        _ => Err(Problem::in_file(
            super::MANIFEST,
            format!(
                "the plugin holds {}, keep only one",
                found
                    .iter()
                    .map(|language| language.file())
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
        )),
    }
}

pub enum Call<'a> {
    Read(&'a str),
    Apply(&'a Table, &'a [Value]),
    Export(&'a Table),
}

impl Call<'_> {
    pub fn mode(&self) -> &'static str {
        match self {
            Self::Read(_) => "read",
            Self::Apply(..) => "apply",
            Self::Export(_) => "export",
        }
    }
}

pub enum Answer {
    Table(Table),
    Text(String),
}

pub type Host = Box<dyn Fn(&Plugin, &str, Call<'_>) -> Result<Answer, Fault> + Send + Sync>;

static HOSTS: RwLock<Vec<(&'static str, Host)>> = RwLock::new(Vec::new());

pub fn host(language: &'static str, run: Host) {
    let mut hosts = HOSTS
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    hosts.retain(|(id, _)| *id != language);
    hosts.push((language, run));
}

pub fn hosted(language: &str) -> bool {
    HOSTS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .any(|(id, _)| *id == language)
}

pub fn fault(message: impl Into<String>, line: Option<usize>) -> Fault {
    Fault {
        index: 0,
        line,
        column: None,
        message: message.into(),
    }
}

pub(super) fn run(plugin: &Plugin, function: &str, call: Call<'_>) -> Result<Answer, Fault> {
    let language = plugin.language;
    if let Some(capability) = language.capability().filter(|c| !plugin.allows(c)) {
        let title = super::capability::find(capability).map_or(capability, |c| c.title());
        return Err(fault(
            format!(
                "{function} needs the {title} permission, which {} was not granted",
                plugin.manifest.name
            ),
            None,
        ));
    }
    let hosts = HOSTS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (_, run) = hosts
        .iter()
        .find(|(id, _)| *id == language.id())
        .ok_or_else(|| {
            fault(
                format!("this build cannot run {} plugins", language.title()),
                None,
            )
        })?;
    run(plugin, function, call)
}

fn rhai(code: &str) -> Result<Vec<(String, Option<usize>)>, Fault> {
    Ok(script::compile(code)?
        .iter_functions()
        .map(|f| (f.name.to_owned(), Some(f.params.len())))
        .collect())
}

fn python(code: &str) -> Result<Vec<(String, Option<usize>)>, Fault> {
    Ok(code
        .lines()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("def ")
                .or_else(|| line.strip_prefix("async def "))?;
            let name = rest.split('(').next()?.trim();
            (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
                .then(|| (name.to_owned(), None))
        })
        .collect())
}

inventory::submit! { Language("rhai", "Rhai", "main.rhai", None, Runtime::Embedded, rhai) }
inventory::submit! { Language("python", "Python", "main.py", Some("python"), Runtime::Hosted, python) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_top_level_python_functions() {
        let code = "import pandas as pd\n\ndef read(text):\n    def inner(x):\n        return x\n    return pd.DataFrame()\n\nasync def later(frame, name='a'):\n    pass\n";
        let names: Vec<_> = python(code)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["read", "later"]);
        assert_eq!(
            rhai("fn a(x, y) { x }").unwrap(),
            [("a".to_owned(), Some(2))]
        );
        assert!(rhai("fn a(").is_err());
        assert_eq!(
            all().iter().map(|l| l.file()).collect::<Vec<_>>(),
            ["main.py", "main.rhai"]
        );
    }
}
