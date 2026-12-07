mod artists;
pub(crate) use artists::option_participants;
mod diff;
mod fingerprint;
mod types;
mod validate;

pub(crate) use diff::*;
pub use fingerprint::*;
pub use types::*;
pub use validate::*;

#[cfg(test)]
#[path = "core/role_tests.rs"]
mod role_tests;
