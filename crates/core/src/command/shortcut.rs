use std::{collections::HashMap, fmt};

use super::{all, Command};

const MODIFIERS: &[(&str, &[&str])] = &[
    (
        "Mod",
        &[
            "mod",
            "ctrl",
            "control",
            "cmd",
            "command",
            "cmdorctrl",
            "meta",
            "super",
        ],
    ),
    ("Shift", &["shift"]),
    ("Alt", &["alt", "option"]),
];

const NAMED: &[&str] = &[
    "Enter",
    "Escape",
    "Tab",
    "Space",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
];

#[derive(Debug, PartialEq, Eq)]
pub enum ShortcutError {
    Empty,
    Key(String),
    Bare(String),
}

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShortcutError::Empty => write!(f, "the shortcut has no key"),
            ShortcutError::Key(key) => write!(f, "{key} is not a key a shortcut can use"),
            ShortcutError::Bare(key) => {
                write!(f, "{key} needs Ctrl, Shift or Alt, only F1–F12 work alone")
            }
        }
    }
}

impl std::error::Error for ShortcutError {}

fn function(key: &str) -> bool {
    key.strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n))
}

fn key(part: &str) -> Option<String> {
    let mut chars = part.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        _ => NAMED
            .iter()
            .chain(&[
                "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
            ])
            .find(|name| name.eq_ignore_ascii_case(part))
            .map(|name| name.to_string()),
    }
}

pub fn normalize(text: &str) -> Result<String, ShortcutError> {
    let parts: Vec<&str> = text
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let (last, rest) = parts.split_last().ok_or(ShortcutError::Empty)?;
    let held: Vec<&str> = MODIFIERS
        .iter()
        .filter(|(_, names)| {
            rest.iter()
                .any(|p| names.contains(&p.to_lowercase().as_str()))
        })
        .map(|(name, _)| *name)
        .collect();
    if let Some(stray) = rest.iter().find(|p| {
        !MODIFIERS
            .iter()
            .any(|(_, names)| names.contains(&p.to_lowercase().as_str()))
    }) {
        return Err(ShortcutError::Key(stray.to_string()));
    }
    let key = key(last).ok_or_else(|| ShortcutError::Key(last.to_string()))?;
    if held.is_empty() && !function(&key) {
        return Err(ShortcutError::Bare(key));
    }
    Ok(held
        .into_iter()
        .chain([key.as_str()])
        .collect::<Vec<_>>()
        .join("+"))
}

pub struct Keymap(HashMap<&'static str, Option<String>>);

impl Keymap {
    pub fn new(overrides: &HashMap<String, Option<String>>) -> Self {
        Self(
            all()
                .into_iter()
                .map(|c| {
                    let bound = overrides
                        .get(c.id())
                        .cloned()
                        .unwrap_or_else(|| c.shortcut().map(str::to_owned));
                    (c.id(), bound)
                })
                .collect(),
        )
    }

    pub fn get(&self, id: &str) -> Option<&str> {
        self.0.get(id).and_then(|s| s.as_deref())
    }

    pub fn owner(&self, shortcut: &str, except: &str) -> Option<&'static Command> {
        all()
            .into_iter()
            .find(|c| c.id() != except && self.get(c.id()) == Some(shortcut))
    }

    pub fn conflicts(&self) -> Vec<(&'static Command, &'static Command)> {
        let commands = all();
        commands
            .iter()
            .enumerate()
            .flat_map(|(i, a)| commands[i + 1..].iter().map(move |b| (*a, *b)))
            .filter(|(a, b)| self.get(a.id()).is_some() && self.get(a.id()) == self.get(b.id()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_whatever_the_spelling() {
        assert_eq!(normalize("ctrl+shift+k").unwrap(), "Mod+Shift+K");
        assert_eq!(normalize("Alt + Cmd + arrowup").unwrap(), "Mod+Alt+ArrowUp");
        assert_eq!(normalize("f5").unwrap(), "F5");
        assert_eq!(normalize("Mod+7").unwrap(), "Mod+7");
        assert_eq!(normalize(""), Err(ShortcutError::Empty));
        assert_eq!(normalize("K"), Err(ShortcutError::Bare("K".into())));
        assert_eq!(
            normalize("Mod+Hyper+K"),
            Err(ShortcutError::Key("Hyper".into()))
        );
        assert_eq!(normalize("Mod+F13"), Err(ShortcutError::Key("F13".into())));
    }

    #[test]
    fn overrides_win_and_conflicts_are_found() {
        let defaults = Keymap::new(&HashMap::new());
        assert_eq!(defaults.get("file.open"), Some("Mod+O"));
        assert!(defaults.conflicts().is_empty());
        let moved = HashMap::from([
            ("file.open".to_owned(), Some("Mod+K".to_owned())),
            ("view.palette".to_owned(), None),
            ("data.cache".to_owned(), Some("Mod+K".to_owned())),
        ]);
        let keymap = Keymap::new(&moved);
        assert_eq!(keymap.get("file.open"), Some("Mod+K"));
        assert_eq!(keymap.get("view.palette"), None);
        assert_eq!(
            keymap.owner("Mod+K", "file.open").map(Command::id),
            Some("data.cache")
        );
        assert!(keymap.owner("Mod+O", "x").is_none());
        assert_eq!(keymap.conflicts().len(), 1);
    }
}
