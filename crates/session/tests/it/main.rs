//! The integration tests of `ferris-idea-session` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod between_edits;
mod registry_parity;
mod room;
mod room_comments;
mod room_files;
mod room_latency;
mod session;
mod ui_family;
mod window_room;
mod workspaces;
