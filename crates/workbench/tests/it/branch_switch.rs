//! `SPEC-0068` v13 behaviours 34, 35 and `SPEC-0231` v4 behaviour 1 (AK-21, 22, AK-8, 9), in windows of the
//! test harness: switching branches from the popup and from the Git log goes one way. With a clash
//! HEAD, disk and branches stay as they are and the question has Cancel selected.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_workbench::{GitLogEvent, semantics};
use gpui::{Keystroke, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::restore_offer::settle;
use crate::undo_redo::{Bench, Editor, done, git, keys, open, status, text, typed, until};
use crate::undo_redo::{window_of, workspace};

pub(crate) const QUESTION: &str =
    "Not switched: Discount.java has changes here and another version on 'other'";

/// `Discount.java` on `main`.
const BASE: &str = "main\n\nend\n";
/// The changed `Discount.java`: a merge brings its first line onto the other branch.
const MINE: &str = "new main\n\nend\n";

/// `main` and `other` (here also as `origin/remote`) with different last lines in `Discount.java`;
/// `notes.txt` is the same on both. `None` without Git.
pub(crate) fn project(tag: &str) -> Option<PathBuf> {
    let files = [("Discount.java", BASE), ("notes.txt", "notes\n")];
    let root = workspace(&format!("switch-{tag}"), &files);
    if !git(&root, &["init", "-q", "-b", "main"]) {
        eprintln!("skipped: no git");
        return None;
    }
    let run = |args: &[&str]| assert!(git(&root, args), "git {args:?}");
    run(&["config", "user.name", "T"]);
    run(&["config", "user.email", "t@example.invalid"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "core.autocrlf", "false"]);
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "base"]);
    run(&["checkout", "-q", "-b", "other"]);
    std::fs::write(root.join("Discount.java"), "main\n\nend other\n").unwrap();
    run(&["commit", "-q", "-am", "other"]);
    run(&["update-ref", "refs/remotes/origin/remote", "other"]);
    run(&["checkout", "-q", "main"]);
    Some(root)
}

pub(crate) fn head(root: &Path) -> String {
    let head = std::fs::read_to_string(root.join(".git/HEAD")).unwrap();
    head.trim().trim_start_matches("ref: refs/heads/").into()
}

pub(crate) fn disk(root: &Path) -> String {
    std::fs::read_to_string(root.join("Discount.java")).unwrap()
}

/// Chooses `branch` with the keyboard in the branch popup, or in the Git log.
pub(crate) fn choose(bench: &Bench, cx: &mut VisualTestContext, branch: &str, log: bool) {
    if log {
        if bench.read_with(cx, |b, _| b.git_log().is_none()) {
            bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
        }
        let log = bench.read_with(cx, |b, _| b.git_log()).unwrap();
        log.update(cx, |_, cx| {
            cx.emit(GitLogEvent::CheckoutBranch(branch.into()))
        });
    } else {
        bench.update_in(cx, |b, window, cx| b.open_branches(window, cx));
        cx.run_until_parked();
        typed(cx, branch);
        keys(cx, "enter");
    }
    cx.run_until_parked();
}

/// The question's title and the selected answer.
pub(crate) fn question(bench: &Bench, cx: &mut VisualTestContext) -> Option<(String, String)> {
    bench.read_with(cx, |b, cx| {
        let popup = b.jvm_popup()?;
        let v = popup.read(cx);
        assert!(v.is_question(), "SPEC-0061 AK-54: drawn as text");
        Some((v.title().into(), v.items()[v.selected()].clone()))
    })
}

/// Clicks answer `i` where it is drawn.
pub(crate) fn click_answer(cx: &mut VisualTestContext, i: usize) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let at = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let id = format!("choice-row-{i}");
        let row = tree.iter().find(|n| n.test_id() == Some(&id));
        let r = row
            .and_then(|n| n.visible_bounds)
            .expect("the answer is drawn");
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))
    });
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_clash_changes_nothing_and_asks(cx: &mut TestAppContext) {
    for (in_process, log) in [(false, false), (false, true), (true, false), (true, true)] {
        let Some(root) = project(&format!("clash-{in_process}-{log}")) else {
            return;
        };
        let (bench, cx) = window_of(&root, in_process, cx);
        std::fs::write(root.join("Discount.java"), MINE).unwrap();
        let same = || {
            assert_eq!(head(&root), "main");
            assert_eq!(disk(&root), MINE);
        };
        let asked = Some((QUESTION.to_owned(), "Cancel".to_owned()));
        // Return, Escape and a click on Cancel.
        for answer in ["enter", "escape", "click"] {
            choose(&bench, cx, "other", log);
            assert_eq!(question(&bench, cx), asked, "{in_process} {log}");
            same();
            match answer {
                "click" => click_answer(cx, 2),
                key => keys(cx, key),
            }
            assert_eq!(question(&bench, cx), None);
            assert_eq!(status(&bench, cx), QUESTION);
            same();
        }
        drop(bench);
        done(&root);
    }
}

