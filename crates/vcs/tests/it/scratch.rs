//! Scratch repositories that never see the user's own Git configuration (`SPEC-0389`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const INSIDE: &str = "FERRIS_IDEA_SCRATCH_TEST";

/// This test program again, for the one test `module::name`, with an empty home folder and
/// without system-wide Git settings: `git` and `gix` read both from the environment, which a
/// test must not change for the others in its process.
pub fn again(module: &str, name: &str) -> (Command, PathBuf) {
    let module = module.split_once("::").map_or(module, |(_, m)| m);
    let home = std::env::temp_dir().join(format!("ferris-idea-home-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args([&format!("{module}::{name}"), "--exact", "--nocapture"])
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("GIT_CONFIG_GLOBAL", home.join("none"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(INSIDE, &home)
        .stdin(Stdio::null());
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(name);
    }
    (cmd, home)
}

/// Runs `body` with a fresh repository in such a process.
pub fn isolated(module: &str, name: &str, body: impl FnOnce(&Path)) {
    if let Some(home) = std::env::var_os(INSIDE) {
        let dir = Path::new(&home).canonicalize().unwrap().join("repo");
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        git(&dir, &["config", "user.name", "Test Author"]);
        git(&dir, &["config", "user.email", "test@example.invalid"]);
        body(&dir);
        return;
    }
    let (mut cmd, home) = again(module, name);
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success() && text.contains("1 passed"),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(home);
}

/// The output of `git`, byte for byte.
pub fn git_bytes(dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {err}");
    out.stdout
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    String::from_utf8(git_bytes(dir, args)).unwrap()
}

pub fn write(dir: &Path, file: &str, text: impl AsRef<[u8]>) {
    let file = dir.join(file);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

pub fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}
