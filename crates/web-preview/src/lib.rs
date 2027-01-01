//! Web preview, the IDE's side (`SPEC-0395`, `SPEC-0396`): it starts the helper that holds the system's web engine, shows its
//! pictures and answers what a page asks for. The helper has no network and no files (`ADR-0048`); everything it
//! says is foreign input. This crate has no engine and no interface code.

#[cfg(feature = "ide")]
pub mod files;
#[cfg(feature = "ide")]
pub mod hosts;
#[cfg(feature = "ide")]
mod live;
#[cfg(feature = "ide")]
pub mod picture;
pub mod rules;
#[cfg(feature = "ide")]
pub mod server;
#[cfg(feature = "ide")]
pub mod session;
#[cfg(feature = "ide")]
pub mod sizes;
pub mod wire;
