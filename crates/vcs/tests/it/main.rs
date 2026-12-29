//! The integration tests of `ferris-idea-vcs` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod branch_ops;
mod commit_window;
mod conflicts;
mod discard;
mod git;
mod hooks;
mod index_times;
mod journal;
mod journaled;
mod log_actions;
mod log_order;
mod merge3;
mod named_work_tree;
mod ops;
mod own_ssh_hosts;
mod remote;
mod safe_mode;
mod scratch;
mod smart;
mod stage;
mod undo;
mod workspace;
