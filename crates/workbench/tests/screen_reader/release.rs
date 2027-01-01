//! One file that may hold credentials, released by the person (`SPEC-0319` v22 behaviour 45g, AK-34):
//! who can release it, who reads it then, and what ends it.

use std::time::Duration;

use ferris_idea_uidriver::shot::masked_bounds;
use ferris_idea_uidriver::tree::{ElementInfo, UiNode, View};
use ferris_idea_workbench::semantics;

use super::editor::{editor_of, open, window};
use super::*;

const ASK: &str = "FerrisIDEA.ReleaseHeldBackText";
const OTHER: &str = "sk-another-secret-11";

fn env() -> String {
    format!("TOKEN={SECRET}\n")
}

fn act(bench: &Entity<WorkbenchView>, id: &str, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

/// Longer than a key or a click waits after the question came.
fn rest() {
    std::thread::sleep(Duration::from_millis(1100));
}

fn find(cx: &mut VisualTestContext, of: impl Fn(&UiNode) -> bool) -> Option<UiNode> {
    driver_tree(cx).iter().find(|n| of(n)).cloned()
}

fn has(cx: &mut VisualTestContext, id: &str) -> bool {
    find(cx, |n| n.test_id() == Some(id)).is_some()
}

fn middle(of: &UiNode) -> gpui::Point<gpui::Pixels> {
    let r = of.visible_bounds.expect("in view");
    gpui::point(gpui::px(r.x + r.w / 2.), gpui::px(r.y + r.h / 2.))
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let node = find(cx, |n| n.test_id() == Some(id)).unwrap_or_else(|| panic!("{id} is drawn"));
    cx.simulate_click(middle(&node), gpui::Modifiers::none());
    cx.run_until_parked();
}

/// Whether the system has the text `secret`. A client of the driver never has it, nor a caret, and a
/// screenshot fills every editor on the way.
#[track_caller]
fn read(secret: &str, cx: &mut VisualTestContext) -> bool {
    let tree = driver_tree(cx);
    let client = View {
        external: true,
        terminal_read: true,
    };
    let filled = masked_bounds(&tree, true);
    for n in tree.iter() {
        let info = ElementInfo::of(&tree, n, &client);
        assert!(!format!("{info:?}").contains(secret), "{info:?}");
        assert!(!tree.text_of(n.id, &client).contains(secret));
        if n.test_id()
            .is_some_and(|id| id == "editor" || id.starts_with("editor-1"))
        {
            assert_eq!(
                (&info.value, &info.caret, info.selection.is_some()),
                (&None, &None, false)
            );
            let b = n.visible_bounds.unwrap();
            assert!(
                filled
                    .iter()
                    .any(|r| r.x <= b.x && r.y <= b.y && r.w >= b.w && r.h >= b.h)
            );
        }
    }
    dump(cx).contains(secret)
}

/// The person releases the file in front by keys alone.
#[track_caller]
fn release(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    act(bench, ASK, cx);
    assert_eq!(announced(cx).as_deref(), Some("release-text-keep"));
    rest();
    cx.simulate_keystrokes("tab");
    assert_eq!(announced(cx).as_deref(), Some("release-text-show"));
    rest();
    cx.simulate_keystrokes("space");
    assert!(!has(cx, "release-text"), "the question is answered");
    assert!(read(SECRET, cx), "the system reads the file");
    assert_eq!(
        announced(cx).as_deref(),
        Some("editor"),
        "the keys are in the editor again"
    );
}

#[gpui::test]
fn only_the_persons_key_releases_a_file(cx: &mut TestAppContext) {
    let other = format!("KEY={OTHER}\n");
    let files = [
        (".env", &*env()),
        (".env.local", &*other),
        ("plain.rs", "fn a() {}\n"),
    ];
    let (_dir, root, bench, cx) = window(&files, cx);
    // A file that is not held back has nothing to release.
    open(&bench, &root.join("plain.rs"), cx);
    act(&bench, ASK, cx);
    assert!(!has(cx, "release-text"));

    open(&bench, &root.join(".env"), cx);
    assert!(!read(SECRET, cx));
    act(&bench, ASK, cx);
    let question = find(cx, |n| n.test_id() == Some("release-text")).expect("asked");
    assert!(
        question.name().unwrap().contains(".env"),
        "{:?}",
        question.name()
    );
    assert!(question.reserved.is_some());
    assert_eq!(
        announced(cx).as_deref(),
        Some("release-text-keep"),
        "the safe answer"
    );

    // At once: a key meant for what was there before.
    cx.simulate_keystrokes("tab space");
    assert!(has(cx, "release-text") && !read(SECRET, cx));
    rest();
    // A program's keys, a held key, a key of nobody known.
    for key in ["enter", "space"] {
        semantics::synthesizing(|| cx.simulate_keystrokes(key));
        assert!(
            has(cx, "release-text") && !read(SECRET, cx),
            "a program's {key}"
        );
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
        assert!(has(cx, "release-text") && !read(SECRET, cx), "a held {key}");
        semantics::without_key_origin(|| cx.simulate_keystrokes(key));
        assert!(
            has(cx, "release-text") && !read(SECRET, cx),
            "{key} without an origin"
        );
        let said = find(cx, |n| n.test_id() == Some("release-text-note")).expect("it says why");
        assert!(said.name().unwrap().contains("needs a click"));
    }
    // Where a program led the focus the person's key does nothing.
    semantics::synthesizing(|| cx.simulate_keystrokes("tab tab"));
    assert_eq!(announced(cx).as_deref(), Some("release-text-show"));
    rest();
    cx.simulate_keystrokes("enter");
    assert!(
        has(cx, "release-text") && !read(SECRET, cx),
        "a program led there"
    );
    let said = find(cx, |n| n.test_id() == Some("release-text-note")).expect("it says why");
    assert!(said.name().unwrap().contains("moved the focus"));
    // The person's own.
    cx.simulate_keystrokes("tab tab enter");
    assert!(has(cx, "release-text") && !read(SECRET, cx), "at once");
    rest();
    cx.simulate_keystrokes("enter");
    assert!(!has(cx, "release-text"));
    assert!(read(SECRET, cx));
    let (editor, runs) = editor_of("editor", "released", cx);
    assert!(editor.text_selection().is_some() && !runs.is_empty());
    assert!(
        editor
            .description()
            .unwrap()
            .contains("Screen readers can read")
    );
    assert!(has(cx, "editor-released"), "the window shows it");

    // It is this file's alone.
    open(&bench, &root.join(".env.local"), cx);
    assert!(!read(OTHER, cx) && !has(cx, "editor-released"));
    open(&bench, &root.join(".env"), cx);
    assert!(read(SECRET, cx));
    // The action ends it, without a question.
    act(&bench, ASK, cx);
    assert!(!has(cx, "release-text") && !has(cx, "editor-released"));
    assert!(!read(SECRET, cx));
    // The safe answer and Escape.
    for key in ["enter", "space", "escape"] {
        act(&bench, ASK, cx);
        rest();
        cx.simulate_keystrokes(key);
        assert!(!has(cx, "release-text") && !read(SECRET, cx), "{key}");
        assert_eq!(announced(cx).as_deref(), Some("editor"));
    }
}

#[gpui::test]
fn a_file_is_released_and_hidden_by_mouse(cx: &mut TestAppContext) {
    let (_dir, root, bench, cx) = window(&[(".env", &env())], cx);
    open(&bench, &root.join(".env"), cx);
    let ask = |cx: &mut VisualTestContext| {
        let tab = find(cx, |n| n.test_id() == Some("tab-0")).expect("the file's tab");
        cx.simulate_mouse_down(
            middle(&tab),
            gpui::MouseButton::Right,
            gpui::Modifiers::none(),
        );
        cx.simulate_mouse_up(
            middle(&tab),
            gpui::MouseButton::Right,
            gpui::Modifiers::none(),
        );
        cx.run_until_parked();
        let named = |n: &UiNode| {
            n.name()
                .is_some_and(|n| n.contains("Show Text to Screen Readers"))
        };
        let item = find(cx, named).expect("the tab's menu offers it");
        cx.simulate_click(middle(&item), gpui::Modifiers::none());
        cx.run_until_parked();
    };
    semantics::without_key_origin(|| {
        ask(cx);
        let said = has(cx, "release-text-click");
        assert!(
            said,
            "where keys have no origin it says that it takes a click"
        );
    });
    click(cx, "release-text-show");
    assert!(
        has(cx, "release-text") && !read(SECRET, cx),
        "a click meant for what was there"
    );
    rest();
    semantics::synthesizing(|| click(cx, "release-text-show"));
    assert!(
        has(cx, "release-text") && !read(SECRET, cx),
        "the driver's click"
    );
    click(cx, "release-text-keep");
    assert!(!has(cx, "release-text") && !read(SECRET, cx));
    ask(cx);
    rest();
    click(cx, "release-text-show");
    assert!(!has(cx, "release-text") && read(SECRET, cx));
    click(cx, "editor-hide-again");
    assert!(!read(SECRET, cx) && !has(cx, "editor-released"));
}

#[gpui::test]
fn a_release_ends_with_the_file(cx: &mut TestAppContext) {
    let (_dir, root, bench, cx) = window(&[(".env", &env()), ("plain.rs", "fn a() {}\n")], cx);
    let file = root.join(".env");
    open(&bench, &file, cx);
    release(&bench, cx);
    // Two views of the file: it lasts until the last one closes.
    act(&bench, "SplitVertically", cx);
    assert!(has(cx, "editor-1") && read(SECRET, cx));
    act(&bench, "CloseContent", cx);
    assert!(read(SECRET, cx), "still open in the other group");
    act(&bench, "CloseContent", cx);
    open(&bench, &file, cx);
    assert!(!read(SECRET, cx), "opened again");

    // Read from the disk again.
    release(&bench, cx);
    std::fs::write(&file, format!("NEW={SECRET}\n")).unwrap();
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.check_disk_now(cx));
    cx.run_until_parked();
    assert!(!read(SECRET, cx), "another text");

    // Renamed.
    release(&bench, cx);
    let name = root.join(".env.old");
    std::fs::rename(&file, &name).unwrap();
    editor.update(cx, |e, cx| {
        e.set_path(name.clone());
        cx.notify();
    });
    assert!(!read(SECRET, cx), "a renamed file");
    std::fs::rename(&name, &file).unwrap();
    editor.update(cx, |e, cx| {
        e.set_path(file.clone());
        cx.notify();
    });
    assert!(!read(SECRET, cx), "it does not come back with the name");
}

