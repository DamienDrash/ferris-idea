//! The overview of all projects and tasks (`SPEC-0392`) in real windows. It lists the agents of the
//! whole process, so these tests have a process of their own and take turns in it.

#![cfg(target_os = "macos")]

mod choice;
mod tab;
mod waiting;
mod window;
