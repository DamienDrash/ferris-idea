//! Protected branches and Shell path apply when their field is left, and text that is not applied
//! says so (`SPEC-0129` v13 behaviour 6, AK-16; `SPEC-0388` behaviour 17). The settings file is the
//! test's own.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_core::load_ide_settings;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{self, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{self, Rect, Role};
use ferris_idea_workbench::settings_model::Page;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

const BRANCHES: &str = "settings-protected-branches";
const NOT_APPLIED: &str = "settings-unsaved-Protected branches";

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn window<'a>(
    tag: &str,
    cx: &'a mut TestAppContext,
) -> (Folder, Entity<WorkbenchView>, &'a mut VisualTestContext) {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-settings-text-rows-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(ferris_idea_workbench::keymaps::UserKeymapFile(
            dir.join("keymaps/FerrisIDEA.toml"),
        ));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        appearance::apply_saved_settings(cx);
    });
    let root = dir.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    // The window the keys go to is the active one, as on screen.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (Folder(dir), bench, cx)
}

/// Bounds, role, name and value of the node `id`.
fn node(id: &str, cx: &mut VisualTestContext) -> Option<(Rect, Role, String, String)> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        Some((
            n.bounds(),
            n.role(),
            n.name().unwrap_or_default().to_owned(),
            n.raw_value().unwrap_or_default().to_owned(),
        ))
    })
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let r = node(id, cx)
        .unwrap_or_else(|| panic!("{id} is not drawn"))
        .0;
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn open(bench: &Entity<WorkbenchView>, page: Page, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| b.open_settings(page, window, cx));
    cx.run_until_parked();
}

/// The branches in the file.
fn saved(dir: &Folder) -> String {
    load_ide_settings(&dir.0.join("settings.toml"))
        .vcs
        .protected_branches
}

/// Clicks the field, replaces its text by `text` as a person types it, and checks that it is
/// marked and not in the file.
fn type_branches(dir: &Folder, text: &str, cx: &mut VisualTestContext) {
    let before = saved(dir);
    click(BRANCHES, cx);
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input(text);
    cx.run_until_parked();
    let mark = node(NOT_APPLIED, cx).expect("typed text is marked");
    assert_eq!(mark.1, Role::Status);
    assert_eq!(mark.2, "Protected branches not applied");
    assert_eq!(saved(dir), before, "not saved while typing");
}

/// Tab, a click into another field, another page and the close button apply; Escape restores.
#[gpui::test]
fn leaving_protected_branches_applies_them(cx: &mut TestAppContext) {
    let (dir, bench, cx) = window("branches", cx);
    open(&bench, Page::VersionControl, cx);

    type_branches(&dir, "main, release/*", cx);
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(saved(&dir), "main, release/*");
    assert!(node(NOT_APPLIED, cx).is_none(), "the mark is gone");

    type_branches(&dir, "main", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(saved(&dir), "main, release/*");
    assert_eq!(node(BRANCHES, cx).unwrap().3, "main, release/*");
    assert!(node(NOT_APPLIED, cx).is_none());

    // A click into another field.
    type_branches(&dir, "main, two", cx);
    click("settings-search", cx);
    assert_eq!(saved(&dir), "main, two");

    let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
    type_branches(&dir, "main, three", cx);
    view.update_in(cx, |v, _, cx| v.show(Page::Font, cx));
    cx.run_until_parked();
    assert_eq!(saved(&dir), "main, three");

    view.update_in(cx, |v, _, cx| v.show(Page::VersionControl, cx));
    type_branches(&dir, "main, four", cx);
    click("settings-close", cx);
    assert!(!bench.read_with(cx, |b, _| b.settings_open()));
    assert_eq!(saved(&dir), "main, four");
}

/// Another program in front is no leaving: the half-typed text stays, marked and not applied, and
/// applies when the person comes back and leaves the field.
#[gpui::test]
fn another_program_in_front_applies_nothing(cx: &mut TestAppContext) {
    let (dir, bench, cx) = window("away", cx);
    open(&bench, Page::VersionControl, cx);
    let before = saved(&dir);
    type_branches(&dir, "main, rel", cx);
    cx.deactivate_window();
    cx.run_until_parked();
    assert!(!cx.update(|window, _| window.is_window_active()));
    assert_eq!(saved(&dir), before);
    assert!(node(NOT_APPLIED, cx).is_some(), "still marked");
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert_eq!(saved(&dir), before);
    cx.simulate_input("ease/*");
    click("settings-search", cx);
    assert_eq!(saved(&dir), "main, release/*");
    assert!(node(NOT_APPLIED, cx).is_none());
}

/// Shell path: the same rule.
#[gpui::test]
fn leaving_the_shell_path_applies_it(cx: &mut TestAppContext) {
    let (dir, bench, cx) = window("shell", cx);
    open(&bench, Page::Terminal, cx);
    let shell = || {
        load_ide_settings(&dir.0.join("settings.toml"))
            .terminal
            .shell
    };
    let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
    for (key, expected) in [("tab", "/bin/bash"), ("escape", "/bin/bash")] {
        view.update_in(cx, |v, window, cx| v.focus_shell(window, cx));
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input(if key == "tab" {
            "/bin/bash"
        } else {
            "/bin/zsh"
        });
        cx.run_until_parked();
        assert!(node("settings-unsaved-Shell path", cx).is_some());
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert_eq!(shell().as_deref(), Some(expected), "{key}");
        assert_eq!(view.read_with(cx, |v, cx| v.shell_text(cx)), expected);
        assert!(node("settings-unsaved-Shell path", cx).is_none());
    }
}

/// From the page list, → and Enter go into the one field of Terminal: a path typed there is no
/// search (`SPEC-0388` behaviour 67).
#[gpui::test]
fn a_path_typed_after_the_page_list_is_in_the_field(cx: &mut TestAppContext) {
    let (_dir, bench, cx) = window("shell-from-list", cx);
    for key in ["right", "enter"] {
        open(&bench, Page::Terminal, cx);
        let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
        click("settings-page-Terminal", cx);
        cx.simulate_keystrokes(key);
        cx.simulate_keystrokes("cmd-a");
        let path = format!("/bin/{key}");
        cx.simulate_input(&path);
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, cx| v.shell_text(cx)), path);
        assert_eq!(node("settings-search", cx).unwrap().3, "", "no search");
        cx.simulate_keystrokes("escape");
    }
}
