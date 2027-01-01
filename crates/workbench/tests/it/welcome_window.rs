//! The Welcome window in the test harness (`SPEC-0355` AK-3): one window of 800 × 650 pt, the
//! recent projects with a missing one marked, search, opening and removing, the window going when
//! a project opens and coming back after the last project window, and quitting when it is closed
//! without a project. The test has its own recent list, settings and plugins folder; the user's
//! are never read or written. Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::WelcomeView;
use ferris_idea_workbench::appearance::{IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::project_windows::{
    OnLastProjectClosed, QuitsInHarness, RecentProjectsFile, opened_windows,
};
use ferris_idea_workbench::welcome_model::Section;
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, show, welcome_window};
use gpui::{AnyWindowHandle, AppContext, TestAppContext, VisualTestContext, WindowHandle};

pub(super) fn folder(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-welcome-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// This test's own files, set before anything reads them.
pub(super) fn isolate(cx: &mut TestAppContext, dir: &std::path::Path) -> QuitsInHarness {
    let quits = QuitsInHarness::default();
    let q = quits.clone();
    let dir = dir.to_path_buf();
    cx.update(move |cx| {
        cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(UserKeymapFile(dir.join("keymap.toml")));
        cx.set_global(WelcomePluginsDir(dir.join("plugins")));
        cx.set_global(q);
        cx.set_global(OnLastProjectClosed(std::rc::Rc::new(show)));
    });
    quits
}

pub(super) fn welcome(cx: &mut TestAppContext) -> Option<WindowHandle<WelcomeView>> {
    cx.update(|cx| welcome_window(cx))
}

fn names(handle: WindowHandle<WelcomeView>, cx: &mut TestAppContext) -> Vec<String> {
    handle.update(cx, |view, _, _| view.shown_names()).unwrap()
}

/// SPEC-0355 AK-3 (behaviours 1 to 5, 7 to 11).
#[gpui::test]
fn the_welcome_window_lists_opens_removes_and_comes_back(cx: &mut TestAppContext) {
    let dir = folder("ak3");
    let quits = isolate(cx, &dir);
    let shop = dir.join("shop");
    std::fs::create_dir_all(shop.join(".git")).unwrap();
    std::fs::write(shop.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let gone = dir.join("gone");
    std::fs::write(
        dir.join("recent-projects"),
        format!("{}\n{}\n", shop.display(), gone.display()),
    )
    .unwrap();

    // One window of 800 × 650 pt; showing it again opens no second one.
    cx.update(show);
    cx.run_until_parked();
    let handle = welcome(cx).expect("the Welcome window is open");
    let size = handle
        .update(cx, |_, window, _| window.bounds().size)
        .unwrap();
    assert_eq!(
        (f32::from(size.width), f32::from(size.height)),
        (800.0, 650.0)
    );
    cx.update(show);
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);

    // The list: the project with its branch, the missing one marked.
    assert_eq!(names(handle, cx), ["shop", "gone (missing)"]);
    let branch = handle
        .update(cx, |view, _, _| view.rows()[0].branch.clone())
        .unwrap();
    assert_eq!(branch.as_deref(), Some("main"));

    // Keys: ↓ selects the missing one, Enter only says it is gone.
    let any: AnyWindowHandle = handle.into();
    cx.simulate_keystrokes(any, "down enter");
    let (selected, note) = handle
        .update(cx, |view, _, _| {
            (view.selected(), view.note().map(str::to_owned))
        })
        .unwrap();
    assert_eq!(selected, 1);
    assert!(note.unwrap().contains("no longer exists"));
    assert_eq!(cx.update(|cx| cx.windows().len()), 1, "nothing opened");

    // ⌘⌫ removes it from the list file; the search filters by typing.
    cx.simulate_keystrokes(any, "cmd-backspace");
    assert_eq!(names(handle, cx), ["shop"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("recent-projects")).unwrap(),
        format!("{}\n", shop.display())
    );
    cx.simulate_keystrokes(any, "z z");
    assert!(names(handle, cx).is_empty(), "no match");
    cx.simulate_keystrokes(any, "escape s h");
    assert_eq!(names(handle, cx), ["shop"]);

    // ⌘3 shows Customize (⌘2 is SSH since v3), ⌘1 Projects again.
    cx.simulate_keystrokes(any, "cmd-3");
    let section = handle.update(cx, |view, _, _| view.section()).unwrap();
    assert_eq!(section, Section::Customize);
    cx.simulate_keystrokes(any, "cmd-1");

    // Enter opens the project in a window of its own; the Welcome window goes.
    cx.simulate_keystrokes(any, "enter");
    cx.run_until_parked();
    assert!(welcome(cx).is_none(), "the Welcome window closed");
    let projects = cx.update(opened_windows);
    assert_eq!(projects.len(), 1, "one project window");

    // Closing the last project window shows the Welcome window again.
    cx.update(|cx| {
        ferris_idea_workbench::WorkbenchView::close_now(
            std::slice::from_ref(&shop),
            ferris_idea_core::agent_keeper::AtClose::Stop,
            cx,
        )
    });
    cx.run_until_parked();
    let handle = welcome(cx).expect("the Welcome window is back");
    assert_eq!(names(handle, cx), ["shop"]);

    // ⌘W without a project window quits (counted in the harness).
    assert_eq!(quits.0.get(), 0);
    cx.simulate_keystrokes(handle.into(), "cmd-w");
    cx.run_until_parked();
    assert!(welcome(cx).is_none());
    assert_eq!(quits.0.get(), 1, "closing it without a project quits");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Presses and releases `key` as a keyboard does: a focused button acts on the release.
fn press(window: AnyWindowHandle, key: &'static str, cx: &mut TestAppContext) {
    let keystroke = gpui::Keystroke::parse(key).unwrap().with_simulated_ime();
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    // The press of a key may have closed the window.
    if cx.cx.update_window(window, |_, _, _| ()).is_ok() {
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
    }
}

fn presses(window: AnyWindowHandle, keys: &'static str, cx: &mut TestAppContext) {
    for key in keys.split(' ') {
        press(window, key, cx);
    }
}

/// SPEC-0355 AK-10 (behaviour 11, v6): Tab leaves the search field; every control is reached and
/// pressed without a mouse.
#[gpui::test]
fn tab_reaches_every_control_of_the_welcome_window(cx: &mut TestAppContext) {
    let dir = folder("tab");
    isolate(cx, &dir);
    for name in ["one", "two"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    let list = |names: &[&str]| {
        let lines: Vec<_> = names
            .iter()
            .map(|n| format!("{}\n", dir.join(n).display()))
            .collect();
        std::fs::write(dir.join("recent-projects"), lines.concat()).unwrap();
    };
    list(&["one", "two"]);
    cx.update(show);
    cx.run_until_parked();
    let handle = welcome(cx).unwrap();
    let any: AnyWindowHandle = handle.into();
    let form = |cx: &mut TestAppContext| handle.update(cx, |v, _, _| v.form().is_some()).unwrap();
    let section = |cx: &mut TestAppContext| handle.update(cx, |v, _, _| v.section()).unwrap();
    let selected = |cx: &mut TestAppContext| handle.update(cx, |v, _, _| v.selected()).unwrap();

    // New Project is the first stop, Open the second; Enter and Space press them.
    presses(any, "tab enter", cx);
    assert!(form(cx), "New Project");
    presses(any, "escape", cx);
    assert!(!form(cx));
    presses(any, "tab tab enter", cx);
    assert!(cx.did_prompt_for_paths(), "Open asks for a folder");
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    presses(any, "space", cx);
    assert!(cx.did_prompt_for_paths(), "Space as well");
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    presses(any, "tab enter", cx);
    assert!(form(cx), "Clone Repository");
    presses(any, "escape", cx);

    // The list: arrows move the selection, Tab goes on to the selected row's Remove.
    presses(any, "tab tab tab tab down", cx);
    assert_eq!(selected(cx), 1);
    presses(any, "tab enter", cx);
    assert_eq!(names(handle, cx), ["one"]);

    // Shift+Tab from the search field goes backwards: the gear, then the sections, Overview first.
    presses(any, "shift-tab enter", cx);
    assert!(handle.update(cx, |v, _, _| v.gear_open()).unwrap());
    presses(any, "escape shift-tab shift-tab shift-tab enter", cx);
    assert_eq!(section(cx), Section::Learn);
    presses(any, "shift-tab shift-tab space", cx);
    assert_eq!(section(cx), Section::Customize);
    // Backwards from the first section the round goes on in the content, from its last control.
    presses(any, "shift-tab shift-tab shift-tab enter", cx);
    let settings = |cx: &mut TestAppContext| {
        handle
            .update(cx, |v, _, _| v.settings_dialog().is_some())
            .unwrap()
    };
    assert!(settings(cx), "All Settings…");
    presses(any, "escape", cx);
    assert!(!settings(cx));

    // Typing on a button goes to the search field, Escape back to it; Enter in the list opens.
    presses(any, "cmd-1 tab o", cx);
    assert_eq!(
        handle.update(cx, |v, _, _| v.query().to_owned()).unwrap(),
        "o"
    );
    // ⌘A (Ctrl+A) selects the text: the next character replaces it, ⌫ removes all of it.
    let query =
        |cx: &mut TestAppContext| handle.update(cx, |v, _, _| v.query().to_owned()).unwrap();
    presses(any, "n cmd-a t w", cx);
    assert_eq!(query(cx), "tw");
    presses(any, "cmd-a backspace o n", cx);
    assert_eq!(query(cx), "on");
    presses(any, "tab escape escape", cx);
    assert_eq!(
        handle.update(cx, |v, _, _| v.query().to_owned()).unwrap(),
        ""
    );
    presses(any, "tab tab tab tab space", cx);
    assert!(welcome(cx).is_none(), "the project opened");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0355 AK-3 (behaviour 7): New Project in the Welcome window makes the folder with Git and
/// opens it; its Location starts beside the most recent project.
#[gpui::test]
fn new_project_from_the_welcome_window(cx: &mut TestAppContext) {
    let dir = folder("new");
    isolate(cx, &dir);
    let old = dir.join("old");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(dir.join("recent-projects"), format!("{}\n", old.display())).unwrap();
    cx.update(show);
    cx.run_until_parked();
    let handle = welcome(cx).unwrap();
    cx.simulate_keystrokes(handle.into(), "cmd-n");
    let form = handle
        .update(cx, |view, _, _| view.form())
        .unwrap()
        .expect("the New Project form");
    // An error about the location goes when the location is edited (window check A16, CL1).
    let missing = dir.join("no-such-folder").display().to_string();
    handle
        .update(cx, |_, _, cx| {
            form.update(cx, |f, cx| {
                f.fill("fresh", &missing, true, cx);
                f.submit(cx);
            })
        })
        .unwrap();
    cx.run_until_parked();
    let error = handle
        .update(cx, |_, _, cx| form.read(cx).error().map(str::to_owned))
        .unwrap();
    assert!(error.is_some(), "a location that does not exist is refused");
    handle
        .update(cx, |_, _, cx| {
            form.update(cx, |f, cx| {
                f.fill("fresh", &dir.display().to_string(), true, cx)
            })
        })
        .unwrap();
    cx.run_until_parked();
    let error = handle
        .update(cx, |_, _, cx| form.read(cx).error().map(str::to_owned))
        .unwrap();
    assert_eq!(error, None, "edited: the error is gone");
    handle
        .update(cx, |_, _, cx| {
            form.update(cx, |f, cx| {
                f.fill("fresh", &dir.display().to_string(), true, cx);
                f.submit(cx);
            })
        })
        .unwrap();
    cx.run_until_parked();
    assert!(dir.join("fresh/.git").is_dir(), "made with git init");
    assert!(
        welcome(cx).is_none(),
        "the project opened, the Welcome window went"
    );
    assert_eq!(cx.update(opened_windows).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0094 AK-23 (v11, behaviour 9): the Welcome window is there before the last project window
/// goes, by Close Project and by the close button. On Linux and Windows the toolkit ends the program
/// at the moment no window is left.
#[gpui::test]
fn the_welcome_window_is_there_before_the_last_project_window_goes(cx: &mut TestAppContext) {
    let dir = folder("last");
    let quits = isolate(cx, &dir);
    let shop = dir.join("shop");
    std::fs::create_dir_all(&shop).unwrap();
    let without_window = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = without_window.clone();
    let _closed = cx.update(|cx| {
        cx.on_window_closed(move |cx, _| {
            if cx.windows().is_empty() {
                seen.set(seen.get() + 1);
            }
        })
    });
    for by_button in [false, true] {
        cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&shop, cx))
            .unwrap();
        cx.run_until_parked();
        assert!(welcome(cx).is_none(), "the project's window replaces it");
        let window = cx.update(opened_windows)[0];
        if by_button {
            let mut vcx = gpui::VisualTestContext::from_window(window, cx);
            if vcx.simulate_close() {
                vcx.update(|window, _| window.remove_window());
            }
        } else {
            let bench = window.downcast::<ferris_idea_workbench::WorkbenchView>();
            bench
                .expect("a project window")
                .update(cx, |b, window, cx| {
                    b.menu_action("CloseProject", window, cx)
                })
                .unwrap();
        }
        cx.run_until_parked();
        assert!(cx.update(opened_windows).is_empty(), "{by_button}");
        assert!(welcome(cx).is_some(), "the close button: {by_button}");
        assert_eq!(without_window.get(), 0, "the close button: {by_button}");
    }
    assert_eq!(quits.0.get(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