#[cfg(unix)]
#[gpui::test]
fn a_release_ends_when_a_link_shows_another_file(cx: &mut TestAppContext) {
    let (_dir, root, bench, cx) = window(&[(".env", &env()), (".env.b", "B=1\n")], cx);
    let link = root.join("notes.txt");
    std::os::unix::fs::symlink(root.join(".env"), &link).unwrap();
    open(&bench, &link, cx);
    release(&bench, cx);
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(root.join(".env.b"), &link).unwrap();
    // Nothing was read again yet: the next frame finds it out.
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |_, cx| cx.notify());
    assert!(!read(SECRET, cx));
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(root.join(".env"), &link).unwrap();
    editor.update(cx, |_, cx| cx.notify());
    assert!(!read(SECRET, cx), "it does not come back with the file");

    // The other way round: a link that was open to all shows a held back file.
    let link = root.join("open.txt");
    std::fs::write(root.join("plain.txt"), "nothing\n").unwrap();
    std::os::unix::fs::symlink(root.join("plain.txt"), &link).unwrap();
    open(&bench, &link, cx);
    assert!(dump(cx).contains("nothing"));
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(root.join(".env"), &link).unwrap();
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity());
    editor.unwrap().update(cx, |e, cx| e.check_disk_now(cx));
    cx.run_until_parked();
    assert!(!read(SECRET, cx), "held back at once");
}

/// SPEC-0319 v22 behaviour 45f: what was open to all is held back once its name says so.
#[gpui::test]
fn a_file_renamed_to_a_held_back_name_is_held_back(cx: &mut TestAppContext) {
    let (_dir, root, bench, cx) = window(&[("plain.txt", &env())], cx);
    open(&bench, &root.join("plain.txt"), cx);
    assert!(dump(cx).contains(SECRET), "a file as any other");
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    std::fs::rename(root.join("plain.txt"), root.join(".env")).unwrap();
    editor.update(cx, |e, cx| {
        e.set_path(root.join(".env"));
        cx.notify();
    });
    assert!(!read(SECRET, cx));
}
