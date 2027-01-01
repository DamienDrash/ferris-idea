//! The offer of the kept copies of unsaved files, in windows of the test harness (`SPEC-0317` v30
//! details 36 and 37, AK-56 and AK-57): it holds the keyboard once the remembered tabs are back,
//! and text a person chose not to save is not offered again, while a crash and every other file
//! keep their copies.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_session::Recovery;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::project_windows::{
    QuitsInHarness, RecentProjectsFile, open_project, project_window, workbenches,
};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView, hit_targets};
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{Bench, Editor, keys, open, text, typed, until};

/// A project with `a.txt` (in front) and `b.txt` remembered as open tabs, and its own state folder.
pub(crate) fn scratch(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    cx.executor().allow_parking();
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-restore-offer-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), "first\n").unwrap();
    std::fs::write(dir.join("project/b.txt"), "second\n").unwrap();
    std::fs::write(
        dir.join("project/.ferris-idea/editor-tabs.json"),
        r#"{ "layout": { "kind": "group", "id": 0 }, "focused": 0,
  "groups": [{ "id": 0, "paths": ["a.txt", "b.txt"], "active": "a.txt" }] }"#,
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings/settings.toml")));
        cx.set_global(ThemeFile(dir.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
        cx.set_global(RecentProjectsFile(dir.join("settings/recent-projects")));
        cx.set_global(QuitsInHarness::default());
    });
    dir
}

/// Opens the project as a start or Welcome does and waits until its remembered tabs are back.
pub(crate) fn window(
    dir: &Path,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    let root = dir.join("project");
    assert!(cx.update(|cx| open_project(&root, cx)).unwrap());
    let bench = cx.update(|cx| {
        workbenches(cx)
            .into_iter()
            .find(|b| b.read(cx).project_root() == root)
            .unwrap()
    });
    let handle = cx.update(|cx| project_window(&root, cx)).unwrap();
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(860.)));
    until(vcx, "the remembered tabs are back", |cx| {
        bench.read_with(cx, |b, _| {
            !b.main_tab_titles().is_empty() && b.active_editor_entity().is_some()
        })
    });
    settle(vcx);
    (bench, vcx)
}

/// Lets everything opening a window starts come to its end.
pub(crate) fn settle(cx: &mut VisualTestContext) {
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The files with a kept copy.
fn copies(dir: &Path) -> Vec<String> {
    Recovery::list(&dir.join("remote/recovery"))
        .into_iter()
        .map(|c| c.path)
        .collect()
}

fn gone(dir: &Path, cx: &mut VisualTestContext) {
    let folder = dir.join("project").display().to_string();
    until(cx, "the window's backend is gone", |cx| {
        // A window whose last handle a test dropped is let go in the next update.
        let app: &mut TestAppContext = cx;
        app.update(|_| ());
        ferris_idea_remote::live::find("local://", &folder).is_none()
    });
}

/// The window goes without any answer, as after a crash or a kill.
fn crash(dir: &Path, bench: Bench, cx: &mut VisualTestContext) {
    drop(bench);
    cx.update(|window, _| window.remove_window());
    gone(dir, cx);
}

/// Types `what` at the start of `name` and waits for its copy.
pub(crate) fn change(
    dir: &Path,
    bench: &Bench,
    cx: &mut VisualTestContext,
    name: &str,
    what: &str,
) -> Editor {
    let editor = open(bench, cx, &dir.join("project").join(name));
    editor.update(cx, |e, cx| e.select_range(0..0, cx));
    typed(cx, what);
    until(cx, "the copy is kept", |_| {
        copies(dir).contains(&name.to_owned())
    });
    editor
}

/// The title of the offer, if one is shown.
fn offer(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| {
        b.jvm_popup().map(|p| p.read(cx).title().to_owned())
    })
}

