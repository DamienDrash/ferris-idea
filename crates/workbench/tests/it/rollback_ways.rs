//! The ways into Rollback: a file's own menu (`SPEC-0109` v4 behaviour 12) and the Commit window's
//! button (`SPEC-0063` v16 behaviours 10 and 27), here and in a project on another computer
//! (`SPEC-0318` v19 behaviour 55).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_core::{LocalHistory, MAX_RECORDED_BYTES};
use ferris_idea_workbench::CommitView;
use ferris_idea_workbench::MenuPlace;
use ferris_idea_workbench::semantics;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::branch_switch::question;
use crate::branch_switch_host::Remote;
use crate::undo_redo::{Bench, done, git, keys, open, text, typed, until, window_of, workspace};

pub(crate) const NAMES: [&str; 3] = ["a.txt", "b.txt", "c.txt"];
pub(crate) const BASE: &str = "base\n";
pub(crate) const MINE: &str = "mine\n";

/// A repository with three files of one commit.
pub(crate) fn project(tag: &str) -> PathBuf {
    let root = workspace(&format!("rollback-{tag}"), &NAMES.map(|n| (n, BASE)));
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "T"],
        &["config", "user.email", "t@example.invalid"],
        &["config", "commit.gpgsign", "false"],
        &["add", "."],
        &["commit", "-q", "-m", "base"],
    ] {
        assert!(git(&root, args), "git {args:?}");
    }
    ferris_idea_core::trust::trust_for_process(&root);
    root
}

pub(crate) fn put(root: &Path, name: &str, text: &str) {
    std::fs::write(root.join(name), text).unwrap();
}

pub(crate) fn disk(root: &Path) -> [String; 3] {
    NAMES.map(|n| std::fs::read_to_string(root.join(n)).unwrap())
}

/// Whether the Local History of `root` holds `text` as a state of `name`, and its label.
fn kept(root: &Path, name: &str, text: &str) -> bool {
    let h = LocalHistory::open(root).unwrap();
    let revisions = h.revisions(name);
    revisions
        .iter()
        .any(|r| h.content(name, r.id).ok().flatten().as_deref() == Some(text.as_bytes()))
        && revisions
            .iter()
            .any(|r| r.label.as_deref() == Some("Before Rollback"))
}

/// The Commit window with every change listed.
pub(crate) fn commit_window(
    bench: &Bench,
    changes: usize,
    cx: &mut VisualTestContext,
) -> Entity<CommitView> {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateCommitToolWindow", window, cx)
    });
    cx.run_until_parked();
    let commit = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
    until(cx, "the changes are listed", |cx| {
        commit.read_with(cx, |c, _| c.selected().len()) == changes
    });
    commit
}

/// Name and middle of the drawn control `id`.
pub(crate) fn drawn(
    cx: &mut VisualTestContext,
    id: &str,
) -> Option<(String, gpui::Point<gpui::Pixels>)> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let node = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = node.visible_bounds?;
        let name = node.name().unwrap_or_default().to_owned();
        Some((name, point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))))
    })
}

