//! Operating Ferris IDEA for an organisation (SPEC-0386, ADR-0045): the configuration of the
//! self-host binary with its secure defaults (stage 1), the rules both stages share — the
//! organisation's settings, AI per organisation, compute budgets, idling after real activity, the
//! full export and the notice of removals — and the provider control plane of stage 2 over a VM
//! driver.
//!
//! `ferris-idea-serve` reads its self-host configuration through [`selfhost::load`]; everything
//! here is plain logic with tests, so the serve and identity crates call it rather than repeat it.

pub mod activity;
pub mod ai_use;
mod beneath;
pub mod budget;
pub mod control_plane;
pub mod deprecation;
pub mod export;
pub mod last_start;
pub mod month;
pub mod org;
pub mod policy;
pub mod running;
pub mod selfhost;
pub mod start_checks;
pub mod usage;
pub mod workspace;