pub(crate) fn done(dir: &Path) {
    let folder = dir.join("project").display().to_string();
    if let Some(live) = ferris_idea_remote::live::find("local://", &folder) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-56: with the remembered tabs back, the first key presses go to the offer and not into the
/// file behind it.
#[gpui::test]
fn the_offer_holds_the_keyboard_when_the_tabs_are_back(cx: &mut TestAppContext) {
    for (tag, pressed, after) in [
        ("restore", "enter", "typed first\n"),
        ("discard", "down enter", "first\n"),
    ] {
        let dir = scratch(tag, cx);
        let (bench, vcx) = window(&dir, cx);
        assert_eq!(offer(&bench, vcx), None, "nothing is kept yet");
        drop(change(&dir, &bench, vcx, "a.txt", "typed "));
        crash(&dir, bench, vcx);

        let (bench, vcx) = window(&dir, cx);
        let title = offer(&bench, vcx).expect("the copy is offered, and the offer stays");
        assert!(title.contains("a.txt"), "{title}");
        let editor = open_editor(&bench, vcx);
        assert_eq!(text(&editor, vcx), "first\n");
        keys(vcx, pressed);
        assert_eq!(offer(&bench, vcx), None, "{tag}: the keys answer the offer");
        until(vcx, "the answer is carried out", |cx| {
            text(&editor, cx) == after && copies(&dir).is_empty() == (tag == "discard")
        });
        // The next keys are the editor's again.
        typed(vcx, "x");
        assert_eq!(text(&editor, vcx).len(), after.len() + 1, "{tag}");
        assert_eq!(
            std::fs::read_to_string(dir.join("project/a.txt")).unwrap(),
            "first\n",
            "{tag}: nothing is written without Save"
        );
        done(&dir);
        vcx.update(|window, _| window.remove_window());
    }
}

fn open_editor(bench: &Bench, cx: &mut VisualTestContext) -> Editor {
    bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("an editor is open")
}

/// AK-57: Don't Save on a tab takes away the copy of that file and no other.
#[gpui::test]
fn dont_save_on_a_tab_takes_only_its_copy(cx: &mut TestAppContext) {
    let dir = scratch("tab", cx);
    let (bench, vcx) = window(&dir, cx);
    drop(change(&dir, &bench, vcx, "a.txt", "kept "));
    drop(change(&dir, &bench, vcx, "b.txt", "dropped "));

    hit_targets::enable();
    for (answer, left) in [
        ("Cancel", vec!["a.txt", "b.txt"]),
        ("Don't Save", vec!["a.txt"]),
    ] {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
        let r = hit_targets::get("tab-1-close")
            .expect("the close button of the last tab, which is in front");
        vcx.simulate_click(
            point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
            Modifiers::none(),
        );
        vcx.run_until_parked();
        let (message, _) = vcx.pending_prompt().expect("the question");
        assert!(message.contains("b.txt"), "{message}");
        vcx.simulate_prompt_answer(answer);
        until(vcx, answer, |_| copies(&dir) == left);
        settle(vcx);
        assert_eq!(copies(&dir), left, "{answer}");
    }
    crash(&dir, bench, vcx);

    let (bench, vcx) = window(&dir, cx);
    let title = offer(&bench, vcx).expect("the other file is offered");
    assert!(
        title.starts_with("1 file ") && title.contains("a.txt"),
        "{title}"
    );
    keys(vcx, "enter");
    until(vcx, "the other file's text is back", |cx| {
        let e = open_editor(&bench, cx);
        text(&e, cx) == "kept first\n"
    });
    done(&dir);
}

/// AK-57: the answer not to save when the window, the project or the program closes takes the
/// copies of the files the question named; what changed after it was asked keeps its copy.
#[gpui::test]
fn not_saving_at_the_end_takes_only_the_copies_asked_about(cx: &mut TestAppContext) {
    for (way, answer) in [
        ("window", "Don't Save"),
        ("project", "Close Without Saving"),
        ("quit", "Quit Without Saving"),
    ] {
        let dir = scratch(way, cx);
        let (bench, vcx) = window(&dir, cx);
        let b = open(&bench, vcx, &dir.join("project/b.txt"));
        drop(change(&dir, &bench, vcx, "a.txt", "dropped "));
        settle(vcx);
        match way {
            "window" => assert!(!vcx.simulate_close(), "the window asks first"),
            "project" => bench.update_in(vcx, |b, window, cx| {
                b.menu_action("CloseProject", window, cx)
            }),
            _ => vcx.update(|_, cx| WorkbenchView::quit(cx)),
        }
        vcx.run_until_parked();
        let at = bench.read_with(vcx, |b, _| {
            let q = b.drawn_question().expect("the question");
            assert!(q.detail.contains("a.txt") && !q.detail.contains("b.txt"));
            q.buttons.iter().position(|b| b == answer).expect(answer)
        });
        // An agent changes the other file while the question waits.
        b.update(vcx, |e, cx| e.replace_ranges(&[(0..0, "kept ".into())], cx));
        drop(b);
        until(vcx, "both copies are kept", |_| copies(&dir).len() == 2);
        bench.update_in(vcx, |b, window, cx| b.answer_drawn_question(at, window, cx));
        vcx.run_until_parked();
        if way == "quit" {
            assert_eq!(vcx.update(|_, cx| cx.global::<QuitsInHarness>().0.get()), 1);
            // The harness counts the quit; the process that ends takes the window with it.
            crash(&dir, bench, vcx);
        } else {
            drop(bench);
            gone(&dir, vcx);
        }
        assert_eq!(copies(&dir), ["b.txt"], "{way}");

        let (bench, vcx) = window(&dir, cx);
        let title = offer(&bench, vcx).expect("the file nobody was asked about is offered");
        assert!(
            title.starts_with("1 file ") && title.contains("b.txt"),
            "{way}: {title}"
        );
        done(&dir);
        vcx.update(|window, _| window.remove_window());
    }
}

/// AK-57: a window that goes without an answer keeps every copy.
#[gpui::test]
fn a_crash_keeps_every_copy(cx: &mut TestAppContext) {
    let dir = scratch("crash", cx);
    let (bench, vcx) = window(&dir, cx);
    drop(change(&dir, &bench, vcx, "b.txt", "two "));
    drop(change(&dir, &bench, vcx, "a.txt", "one "));
    // The question is open and unanswered when the program goes.
    assert!(!vcx.simulate_close(), "the window asks first");
    crash(&dir, bench, vcx);
    assert_eq!(copies(&dir), ["a.txt", "b.txt"]);
    let texts: Vec<String> = Recovery::list(&dir.join("remote/recovery"))
        .into_iter()
        .map(|c| c.text)
        .collect();
    assert_eq!(texts, ["one first\n", "two second\n"]);
    let (bench, vcx) = window(&dir, cx);
    let title = offer(&bench, vcx).expect("both are offered");
    assert!(title.starts_with("2 files "), "{title}");
    done(&dir);
}