pub(crate) fn click(cx: &mut VisualTestContext, id: &str) {
    let (_, at) = drawn(cx, id).unwrap_or_else(|| panic!("no {id}"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

pub(crate) fn asked(cx: &mut VisualTestContext) -> Option<String> {
    drawn(cx, "commit-rollback-confirm").map(|(name, _)| name)
}

/// AK-18: Rollback… of a file's own Git menu, in the editor and in the project tree, takes back that
/// file alone while the Commit window has every changed file ticked, and the ticks of the others stay.
#[gpui::test]
fn a_files_own_menu_leaves_the_ticked_files_alone(cx: &mut TestAppContext) {
    let root = project("menu");
    for name in NAMES {
        put(&root, name, MINE);
    }
    let (bench, cx) = window_of(&root, false, cx);
    let commit = commit_window(&bench, 3, cx);
    let mut left = [MINE; 3];
    for (i, place) in [MenuPlace::Editor, MenuPlace::ProjectTree]
        .into_iter()
        .enumerate()
    {
        let file = root.join(NAMES[i]);
        if place == MenuPlace::Editor {
            open(&bench, cx, &file);
        }
        let chosen = bench.update_in(cx, |b, window, cx| {
            b.open_context_menu(place, Some(file), point(px(300.), px(200.)), cx);
            b.choose_context_item("Git › Rollback…", window, cx)
        });
        assert!(chosen, "the menu has Rollback…");
        cx.run_until_parked();
        let checked = bench.read_with(cx, |b, cx| b.jvm_popup().unwrap().read(cx).checked());
        assert_eq!(checked.len(), 1, "only the menu's file is checked");
        keys(cx, "enter");
        let (title, answer) = question(&bench, cx).expect("the confirmation");
        assert_eq!(title, format!("Roll back the changes of {}?", NAMES[i]));
        assert_eq!(answer, "Rollback 1 file");
        assert_eq!(disk(&root), left, "nothing happens before the answer");
        keys(cx, "enter");
        left[i] = BASE;
        assert_eq!(disk(&root), left, "{} alone is rolled back", NAMES[i]);
        assert!(kept(&root, NAMES[i], MINE));
    }
    commit.update(cx, |c, _| c.refresh());
    assert_eq!(commit.read_with(cx, |c, _| c.selected()), ["c.txt"]);
    done(&root);
}

/// AK-17: the button of the Commit window names the ticked files, and whatever they held on the disk
/// is in the Local History: changed before the project was opened, saved here, changed by another
/// program since. A file with typed text shows the last commit; an unticked one stays.
#[gpui::test]
fn the_commit_window_names_the_files_and_keeps_their_text(cx: &mut TestAppContext) {
    let root = project("commit");
    put(&root, "a.txt", "before\n");
    let (bench, cx) = window_of(&root, false, cx);
    let editor = open(&bench, cx, &root.join("b.txt"));
    editor.update(cx, |e, cx| {
        e.replace_text("saved\n", cx);
        e.run_action("SaveDocument", cx);
    });
    put(&root, "c.txt", "outside\n");
    let commit = commit_window(&bench, 3, cx);
    open(&bench, cx, &root.join("b.txt"));
    typed(cx, "typed ");
    assert!(editor.read_with(cx, |e, _| e.is_modified()));
    let held = ["before\n", "saved\n", "outside\n"];

    click(cx, "commit-tool-rollback");
    assert_eq!(
        asked(cx).as_deref(),
        Some("Roll back 3 files to the last commit? Local changes are lost. a.txt, b.txt, c.txt")
    );
    click(cx, "commit-rollback-cancel");
    assert_eq!((asked(cx), disk(&root)), (None, held.map(String::from)));

    commit.update(cx, |c, cx| c.check_only(&["a.txt", "b.txt"], cx));
    click(cx, "commit-tool-rollback");
    assert!(asked(cx).unwrap().ends_with(" a.txt, b.txt"));
    click(cx, "commit-rollback-ok");
    assert_eq!(asked(cx), None);
    assert_eq!(disk(&root), [BASE, BASE, "outside\n"]);
    assert_eq!(text(&editor, cx), BASE);

    commit.update(cx, |c, cx| {
        c.refresh();
        c.check_only(&["c.txt"], cx)
    });
    click(cx, "commit-tool-rollback");
    click(cx, "commit-rollback-ok");
    assert_eq!(disk(&root), [BASE; 3]);
    for (name, text) in NAMES.into_iter().zip(held) {
        assert!(kept(&root, name, text), "{name}");
    }
    let out = std::process::Command::new("git")
        .args(["status", "--porcelain", "-uall"])
        .current_dir(&root)
        .output()
        .unwrap();
    let listed = String::from_utf8(out.stdout).unwrap();
    assert!(
        !listed.contains("history"),
        "nothing to commit of it: {listed}"
    );
    done(&root);
}

pub(crate) const UNKEPT: &str = "Local History cannot keep the text of these files, so nothing was rolled back. If you go on, it is gone for good: b.txt";

/// AK-19: a text the Local History cannot keep: nothing is rolled back, the question says which file,
/// Cancel leaves everything, and only "Roll Back Anyway" goes on. From the Commit window here and in
/// a project on another computer, whose history is there, and from the menu.
#[gpui::test]
fn a_text_that_cannot_be_kept_is_said_first(cx: &mut TestAppContext) {
    let big = "x".repeat(MAX_RECORDED_BYTES as usize + 1);
    for far in [false, true] {
        let root = project(&format!("unkept-{far}"));
        put(&root, "a.txt", MINE);
        put(&root, "b.txt", &big);
        let changed = [MINE, &big, BASE];
        let (host, bench, cx) = if far {
            let (host, cx) = Remote::open(&root, cx);
            let bench = host.bench.clone();
            (Some(host), bench, cx)
        } else {
            let (bench, cx) = window_of(&root, false, cx);
            (None, bench, cx)
        };
        commit_window(&bench, 2, cx);
        for go in [false, true] {
            click(cx, "commit-tool-rollback");
            assert!(asked(cx).unwrap().ends_with(" a.txt, b.txt"));
            click(cx, "commit-rollback-ok");
            until(cx, "the program says what it cannot keep", |cx| {
                asked(cx).as_deref() == Some(UNKEPT)
            });
            assert!(disk(&root) == changed, "nothing was rolled back");
            assert_eq!(
                drawn(cx, "commit-rollback-ok").unwrap().0,
                "Roll Back Anyway"
            );
            click(
                cx,
                if go {
                    "commit-rollback-ok"
                } else {
                    "commit-rollback-cancel"
                },
            );
            assert_eq!(asked(cx), None);
            if !go {
                assert!(disk(&root) == changed);
            }
        }
        until(cx, "both are rolled back", |_| disk(&root) == [BASE; 3]);
        assert!(kept(&root, "a.txt", MINE), "far: {far}");

        if let Some(host) = host {
            host.done();
            continue;
        }
        // The menu, by keys: Cancel is the answer Return gives.
        put(&root, "b.txt", &big);
        open(&bench, cx, &root.join("b.txt"));
        for go in [false, true] {
            bench.update_in(cx, |b, window, cx| {
                b.menu_action("ChangesView.Revert", window, cx)
            });
            cx.run_until_parked();
            keys(cx, "enter enter");
            assert_eq!(
                question(&bench, cx),
                Some((UNKEPT.to_owned(), "Cancel".to_owned()))
            );
            assert!(disk(&root) == [BASE, &big, BASE]);
            keys(cx, if go { "down enter" } else { "enter" });
            assert_eq!(question(&bench, cx), None);
            assert!((disk(&root) == [BASE; 3]) == go);
        }
        done(&root);
    }
}
