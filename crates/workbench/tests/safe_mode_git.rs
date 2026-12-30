//! `SPEC-0278` AK-11: a window on an untrusted project starts no program its repository names:
//! not on opening, for the file colours, the gutter, a difference, annotations, the log, the
//! branches or the commit window, and rolling back is refused with the way to trust it. A test
//! binary of its own, because safe mode is switched on for the whole process.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository whose configuration names a program wherever reading may start one; each leaves
/// its name in `ran`.
fn scratch(cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-window-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["project", "settings", "ran"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    git(&root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, &["add", "a.txt"]);
    git(&root, &["commit", "-q", "-m", "first"]);
    for (key, what) in [
        ("filter.mark.clean", "clean"),
        ("filter.mark.smudge", "smudge"),
        ("diff.mark.textconv", "textconv"),
        ("diff.external", "diff-external"),
        ("core.fsmonitor", "fsmonitor"),
        ("core.pager", "pager"),
        ("core.sshCommand", "ssh"),
        ("gpg.program", "gpg"),
    ] {
        let file = dir.join(what);
        let mark = dir.join("ran").join(what);
        let text = format!("#!/bin/sh\n: > '{}'\ncat\n", mark.display());
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        git(&root, &["config", key, &file.display().to_string()]);
    }
    git(&root, &["config", "log.showSignature", "true"]);
    std::fs::create_dir_all(root.join(".git/info")).unwrap();
    std::fs::write(
        root.join(".git/info/attributes"),
        "* filter=mark diff=mark\n",
    )
    .unwrap();
    // The same size at another time: only the content tells whether the file changed.
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    for e in std::fs::read_dir(dir.join("ran")).unwrap().flatten() {
        std::fs::remove_file(e.path()).unwrap();
    }
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    dir
}

/// Lets the window work, then adds what ran under `step`.
fn settle(step: &str, dir: &Path, seen: &mut Vec<String>, cx: &mut VisualTestContext) {
    for _ in 0..30 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    for e in std::fs::read_dir(dir.join("ran")).unwrap().flatten() {
        seen.push(format!("{step}: {}", e.file_name().to_string_lossy()));
        let _ = std::fs::remove_file(e.path());
    }
}

/// Every step of the window that reads the repository, and what each started.
fn steps(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> (Vec<String>, String) {
    let mut seen = Vec::new();
    let file = dir.join("project/a.txt");
    settle("opening", dir, &mut seen, cx);
    bench.update_in(cx, |b, w, cx| b.open_at(&file, None, None, w, cx));
    settle("editor and gutter", dir, &mut seen, cx);
    bench.update(cx, |b, cx| b.annotate(cx));
    settle("annotate", dir, &mut seen, cx);
    bench.update_in(cx, |b, w, cx| b.show_diff("a.txt", w, cx));
    settle("difference", dir, &mut seen, cx);
    bench.update_in(cx, |b, w, cx| b.toggle_git_log(w, cx));
    settle("log", dir, &mut seen, cx);
    bench.update_in(cx, |b, w, cx| b.show_history(w, cx));
    settle("history", dir, &mut seen, cx);
    bench.update_in(cx, |b, w, cx| b.open_branches(w, cx));
    settle("branches", dir, &mut seen, cx);
    bench.update_in(cx, |b, w, cx| b.open_push(w, cx));
    settle("push dialog", dir, &mut seen, cx);
    bench.update(cx, |b, cx| {
        b.rollback_files(&["a.txt".to_owned()], &[], cx);
    });
    settle("rollback", dir, &mut seen, cx);
    let note = bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned());
    bench.update(cx, |b, _| b.refresh_branch());
    settle("branch widget", dir, &mut seen, cx);
    (seen, note)
}

#[gpui::test]
fn a_window_in_safe_mode_starts_no_program_the_repository_names(cx: &mut TestAppContext) {
    ferris_idea_core::trust::enforce();
    cx.executor().allow_parking();
    let dir = scratch(cx);
    let root = dir.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let vcx = VisualTestContext::from_window(window.into(), cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    assert!(bench.read_with(vcx, |b, _| b.safe_mode()));
    let (seen, note) = steps(&bench, &dir, vcx);
    assert!(
        seen.is_empty(),
        "started in safe mode:\n{}",
        seen.join("\n")
    );
    assert!(note.contains("Safe mode:"), "{note}");
    // SPEC-0278 AK-17: the window's own words, with the button that only asks.
    let answer = bench.read_with(vcx, |b, _| b.status_answer()).unwrap();
    assert!(
        answer.text.starts_with("Not done: this project"),
        "{answer:?}"
    );
    assert_eq!(answer.button.unwrap().action, "TrustProject");
    let text = std::fs::read_to_string(dir.join("project/a.txt")).unwrap();
    assert_eq!(text, "two\n");

    // Trusted, the same steps use the filters as before.
    ferris_idea_core::trust::trust_for_process(&dir.join("project"));
    bench.update(vcx, |b, cx| b.refresh_trust(cx));
    let (seen, note) = steps(&bench, &dir, vcx);
    assert!(seen.iter().any(|s| s.ends_with(": clean")), "{seen:?}");
    assert!(!note.contains("Safe mode:"), "{note}");
    let _ = std::fs::remove_dir_all(&dir);
}
