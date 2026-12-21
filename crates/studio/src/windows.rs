use std::{
    path::{Path, PathBuf},
    process::Command,
};

const DETACHED: &str = "--window";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launch {
    pub detached: bool,
    pub project: Option<PathBuf>,
}

impl Launch {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        args.into_iter()
            .skip(1)
            .fold(Self::default(), |launch, arg| match arg.as_str() {
                DETACHED => Self {
                    detached: true,
                    ..launch
                },
                flag if flag.starts_with('-') => launch,
                _ => Self {
                    project: Some(PathBuf::from(arg)),
                    ..launch
                },
            })
    }

    pub fn spawn(project: Option<&Path>) -> std::io::Result<u32> {
        Command::new(std::env::current_exe()?)
            .arg(DETACHED)
            .args(project)
            .spawn()
            .map(|child| child.id())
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
            }
        );
        assert_eq!(
            parse(&["sera", "--unknown", "a.sera"]).project,
            Some(PathBuf::from("a.sera"))
        );
    }
}
