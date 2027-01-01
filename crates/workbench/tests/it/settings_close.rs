//! Leaving Settings by mouse alone and by keyboard alone (`SPEC-0388` AK-16, behaviours 1, 1a): the
//! close button, clicks beside the dialog, and a focus that went to the window below. The dialog
//! has settings files of its own; nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{self, Rect, Role};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, WelcomeView};
use ferris_idea_workbench::{KeyZone, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

const CLOSE: &str = "settings-close";
/// The button of the Project tool window in the left stripe, which lies beside the dialog.
const PROJECT: &str = "stripe-project";

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Throwaway files for the settings, the theme and the keymap, and a project with one file.
fn folder(tag: &str, cx: &mut TestAppContext) -> Folder {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-settings-close-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), "one\ntwo\n").unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(ferris_idea_workbench::keymaps::UserKeymapFile(
            dir.join("keymaps/FerrisIDEA.toml"),
        ));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(WelcomePluginsDir(dir.join("plugins")));
    });
    Folder(dir)
}

fn window<'a>(
    dir: &Folder,
    cx: &'a mut TestAppContext,
) -> (Entity<WorkbenchView>, &'a mut VisualTestContext) {
    let root = dir.0.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

fn open(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::SystemSettings, window, cx)
    });
    cx.run_until_parked();
    assert!(is_open(bench, cx));
}

fn is_open(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, _| b.settings_open())
}

fn zone(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> KeyZone {
    let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
    view.read_with(cx, |v, _| v.key_zone())
}

fn project_shown(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Project))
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

fn keys(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

#[gpui::test]
fn the_close_button_works_by_mouse_and_by_keyboard(cx: &mut TestAppContext) {
    let dir = folder("button", cx);
    let (bench, cx) = window(&dir, cx);

    open(&bench, cx);
    let (at, role, name, _) = node(CLOSE, cx).expect("a close button");
    assert_eq!((role, name.is_empty()), (Role::Button, false));
    assert!(at.w >= 28. && at.h >= 28., "{at:?}");
    click(CLOSE, cx);
    assert!(!is_open(&bench, cx), "the mouse closes it");

    for press in ["enter", "space"] {
        open(&bench, cx);
        for _ in 0..8 {
            if zone(&bench, cx) == KeyZone::Close {
                break;
            }
            keys("tab", cx);
        }
        assert_eq!(zone(&bench, cx), KeyZone::Close, "Tab reaches the button");
        // Another key on it does nothing.
        keys("down", cx);
        assert!(is_open(&bench, cx));
        keys(press, cx);
        assert!(!is_open(&bench, cx), "{press} closes it");
    }
}

#[gpui::test]
fn a_click_beside_settings_reaches_nothing_and_loses_nothing(cx: &mut TestAppContext) {
    let dir = folder("beside", cx);
    let (bench, cx) = window(&dir, cx);
    // Without Settings the click does switch the Project tool window: the check below can fail.
    let before = project_shown(&bench, cx);
    click(PROJECT, cx);
    assert_ne!(project_shown(&bench, cx), before);
    click(PROJECT, cx);
    assert_eq!(project_shown(&bench, cx), before);

    // Then Escape: the first one clears the typed search, the second one closes.
    open(&bench, cx);
    keys("tab", cx);
    while zone(&bench, cx) != KeyZone::Search {
        keys("tab", cx);
    }
    cx.simulate_input("font");
    click(PROJECT, cx);
    assert_eq!(project_shown(&bench, cx), before, "nothing below moved");
    assert!(is_open(&bench, cx), "the click does not close Settings");
    assert_eq!(node("settings-search", cx).unwrap().3, "font");
    keys("escape", cx);
    assert!(is_open(&bench, cx));
    assert_eq!(node("settings-search", cx).unwrap().3, "");
    keys("escape", cx);
    assert!(!is_open(&bench, cx), "Escape works after the click");

    // Then the close button.
    open(&bench, cx);
    click(PROJECT, cx);
    click(CLOSE, cx);
    assert!(!is_open(&bench, cx));
    assert_eq!(project_shown(&bench, cx), before);
}

#[gpui::test]
fn the_keys_stay_with_settings_when_the_focus_went_below(cx: &mut TestAppContext) {
    let dir = folder("focus", cx);
    let (bench, cx) = window(&dir, cx);
    let file = dir.0.join("project/a.txt");
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    let before = project_shown(&bench, cx);
    // The shortcut works without Settings.
    keys("cmd-1", cx);
    let after = project_shown(&bench, cx);
    if after == before {
        // The first press only gave the shown tool window the focus.
        keys("cmd-1", cx);
        assert_ne!(project_shown(&bench, cx), before);
    }
    let before = project_shown(&bench, cx);

    open(&bench, cx);
    keys("cmd-1", cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateProjectToolWindow", window, cx)
    });
    cx.run_until_parked();
    assert_eq!(project_shown(&bench, cx), before, "the window below waits");

    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.run_until_parked();
    keys("escape", cx);
    assert!(!is_open(&bench, cx), "Escape closes Settings from anywhere");
}

