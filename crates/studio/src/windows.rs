use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, OnceLock},
};

const DETACHED: &str = "--window";
const EXPORT: &str = "--export";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launch {
    pub detached: bool,
    pub project: Option<PathBuf>,
    pub export: Option<PathBuf>,
}

impl Launch {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut launch = Self::default();
        let mut given = args.into_iter().skip(1);

        while let Some(arg) = given.next() {
            match arg.as_str() {
                DETACHED => launch.detached = true,
                EXPORT => launch.export = given.next().map(PathBuf::from),
                flag if flag.starts_with('-') => {}
                _ => launch.project = Some(PathBuf::from(arg)),
            }
        }

        launch
    }

    pub fn quiet(&self) -> bool {
        self.detached || self.export.is_some()
    }

    pub fn spawn(project: Option<&Path>) -> std::io::Result<u32> {
        Command::new(std::env::current_exe()?)
            .arg(DETACHED)
            .args(project)
            .spawn()
            .map(|child| child.id())
    }
}

pub type Quit = Arc<dyn Fn(i32) + Send + Sync>;

#[derive(Default)]
pub struct Exit(OnceLock<Quit>);

impl Exit {
    pub fn bind(&self, quit: Quit) {
        let _ = self.0.set(quit);
    }

    pub fn now(&self, code: i32) -> bool {
        match self.0.get() {
            Some(quit) => {
                quit(code);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Launch {
        Launch::parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn reads_the_window_flag_and_the_project() {
        assert_eq!(parse(&["sera"]), Launch::default());
        assert_eq!(
            parse(&["sera", "--window", "sales.sera"]),
            Launch {
                detached: true,
                project: Some(PathBuf::from("sales.sera")),
                export: None,
            }
        );

        assert_eq!(
            parse(&["sera", "q3.sera", "--export", "report.pdf"]).export,
            Some(PathBuf::from("report.pdf"))
        );
        assert_eq!(
            parse(&["sera", "--unknown", "a.sera"]).project,
            Some(PathBuf::from("a.sera"))
        );
    }
}
