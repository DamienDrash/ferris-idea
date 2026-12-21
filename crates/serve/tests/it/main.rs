//! The integration tests of `ferris-idea-serve` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod capabilities_stdio;
mod every_host;
mod help_cli;
mod operations_cli;
mod relay_serve;
mod room_stdio;
mod workspaces_cli;
mod wss_serve;
