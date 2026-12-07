//! Validation and planning for the portable bulk-import input contract.
mod schema;
mod validation;

pub(crate) use schema::*;
pub(crate) use validation::*;

mod planning;
#[cfg(test)]
mod tests;
pub(crate) use planning::*;
mod reconcile;
pub(crate) use reconcile::*;
mod identity;
pub(crate) use identity::*;
mod state;
pub(crate) use state::*;
mod aliases;
pub(crate) use aliases::*;
mod preview;
#[cfg(test)]
#[path = "state_tests.rs"]
mod state_tests;
pub(crate) use preview::*;
mod apply;
pub(crate) use apply::*;

#[cfg(test)]
mod apply_tests;
#[cfg(test)]
mod v2_tests;
