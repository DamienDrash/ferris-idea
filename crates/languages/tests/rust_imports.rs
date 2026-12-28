//! `SPEC-0075` v9 behaviour 9, AK-12 to AK-14: Optimize Imports in Rust with the real
//! rust-analyzer, with one that fails, and in a project that is not trusted. A test binary of its
//! own: the servers here are started for one question, not kept in the pool.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ferris_idea_languages::format::{organize_imports_beside, organize_imports_in};

fn project(tag: &str, source: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("ferris-idea-uses-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    let manifest = "[package]\nname = \"uses\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
    let root = root.canonicalize().unwrap();
    let file = root.join("src/lib.rs");
    std::fs::write(&file, source).unwrap();
    (root, file)
}

/// rust-analyzer answers, not only the rustup proxy without the component.
fn available() -> bool {
    let found = Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(
        found || ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
        "required tool missing: rust-analyzer"
    );
    found
}

/// SPEC-0075/AK-12: the library build calls all of these unused. What only the tests need stays,
/// the trait whose name they never write too; the rest goes, and the tests still compile.
#[tokio::test]
async fn what_only_tests_need_stays() {
    if !available() {
        eprintln!("skipped: rust-analyzer not installed");
        return;
    }
    let source = "use std::time::Duration;
use std::rc::Rc;
use std::fmt::Write;
use std::cell::{self, Cell};
mod below;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t() {
        let mut s = String::new();
        s.write_str(\"x\").unwrap();
        assert!(Duration::ZERO.is_zero());
    }
}
";
    let (root, file) = project("tests", source);
    let below = root.join("src/below.rs");
    std::fs::write(&below, "").unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    let wait = Duration::from_secs(90);
    // Another open file, not saved, that begins to need one of them.
    let typed = vec![(below, "fn f(_: super::Rc<u8>) {}\n".to_owned())];
    let (done, line) = organize_imports_beside(typed, &root, &file, source, wait)
        .await
        .unwrap();
    assert!(done.text.contains("use std::rc::Rc;\n"), "{line}");

    let (done, line) = organize_imports_in(&root, &file, source, wait)
        .await
        .unwrap();
    assert_eq!(done.removed, ["Rc", "cell", "Cell"], "{line}");
    assert!(
        done.text
            .starts_with("use std::fmt::Write;\nuse std::time::Duration;\nmod below;\n"),
        "{}",
        done.text
    );
    assert_eq!(done.left.len(), 2, "{line}");
    assert!(
        line.contains("Write (") && line.contains("Duration ("),
        "{line}"
    );
    std::fs::write(&file, &done.text).unwrap();
    let test = Command::new("cargo")
        .args(["check", "--tests", "--offline"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
}

const UNSORTED: &str = "use std::path::Path;\nuse std::fmt::Debug;\n";
const SORTED: &str = "use std::fmt::Debug;\nuse std::path::Path;\n";

/// The part of the tests below that runs in a process with another `PATH`.
#[tokio::test]
#[ignore = "started by the tests below with a rust-analyzer of their own"]
async fn sorts_with_the_server_on_the_path() {
    let root = PathBuf::from(std::env::var_os("USES_ROOT").unwrap());
    ferris_idea_core::trust::enforce();
    if std::env::var_os("USES_TRUSTED").is_some() {
        ferris_idea_core::trust::trust_for_process(&root);
    }
    let wait = Duration::from_secs(3);
    let (done, line) = organize_imports_in(&root, &root.join("src/lib.rs"), UNSORTED, wait)
        .await
        .unwrap();
    assert_eq!(done.text, SORTED);
    assert!(done.removed.is_empty());
    println!("{line}");
}

/// Runs the part above beside a `rust-analyzer` that is the shell `script`; what it printed and
/// whether the script was started.
#[cfg(unix)]
fn with_server(tag: &str, script: &str, trusted: bool) -> (String, bool) {
    use std::os::unix::fs::PermissionsExt;
    let (root, _) = project(tag, UNSORTED);
    let bin =
        std::env::temp_dir().join(format!("ferris-idea-uses-bin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&bin);
    std::fs::create_dir_all(&bin).unwrap();
    let started = bin.join("started");
    let server = bin.join("rust-analyzer");
    let script = format!("#!/bin/sh\n: > '{}'\n{script}\n", started.display());
    std::fs::write(&server, script).unwrap();
    std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::join_paths([Path::new(&bin), Path::new("/bin"), Path::new("/usr/bin")]);
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "--ignored",
            "--nocapture",
            "sorts_with_the_server_on_the_path",
        ])
        .env("PATH", path.unwrap())
        .env("USES_ROOT", &root);
    if trusted {
        command.env("USES_TRUSTED", "1");
    }
    let out = command.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}\n{errors}");
    let ran = started.exists();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&bin);
    (text, ran)
}

/// SPEC-0075/AK-14: a rust-analyzer that ends at once or never answers costs the removal, not the
/// sorting, and the answer says so.
#[cfg(unix)]
#[test]
fn a_server_that_fails_or_hangs_leaves_the_sorting() {
    for (tag, script) in [("exits", "exit 1"), ("hangs", "exec sleep 30")] {
        let (said, started) = with_server(tag, script, true);
        assert!(started, "{tag}: {said}");
        assert!(
            said.contains("Imports sorted; unused imports not checked: "),
            "{tag}: {said}"
        );
    }
}

/// SPEC-0075/AK-14: nothing starts in a project that is not trusted.
#[cfg(unix)]
#[test]
fn an_untrusted_project_starts_no_server() {
    let (said, started) = with_server("untrusted", "exit 1", false);
    assert!(!started, "{said}");
    assert!(said.contains("trust the project"), "{said}");
}