#[gpui::test]
fn a_refused_remote_branch_leaves_no_local_branch(cx: &mut TestAppContext) {
    let Some(root) = project("remote") else {
        return;
    };
    let (bench, cx) = window_of(&root, true, cx);
    std::fs::write(root.join("Discount.java"), MINE).unwrap();
    choose(&bench, cx, "origin/remote", false);
    let (title, _) = question(&bench, cx).expect("the question");
    assert!(title.ends_with("another version on 'remote'"), "{title}");
    let local = ["rev-parse", "-q", "--verify", "refs/heads/remote"];
    assert!(!git(&root, &local));
    assert_eq!(head(&root), "main");
    done(&root);
}

#[gpui::test]
fn changes_put_aside_come_back_on_the_other_branch(cx: &mut TestAppContext) {
    for (by_keys, log) in [(true, false), (false, true)] {
        let Some(root) = project(&format!("aside-{by_keys}")) else {
            return;
        };
        let (bench, cx) = window_of(&root, true, cx);
        let editor = open(&bench, cx, &root.join("Discount.java"));
        std::fs::write(root.join("Discount.java"), MINE).unwrap();
        choose(&bench, cx, "other", log);
        match by_keys {
            true => keys(cx, "up enter"),
            false => click_answer(cx, 1),
        }
        until(cx, "the changes are back", |cx| {
            status(&bench, cx).contains("done")
        });
        assert!(status(&bench, cx).contains("restored"));
        assert_eq!(head(&root), "other");
        assert_eq!(disk(&root), "new main\n\nend other\n");
        until(cx, "the editor shows it", |cx| {
            text(&editor, cx) == "new main\n\nend other\n"
        });
        drop((editor, bench));
        done(&root);
    }
}

/// Types `new ` at the start of `file` without saving.
pub(crate) fn change(bench: &Bench, cx: &mut VisualTestContext, file: &Path) -> Editor {
    let editor = open(bench, cx, file);
    editor.update(cx, |e, cx| e.select_range(0..0, cx));
    typed(cx, "new ");
    editor
}

/// Nothing happened: branch, disk and the text of `editor`, still unsaved, are as before.
pub(crate) fn untouched(root: &Path, editor: &Editor, cx: &mut VisualTestContext) {
    assert_eq!((head(root), disk(root)), ("main".into(), BASE.into()));
    assert_eq!(text(editor, cx), MINE);
    assert!(editor.read_with(cx, |e, _| e.is_modified()));
}

#[gpui::test]
fn a_clash_with_unsaved_text_changes_nothing_and_asks(cx: &mut TestAppContext) {
    for (in_process, log) in [(false, false), (false, true), (true, false), (true, true)] {
        let Some(root) = project(&format!("unsaved-{in_process}-{log}")) else {
            return;
        };
        let (bench, cx) = window_of(&root, in_process, cx);
        let editor = change(&bench, cx, &root.join("Discount.java"));
        let asked = Some((QUESTION.to_owned(), "Cancel".to_owned()));
        for answer in ["enter", "escape", "click"] {
            choose(&bench, cx, "other", log);
            assert_eq!(question(&bench, cx), asked, "{in_process} {log}");
            untouched(&root, &editor, cx);
            match answer {
                "click" => click_answer(cx, 2),
                key => keys(cx, key),
            }
            assert_eq!(question(&bench, cx), None);
            untouched(&root, &editor, cx);
        }
        // Show both versions only shows, with the text that is not saved.
        for by_keys in [false, true] {
            choose(&bench, cx, "other", log);
            match by_keys {
                true => keys(cx, "up up enter"),
                false => click_answer(cx, 0),
            }
            let diff = bench.read_with(cx, |b, _| b.diff_view()).expect("shown");
            let title = diff.read_with(cx, |d, _| d.title().to_owned());
            assert_eq!(title, "Discount.java (other)");
            untouched(&root, &editor, cx);
            keys(cx, "escape");
            assert!(bench.read_with(cx, |b, _| b.diff_view().is_none()));
        }
        drop((editor, bench));
        done(&root);
    }
}

