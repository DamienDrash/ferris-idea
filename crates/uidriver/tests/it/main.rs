//! The integration tests of `ferris-idea-uidriver` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod common;

mod engine;
mod missing_focus;
mod new_window_room;
mod scans;
mod source_reading_tests;
mod standing;
mod uisec;
