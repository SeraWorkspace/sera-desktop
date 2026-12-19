use sera_desktop_core::Session;

pub type Run = fn(&mut Session, &[String]) -> Result<String, String>;

pub struct Verb(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Run,
);

impl Verb {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn args(&self) -> &'static str {
        self.1
    }

    pub fn summary(&self) -> &'static str {
        self.2
    }

    pub fn run(&self, session: &mut Session, args: &[String]) -> Result<String, String> {
        (self.3)(session, args)
    }
}

inventory::collect!(Verb);

pub fn all() -> Vec<&'static Verb> {
    let mut verbs: Vec<_> = inventory::iter::<Verb>.into_iter().collect();
    verbs.sort_by_key(|v| v.name());
    verbs
}

pub fn find(name: &str) -> Option<&'static Verb> {
    inventory::iter::<Verb>
        .into_iter()
        .find(|v| v.name() == name)
}
