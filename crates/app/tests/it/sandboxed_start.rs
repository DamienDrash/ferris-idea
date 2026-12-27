//! The program in a sandbox that may not read the folder it lies in, as the agent host starts the
//! Claude Agent's adapter (SPEC-0347, SPEC-0368 behaviour 14).

use std::process::{Command, Stdio};

/// Hand test 2026-12-23: macOS answers no main bundle there, the program panicked before its first
/// line, and every Claude Agent ended with exit code 101. It now reaches the command itself, which
/// says what is missing.
#[test]
fn the_adapter_starts_where_the_program_may_not_read_its_own_folder() {
    let program = std::fs::canonicalize(env!("CARGO_BIN_EXE_ferris-idea")).unwrap();
    let folder = program.parent().unwrap();
    let profile = format!(
        "(version 1)(allow default)(deny file-read-data (subpath {folder:?}))(allow file-read* (literal {program:?}))"
    );
    let home = std::env::temp_dir().join(format!("fi-sandboxed-start-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let out = Command::new("/usr/bin/sandbox-exec")
        .arg("-p")
        .arg(profile)
        .arg(&program)
        .arg("claude-acp")
        .env("HOME", &home)
        .env("FERRIS_IDEA_NO_TAKEOVER", "1")
        .current_dir(&home)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("--program is missing"), "{said}");
    assert_eq!(out.status.code(), Some(1), "{said}");
}
