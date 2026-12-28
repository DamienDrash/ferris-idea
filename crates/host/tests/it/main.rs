//! The integration tests of `ferris-idea-host` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.
//!
//! `trust.rs`, `lsp.rs` stay programs of their own: safe mode (`trust::enforce`) and the language
//! server pool hold for the whole process, and the other tests here run with neither.

#[cfg(unix)]
mod agent_way;
mod branch_switch;
mod device_mcp;
mod device_runs;
mod git_ops;
mod host;
mod mirror;
#[cfg(unix)]
mod room_debug;
mod room_share;
#[cfg(unix)]
mod search_beneath;
mod workspace;
