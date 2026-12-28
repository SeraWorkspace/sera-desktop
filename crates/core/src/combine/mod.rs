mod append;
mod join;

pub use append::{append, files, folder, SOURCE};
pub(crate) use join::key;
pub use join::{assemble, join, Diagnosis, Join, Keys, Matches, Pair, Pairing};