#[gpui::test]
fn settings_over_the_welcome_window(cx: &mut TestAppContext) {
    let dir = folder("welcome", cx);
    cx.update(|cx| {
        cx.set_global(ferris_idea_workbench::project_windows::RecentProjectsFile(
            dir.0.join("recent-projects"),
        ))
    });
    let window = cx.add_window(|_, cx| WelcomeView::new(cx));
    let view = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    let shown =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.settings_dialog().is_some());
    for by_mouse in [true, false] {
        view.update_in(cx, |v, window, cx| {
            v.open_settings(Page::SystemSettings, window, cx)
        });
        cx.run_until_parked();
        // The corner of the window lies beside the dialog.
        cx.simulate_click(point(px(6.), px(740.)), Modifiers::none());
        cx.run_until_parked();
        assert!(shown(cx));
        if by_mouse {
            click(CLOSE, cx);
        } else {
            keys("escape", cx);
        }
        assert!(!shown(cx), "by mouse: {by_mouse}");
    }
}

/// Behaviours 71 and 72: what has the keys in the dialog is told to screen readers, whatever lies
/// below it. The empty editor is smaller than the dialog and holds its close button too; it is not
/// the button's parent.
#[gpui::test]
fn the_buttons_of_the_dialog_are_its_own(cx: &mut TestAppContext) {
    let dir = folder("its-own", cx);
    let (bench, cx) = window(&dir, cx);
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    open(&bench, cx);
    let told = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let below = tree.iter().any(|n| n.test_id() == Some("editor-empty"));
            assert!(below, "the empty editor is below the dialog");
            tree.announced()
                .and_then(|n| n.test_id().map(str::to_owned))
        })
    };
    for _ in 0..6 {
        if zone(&bench, cx) != KeyZone::Close {
            cx.simulate_keystrokes("shift-tab");
        }
    }
    assert_eq!(zone(&bench, cx), KeyZone::Close);
    assert_eq!(told(cx).as_deref(), Some(CLOSE));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        // Painted after the dialog: the gear button of the toolbar comes before it.
        let inside: Vec<_> = tree
            .iter()
            .skip_while(|n| n.test_id() != Some("settings-dialog"))
            .skip(1)
            .filter(|n| n.test_id().is_some_and(|id| id.starts_with("settings-")))
            .collect();
        assert!(inside.len() > 20, "{}", inside.len());
        for n in inside {
            let mut up = n.parent;
            while let Some(p) = up.and_then(|p| tree.get(p)) {
                if p.test_id() == Some("settings-dialog") {
                    break;
                }
                up = p.parent;
            }
            let name = n.test_id();
            assert!(up.is_some(), "{name:?} is not in the dialog");
        }
    });
}
