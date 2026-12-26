//! `SPEC-0275` v26 behaviour 28c, AK-50: the main window always has a keyboard focus that is drawn,
//! so its shortcuts work after each way the focused element can go: the Project window hidden
//! without an editor, a start with it hidden, a question answered that the toolkit draws in the
//! window (Linux), the last tab closed, a window made active again, a focus set on something that
//! is not shown. `SPEC-0063` v12 behaviour 24, AK-13: Tab leaves the commit message.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::WorkbenchView;
use gpui::{Entity, PromptButton, PromptLevel, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn project(tag: &str) -> Project {
    let root = std::env::temp_dir().join(format!("ferris-focus-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    Project(root.canonicalize().unwrap())
}

/// Opens the window as the program does, with the focus of its start.
fn open<'a>(root: &Path, cx: &'a mut TestAppContext) -> (Bench, &'a mut VisualTestContext) {
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.update(|window, cx| {
        window.activate_window();
        window.focus(&bench.read(cx).start_focus(cx), cx);
    });
    cx.run_until_parked();
    (bench, cx)
}

fn shown(bench: &Bench, cx: &mut VisualTestContext, w: ToolWindow) -> bool {
    bench.read_with(cx, |b, _| b.tool_window_shown(w))
}

/// The focus is on something drawn, Find Action opens and closes, ⌘1 shows the Project window.
#[track_caller]
fn keys_work(bench: &Bench, cx: &mut VisualTestContext) {
    assert!(
        cx.update(|window, cx| window.focused(cx).is_some_and(|f| f.is_rendered(window))),
        "nothing drawn has the focus"
    );
    cx.simulate_keystrokes("cmd-shift-a");
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()), "⇧⌘A");
    // The guard leaves the open popup its focus.
    bench.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_none()), "Esc");
    assert!(!shown(bench, cx, ToolWindow::Project));
    cx.simulate_keystrokes("cmd-1");
    assert!(shown(bench, cx, ToolWindow::Project), "⌘1");
}

fn hide_project(bench: &Bench, cx: &mut VisualTestContext) {
    assert!(shown(bench, cx, ToolWindow::Project));
    cx.simulate_keystrokes("cmd-1");
    assert!(!shown(bench, cx, ToolWindow::Project));
}

