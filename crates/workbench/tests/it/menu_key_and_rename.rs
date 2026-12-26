//! What has the keyboard focus after a rename in the project tree, the context menu key, and the
//! shown Commit window beside the open editors, in windows of the test harness (`SPEC-0275` v27
//! AK-51 and AK-52, `SPEC-0063` v13 AK-14).

#![cfg(target_os = "macos")]

use std::path::Path;
use std::process::Command;

use ferris_idea_workbench::MenuPlace;
use gpui::{TestAppContext, VisualTestContext};

use crate::undo_redo::{Bench, done, keys, open, text, typed, until, window_of, workspace};

/// The selected rows of the project tree.
fn selected(bench: &Bench, cx: &mut VisualTestContext) -> Vec<String> {
    let state = bench.read_with(cx, |b, _| b.project_tree_state());
    state["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["selected"] == true)
        .filter_map(|r| r["path"].as_str().map(str::to_owned))
        .collect()
}

/// Selects the tree's row of `path`, once it is listed, and gives the tree the keyboard.
fn select(bench: &Bench, cx: &mut VisualTestContext, path: &str) {
    until(cx, "the tree lists the file", |cx| {
        bench.update(cx, |b, cx| {
            let at = b.project_root().join(path);
            b.project_tree_call(&serde_json::json!({"action": "select", "path": at}), cx)
                .is_ok()
        })
    });
    bench.update_in(cx, |b, window, cx| b.focus_tree(window, cx));
    cx.run_until_parked();
}

fn place(bench: &Bench, cx: &mut VisualTestContext) -> Option<MenuPlace> {
    bench
        .read_with(cx, |b, _| b.context_menu_items())
        .map(|(place, _)| place)
}

fn action(bench: &Bench, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_rename_in_the_tree_stays_in_the_tree(cx: &mut TestAppContext) {
    for in_process in [false, true] {
        let root = workspace(
            &format!("tree-rename-{in_process}"),
            &[("a.txt", "one\n"), ("b.txt", "two\n"), ("c.txt", "three\n")],
        );
        let (bench, cx) = window_of(&root, in_process, cx);
        let shown = open(&bench, cx, &root.join("c.txt"));

        // A file no tab shows: renamed, still selected, not opened.
        select(&bench, cx, "a.txt");
        keys(cx, "shift-f6");
        bench.update(cx, |b, cx| b.set_name_field("z.txt", cx));
        keys(cx, "enter");
        until(cx, "the file has its new name", |_| {
            root.join("z.txt").is_file()
        });
        assert_eq!(bench.read_with(cx, |b, _| b.main_tab_titles()), ["c.txt"]);
        until(cx, "the renamed row is selected", |cx| {
            selected(&bench, cx) == ["z.txt"]
        });
        // The next key goes to the tree: Delete asks for the file, the text stays.
        keys(cx, "delete");
        let question = bench.read_with(cx, |b, _| b.delete_question());
        assert!(question.is_some_and(|q| q.contains("z.txt")));
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        assert_eq!(text(&shown, cx), "three\n");

        // An open file's tab follows, and the tree keeps the keyboard all the same.
        select(&bench, cx, "c.txt");
        keys(cx, "shift-f6");
        bench.update(cx, |b, cx| b.set_name_field("y.txt", cx));
        keys(cx, "enter");
        until(cx, "the tab follows", |cx| {
            bench.read_with(cx, |b, _| b.main_tab_titles()) == ["y.txt"]
        });
        until(cx, "the renamed row is selected", |cx| {
            selected(&bench, cx) == ["y.txt"]
        });
        keys(cx, "delete");
        let question = bench.read_with(cx, |b, _| b.delete_question());
        assert!(question.is_some_and(|q| q.contains("y.txt")));
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        done(&root);
    }
}

#[gpui::test]
fn the_context_menu_key_opens_the_menu_of_what_has_the_focus(cx: &mut TestAppContext) {
    let root = workspace("menu-key", &[("a.txt", "one\ntwo\n"), ("b.txt", "b\n")]);
    if !repository(&root) {
        return;
    }
    let (bench, cx) = window_of(&root, false, cx);
    let editor = open(&bench, cx, &root.join("a.txt"));

    // The editor, at the caret, which stays; the arrows and Enter go on in the menu.
    editor.update(cx, |e, cx| e.go_to(1, 2, cx));
    cx.run_until_parked();
    let caret = editor.read_with(cx, |e, _| e.caret());
    keys(cx, "menu");
    assert_eq!(place(&bench, cx), Some(MenuPlace::Editor));
    assert_eq!(editor.read_with(cx, |e, _| e.caret()), caret);
    keys(cx, "escape");
    assert_eq!(place(&bench, cx), None);

    // The project tree, for its selected row.
    select(&bench, cx, "b.txt");
    keys(cx, "menu");
    assert_eq!(place(&bench, cx), Some(MenuPlace::ProjectTree));
    assert_eq!(selected(&bench, cx), ["b.txt"]);
    keys(cx, "escape");
    // Shift+F10 stays Run.
    keys(cx, "shift-f10");
    assert_eq!(place(&bench, cx), None);

    // Another list with a menu of its own: the commits of the Git log.
    let head = git(&root, &["rev-parse", "HEAD"]).unwrap();
    bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
    let log = bench
        .read_with(cx, |b, _| b.git_log())
        .expect("the Git log");
    until(cx, "the commit is listed", |cx| {
        log.update(cx, |v, cx| {
            v.select_commit(head.trim(), cx);
            v.selected_id().is_some()
        })
    });
    log.update_in(cx, |v, window, cx| window.focus(&v.focus(), cx));
    cx.run_until_parked();
    keys(cx, "menu");
    assert!(log.read_with(cx, |v, _| v.commit_menu_entries()).is_some());
    done(&root);
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Puts everything in `root` under one commit; false without `git`.
fn repository(root: &Path) -> bool {
    if git(root, &["init", "-q", "-b", "main"]).is_none() {
        eprintln!("skipped: no git");
        return false;
    }
    for args in [
        &["config", "user.name", "T"][..],
        &["config", "user.email", "t@example.invalid"],
        &["config", "commit.gpgsign", "false"],
        &["add", "."],
        &["commit", "-q", "-m", "base"],
    ] {
        assert!(git(root, args).is_some(), "git {args:?}");
    }
    true
}

#[gpui::test]
fn the_shown_commit_window_follows_the_editors(cx: &mut TestAppContext) {
    for in_process in [false, true] {
        let root = workspace(
            &format!("commit-follows-{in_process}"),
            &[("a.txt", "one\n"), ("b.txt", "b\n")],
        );
        if !repository(&root) {
            return;
        }
        let (bench, cx) = window_of(&root, in_process, cx);
        let editor = open(&bench, cx, &root.join("a.txt"));
        action(&bench, cx, "ActivateCommitToolWindow");
        let commit = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
        let checked = |cx: &mut VisualTestContext| {
            commit.read_with(cx, |v, _| v.selected().contains(&"a.txt".to_owned()))
        };
        assert!(!checked(cx), "nothing is changed yet");

        // Typed while the window is shown: listed and checked, nothing written yet.
        bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
        editor.update(cx, |e, cx| e.go_to(0, 0, cx));
        typed(cx, "new ");
        until(cx, "the changed file is listed", checked);
        assert_eq!(
            std::fs::read_to_string(root.join("a.txt")).unwrap(),
            "one\n"
        );

        // Undone: gone again. Typed again: back. (The backend of a `local://` window counts a file
        // as unsaved from its first edit until it is saved, for its tab too.)
        if !in_process {
            action(&bench, cx, "$Undo");
            until(cx, "the unchanged file is gone", |cx| !checked(cx));
            typed(cx, "new ");
            until(cx, "the changed file is back", checked);
        }

        // Commit takes the text.
        commit.update(cx, |v, cx| {
            v.set_message("typed", cx);
            v.commit(cx);
        });
        until(cx, "the commit holds the text", |_| {
            git(&root, &["show", "HEAD:a.txt"]).as_deref() == Some("new one\n")
        });
        done(&root);
    }
}