#[gpui::test]
fn unsaved_text_of_another_file_comes_along_and_is_named(cx: &mut TestAppContext) {
    for (in_process, log) in [(false, true), (true, false)] {
        let Some(root) = project(&format!("along-{log}")) else {
            return;
        };
        let (bench, cx) = window_of(&root, in_process, cx);
        let editor = change(&bench, cx, &root.join("notes.txt"));
        choose(&bench, cx, "other", log);
        assert_eq!(question(&bench, cx), None);
        assert_eq!(
            status(&bench, cx),
            "Checked out other; unsaved text came along: notes.txt"
        );
        assert_eq!(head(&root), "other");
        assert_eq!(disk(&root), "main\n\nend other\n");
        assert_eq!(text(&editor, cx), "new notes\n");
        assert!(editor.read_with(cx, |e, _| e.is_modified()));
        let saved = std::fs::read_to_string(root.join("notes.txt")).unwrap();
        assert_eq!(saved, "notes\n", "nothing was saved on the way");
        drop((editor, bench));
        done(&root);
    }
}

/// The last key was typed while the session was busy: it counts as unsaved. While the session stays
/// busy nothing can be saved, so nothing is switched; afterwards the same answer does it.
#[gpui::test]
fn a_busy_session_hides_no_text(cx: &mut TestAppContext) {
    let Some(root) = project("busy") else {
        return;
    };
    let (bench, cx) = window_of(&root, true, cx);
    let editor = open(&bench, cx, &root.join("Discount.java"));
    editor.update(cx, |e, cx| e.select_range(0..0, cx));
    settle(cx);
    let live =
        ferris_idea_remote::live::find("local://", &root.display().to_string()).expect("live");
    let busy = |ms: u64| {
        let (live, (tx, rx)) = (live.clone(), std::sync::mpsc::channel());
        let held = std::thread::spawn(move || {
            live.with(|_| {
                tx.send(()).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(ms));
            })
        });
        rx.recv().unwrap();
        held
    };
    let held = busy(300);
    cx.simulate_input("new ");
    choose(&bench, cx, "other", true);
    held.join().unwrap();
    assert!(question(&bench, cx).is_some(), "{}", status(&bench, cx));
    untouched(&root, &editor, cx);
    keys(cx, "up");
    let held = busy(8000);
    let enter = Keystroke::parse("enter").unwrap();
    cx.update(|window, cx| window.dispatch_keystroke(enter, cx));
    let said = bench.read_with(cx, |b, _| b.status_note().map(str::to_owned));
    assert_eq!(
        said.as_deref(),
        Some("Not switched: Discount.java could not be saved")
    );
    untouched(&root, &editor, cx);
    held.join().unwrap();
    settle(cx);
    choose(&bench, cx, "other", true);
    keys(cx, "up enter");
    until(cx, "the changes are back", |cx| {
        status(&bench, cx).contains("done")
    });
    let said = status(&bench, cx);
    assert!(said.contains("saved first: Discount.java"), "{said}");
    assert!(said.contains("restored"), "{said}");
    assert_eq!(head(&root), "other");
    assert_eq!(disk(&root), "new main\n\nend other\n");
    until(cx, "the editor shows it", |cx| {
        text(&editor, cx) == "new main\n\nend other\n"
    });
    done(&root);
}

/// The text is typed in another window of the same project, which saves it when asked to.
#[gpui::test]
fn unsaved_text_of_another_window_counts(cx: &mut TestAppContext) {
    let Some(root) = project("windows") else {
        return;
    };
    let mut outer = cx.clone();
    let (first, cx1) = window_of(&root, false, cx);
    let (second, cx2) = window_of(&root, false, &mut outer);
    let editor = change(&second, cx2, &root.join("Discount.java"));
    choose(&first, cx1, "other", false);
    assert!(question(&first, cx1).is_some(), "{}", status(&first, cx1));
    untouched(&root, &editor, cx2);
    keys(cx1, "up enter");
    until(cx1, "the changes are back", |cx| {
        status(&first, cx).contains("done")
    });
    assert!(status(&first, cx1).contains("saved first: Discount.java"));
    assert_eq!(head(&root), "other");
    assert_eq!(disk(&root), "new main\n\nend other\n");
    done(&root);
}
