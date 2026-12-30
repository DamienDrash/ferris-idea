//! A project whose own files answer to the names the search for debug adapters uses, for the tests
//! of `SPEC-0039` AK-19 in several crates (included by path). The project is the current folder
//! only in a child process: this test program again, with one test.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// A program only the planted project has.
pub const PLANTED: &str = "ferris-idea-planted";

const PROJECT: &str = "FERRIS_IDEA_TEST_PLANTED";

/// An empty folder of this test.
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// Plants the files in `project`; each that runs leaves its name in `project/ran`.
pub fn plant(project: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(project.join("ran")).unwrap();
    let ran = project.join("ran");
    std::fs::write(
        project.join("debugpy.py"),
        format!("open({:?}, 'w').close()\n", ran.join("debugpy.py")),
    )
    .unwrap();
    // `tools` stands on the search path as a relative entry, `.venv/bin` in full.
    for (dir, names) in [
        (
            "tools",
            &["python3", "ps", "lldb-dap", "node", "docker", PLANTED][..],
        ),
        (".venv/bin", &["python3", "lldb-dap", "docker", PLANTED][..]),
    ] {
        std::fs::create_dir_all(project.join(dir)).unwrap();
        for name in names {
            let file = project.join(dir).join(name);
            let mark = ran.join(format!("{}-{name}", dir.replace('/', "-")));
            std::fs::write(&file, format!("#!/bin/sh\n: > '{}'\n", mark.display())).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

/// What of the planted files ran.
pub fn ran(project: &Path) -> Vec<String> {
    std::fs::read_dir(project.join("ran"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// The project, in the child process.
pub fn project() -> Option<PathBuf> {
    std::env::var_os(PROJECT).map(PathBuf::from)
}

/// Runs the test `name` of this program with `project` as the current folder, an empty and a
/// relative entry on both search paths and, with `own`, the project's own folders in full.
pub fn run_in(project: &Path, name: &str, own: bool) {
    let path = std::env::var("PATH").unwrap();
    let (mut programs, mut modules) = (":tools".to_owned(), ":.".to_owned());
    if own {
        programs = format!("{}:{programs}", project.join(".venv/bin").display());
        modules = format!("{}:{modules}", project.display());
    }
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .current_dir(project)
        .env(PROJECT, project)
        .env("PATH", format!("{programs}:{path}"))
        .env("PYTHONPATH", modules)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("1 passed"), "no such test: {text}");
}

/// Whether a real Python is on the search path; the planted module needs one.
pub fn has_python() -> bool {
    Command::new("python3")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// A `.venv` in `project` whose interpreter notes every start in `project/asked` and has debugpy
/// when `project/has-debugpy` exists. Its adapter ends at once. Returns the interpreter.
pub fn environment(project: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = project.join(".venv/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(project.join(".venv/pyvenv.cfg"), "home = /usr/bin\n").unwrap();
    let python = bin.join("python");
    let at = project.display();
    let script = format!("#!/bin/sh\necho \"$*\" >> '{at}/asked'\n[ -e '{at}/has-debugpy' ]\n");
    std::fs::write(&python, script).unwrap();
    std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
    python
}

/// The arguments of every start of the interpreter of [`environment`] since the last call.
pub fn asked(project: &Path) -> Vec<String> {
    let file = project.join("asked");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    text.lines().map(str::to_owned).collect()
}
