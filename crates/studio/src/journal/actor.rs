use std::cell::RefCell;

use serde::Serialize;

const LOCAL: &str = "local";
const HOST: &str = "host";
const GUEST: &str = "guest";
const FALLBACK: &str = "You";

thread_local! {
    static ACTING: RefCell<Option<Actor>> = const { RefCell::new(None) };
}

struct Acting(Option<Actor>);

impl Drop for Acting {
    fn drop(&mut self) {
        ACTING.set(self.0.take());
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Actor {
    pub name: String,
    pub role: String,
    #[serde(skip)]
    pub id: u64,
}

impl Actor {
    pub fn new(name: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            role: role.into(),
            id: 0,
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

    pub fn host(name: &str) -> Self {
        Self::new(name, HOST)
    }

    pub fn current() -> Option<Self> {
        ACTING.with_borrow(Clone::clone)
    }

    pub fn acting<T>(&self, run: impl FnOnce() -> T) -> T {
        let _restore = Acting(ACTING.replace(Some(self.clone())));
        run()
    }

    pub fn is_guest(&self) -> bool {
        self.role == GUEST
    }

    pub fn guest(id: u64, name: &str) -> Self {
        Self {
            id,
            ..Self::new(name, GUEST)
        }
    }
}
