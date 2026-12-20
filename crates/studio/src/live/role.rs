use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Viewer,
    Editor,
}

impl Role {
    pub fn title(self) -> &'static str {
        match self {
            Role::Viewer => "read-only",
            Role::Editor => "can edit",
        }
    }
}

pub struct Grant(pub &'static str, pub Role);

inventory::collect!(Grant);

impl Grant {
    pub fn find(endpoint: &str) -> Option<&'static Grant> {
        inventory::iter::<Grant>
            .into_iter()
            .find(|g| g.0 == endpoint)
    }

    pub fn role(&self) -> Role {
        self.1
    }
}
