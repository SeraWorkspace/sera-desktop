use std::fmt;

use serde::Serialize;

use sera_desktop_core::{shape::ShapeError, SourceError};

#[derive(Debug, Serialize)]
pub struct Fault(String);

impl Fault {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fault {}

impl From<SourceError> for Fault {
    fn from(error: SourceError) -> Self {
        Self(error.to_string())
    }
}

impl From<std::io::Error> for Fault {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<ShapeError> for Fault {
    fn from(error: ShapeError) -> Self {
        Self(error.to_string())
    }
}