/// What the next start reads: the tool windows shown at quitting.
fn quit_with_the_project_window_hidden(root: &Path, cx: &mut TestAppContext) {
    let (bench, cx) = open(root, cx);
    hide_project(&bench, cx);
    bench.update_in(cx, |b, window, cx| b.reload_saved_editors(window, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn hiding_the_project_window_without_an_editor(cx: &mut TestAppContext) {
    let p = project("hide");
    let (bench, cx) = open(&p.0, cx);
    hide_project(&bench, cx);
    keys_work(&bench, cx);
}

/// A click into the empty editor area leaves the focus on something drawn, also as the first thing
/// after a start without the Project window.
#[gpui::test]
fn a_click_into_the_empty_editor_area(cx: &mut TestAppContext) {
    let p = project("click");
    let (bench, cx) = open(&p.0, cx);
    let middle = gpui::point(px(686.), px(300.));
    hide_project(&bench, cx);
    cx.simulate_click(middle, gpui::Modifiers::none());
    keys_work(&bench, cx);
    drop(bench);
    quit_with_the_project_window_hidden(&p.0, cx);
    let (bench, cx) = open(&p.0, cx);
    cx.simulate_click(middle, gpui::Modifiers::none());
    keys_work(&bench, cx);
}

#[gpui::test]
fn a_start_with_the_project_window_hidden(cx: &mut TestAppContext) {
    let p = project("start");
    quit_with_the_project_window_hidden(&p.0, cx);
    let (bench, cx) = open(&p.0, cx);
    keys_work(&bench, cx);
}

#[gpui::test]
fn a_question_drawn_in_the_window_is_answered(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_prompt_builder(gpui::fallback_prompt_renderer));
    let p = project("prompt");
    quit_with_the_project_window_hidden(&p.0, cx);
    let (bench, cx) = open(&p.0, cx);
    let answers = [PromptButton::safe("Preview"), PromptButton::new("Trust")];
    let _reply =
        cx.update(|window, cx| window.prompt(PromptLevel::Warning, "Trust?", None, &answers, cx));
    cx.run_until_parked();
    // The question keeps the focus while the window behind it is drawn again.
    bench.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.simulate_keystrokes("tab space");
    assert!(cx.update(|window, _| window.fallback_prompt().is_none()));
    keys_work(&bench, cx);
}

#[gpui::test]
fn the_last_tab_is_closed(cx: &mut TestAppContext) {
    let p = project("tab");
    let (bench, cx) = open(&p.0, cx);
    bench.update_in(cx, |b, window, cx| b.open(&p.0.join("a.txt"), window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.focus(&bench.read(cx).tree_focus(), cx));
    cx.run_until_parked();
    hide_project(&bench, cx);
    cx.simulate_keystrokes("cmd-w");
    assert!(bench.read_with(cx, |b, _| b.active_path().is_none()));
    keys_work(&bench, cx);
}

#[gpui::test]
fn the_window_becomes_active_without_a_focus(cx: &mut TestAppContext) {
    let p = project("active");
    let (bench, cx) = open(&p.0, cx);
    hide_project(&bench, cx);
    cx.deactivate_window();
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    keys_work(&bench, cx);
}

#[gpui::test]
fn a_focus_on_something_not_shown_moves_on(cx: &mut TestAppContext) {
    let p = project("undrawn");
    let (bench, cx) = open(&p.0, cx);
    hide_project(&bench, cx);
    cx.update(|window, cx| {
        let nowhere = cx.focus_handle();
        window.focus(&nowhere, cx);
    });
    cx.run_until_parked();
    keys_work(&bench, cx);
}

/// A popup opened right after two frames of one update has not been drawn when both are checked;
/// it keeps the focus (the UI driver delivers keys at such a moment).
#[gpui::test]
fn a_popup_opened_behind_two_frames_keeps_the_focus(cx: &mut TestAppContext) {
    let p = project("frames");
    let (bench, cx) = open(&p.0, cx);
    cx.update(|window, cx| {
        for _ in 0..2 {
            window.refresh();
            window.draw(cx).clear(cx);
        }
        bench.update(cx, |b, cx| b.menu_action("GotoAction", window, cx));
    });
    cx.run_until_parked();
    let popup = bench.read_with(cx, |b, _| b.everywhere());
    let popup = popup.expect("Find Action is open");
    assert!(
        cx.update(|window, cx| popup.read(cx).focus(cx).contains_focused(window, cx)),
        "Find Action has the keyboard"
    );
}

/// AK-13: Tab goes round message, Commit, Commit and Push…, list and Amend, ⇧Tab back; the
/// message gets no tab character; ⌘1 leaves the Commit window for the Project window.
#[gpui::test]
fn tab_leaves_the_commit_message(cx: &mut TestAppContext) {
    let p = project("commit");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&p.0)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !git(&["init", "-q", "-b", "main"]) {
        eprintln!("skipped: no git");
        return;
    }
    let who = ["-c", "user.name=T", "-c", "user.email=t@example.invalid"];
    let commit = [
        "commit",
        "-q",
        "--allow-empty",
        "--no-gpg-sign",
        "-m",
        "base",
    ];
    assert!(git(&[&who[..], &commit[..]].concat()));
    std::fs::write(p.0.join("b.txt"), "two\n").unwrap();
    let (bench, cx) = open(&p.0, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateCommitToolWindow", window, cx)
    });
    cx.run_until_parked();
    let commit = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
    let message = commit.read_with(cx, |v, cx| v.focus(cx));
    let at_message = |cx: &mut VisualTestContext| cx.update(|w, _| message.is_focused(w));
    assert!(at_message(cx));
    for keys in ["tab", "shift-tab"] {
        cx.simulate_keystrokes(keys);
        assert!(!at_message(cx), "{keys} leaves the message");
        cx.simulate_keystrokes(if keys == "tab" { "shift-tab" } else { "tab" });
        assert!(at_message(cx), "and back");
    }
    // Back past Amend to the list: the arrows choose a file, Space ticks it.
    cx.simulate_keystrokes("shift-tab shift-tab");
    let first = commit.read_with(cx, |v, _| v.current()).expect("a file");
    cx.simulate_keystrokes("down");
    let second = commit.read_with(cx, |v, _| v.current()).unwrap();
    assert_ne!(first, second);
    let before = commit.read_with(cx, |v, _| v.selected().contains(&second));
    cx.simulate_keystrokes("space");
    assert_ne!(
        before,
        commit.read_with(cx, |v, _| v.selected().contains(&second))
    );
    // Space presses Amend on its release, twice for on and off.
    cx.simulate_keystrokes("tab");
    for on in [true, false] {
        cx.simulate_keystrokes("space");
        let keystroke = gpui::Keystroke::parse("space").unwrap();
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        assert_eq!(commit.read_with(cx, |v, _| v.amend()), on, "Amend");
    }
    cx.simulate_keystrokes("tab");
    assert!(at_message(cx), "the whole round");
    let text = commit.read_with(cx, |v, cx| {
        v.message_field().read(cx).state.buffer.text().to_string()
    });
    assert_eq!(text, "");
    cx.simulate_keystrokes("cmd-1");
    assert!(shown(&bench, cx, ToolWindow::Project));
}
