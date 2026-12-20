use serde::Serialize;

const LOCAL: &str = "local";
const FALLBACK: &str = "You";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Actor {
    pub name: String,
    pub role: String,
}

impl Actor {
    pub fn new(name: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            role: role.into(),
        }
    }

    pub fn user() -> String {
        ["USERNAME", "USER", "LOGNAME"]
            .into_iter()
            .find_map(|key| std::env::var(key).ok().filter(|v| !v.trim().is_empty()))
            .unwrap_or_else(|| FALLBACK.to_owned())
    }

    pub fn local() -> Self {
        Self::new(Self::user(), LOCAL)
    }
}
