//! Web preview, the helper (`ADR-0048`, `SPEC-0395`, `SPEC-0396`): the process that holds the system's web engine. The IDE
//! starts it in the system's sandbox without a network and without the user's files and speaks with it over its
//! standard input and output. It is the only program of Ferris IDEA that runs foreign pages, and the only one besides
//! `app` with `unsafe` code on macOS, in the files `crates/win-acl/tests/no_unsafe_elsewhere.rs` lists.

#[cfg(target_os = "macos")]
mod changed;
#[cfg(target_os = "macos")]
mod macos;

fn main() {
    // Started by a person it would wait for messages that never come.
    if std::env::args().nth(1).as_deref() != Some("--from-ide") {
        eprintln!("ferris-idea-web-preview-helper: started by Ferris IDEA only");
        std::process::exit(2);
    }
    #[cfg(target_os = "macos")]
    macos::run();
    #[cfg(not(target_os = "macos"))]
    std::process::exit(3);
}
