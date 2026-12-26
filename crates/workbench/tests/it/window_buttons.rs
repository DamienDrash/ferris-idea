//! Window checks of the buttons a window draws where nobody draws a title bar (`SPEC-0061` AK-39
//! and AK-40): Windows over the project window, a Wayland desktop without decorations over every
//! window. `DrawnButtons` switches them on, so the checks run on macOS too. That the system moves,
//! maximises and snaps the window by the named areas shows only on Windows (by hand).

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::project_windows::{
    QuitsInHarness, RecentProjectsFile, close_button_closes_the_project, register_window,
};
use ferris_idea_workbench::semantics::{self, Rect};
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, show, welcome_window};
use ferris_idea_workbench::window_buttons::{DrawnButtons, Missing};
use ferris_idea_workbench::window_menu::InWindow;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

fn folder(tag: &str, missing: Option<Missing>, cx: &mut TestAppContext) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-buttons-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(dir.join("project/notes.txt"), "one\n").unwrap();
    let dir = dir.canonicalize().unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let d = dir.clone();
    cx.update(move |cx| {
        if let Some(missing) = missing {
            cx.set_global(DrawnButtons(missing));
            cx.set_global(InWindow(true));
        }
        cx.set_global(IdeSettingsFile(d.join("settings.toml")));
        cx.set_global(ThemeFile(d.join("theme")));
        cx.set_global(UserKeymapFile(d.join("keymap.toml")));
        cx.set_global(RecentProjectsFile(d.join("recent-projects")));
        cx.set_global(WelcomePluginsDir(d.join("plugins")));
        cx.set_global(QuitsInHarness::default());
    });
    dir
}

fn window(
    dir: &std::path::Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = dir.join("project");
    let file = root.join("notes.txt");
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    cx.update(|cx| register_window(&root, window.into(), cx));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    cx.update(|window, cx| close_button_closes_the_project(&bench, window, cx));
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    (bench, cx)
}

fn place(id: &str, cx: &mut VisualTestContext) -> Option<Rect> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        n.visible_bounds
    })
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let r = place(id, cx).unwrap_or_else(|| panic!("{id} is not to be seen"));
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

const BUTTONS: [&str; 3] = ["window-minimize", "window-maximize", "window-close"];

/// AK-39: the three buttons fill the right end of the top bar in Windows' order, also in a narrow
/// window and over Settings; run controls and the menu names end before them.
#[gpui::test]
fn the_buttons_stand_at_the_right_end(cx: &mut TestAppContext) {
    let dir = folder("place", Some(Missing::Toolbar), cx);
    let (bench, cx) = window(&dir, cx);
    for width in [1372., 480.] {
        cx.simulate_resize(size(px(width), px(600.)));
        let left = width - 3. * 46.;
        for (i, id) in BUTTONS.into_iter().enumerate() {
            let r = place(id, cx).expect(id);
            assert_eq!((r.x, r.y, r.w), (left + 46. * i as f32, 0., 46.), "{id}");
        }
        if let Some(search) = place("search-everywhere-button", cx) {
            assert!(search.x + search.w <= left, "{search:?} at {width}");
        }
        click("main-menu-button", cx);
        for (name, _) in ferris_idea_ui::menus::MENUS {
            let r = place(&format!("main-menu-{name}"), cx).expect(name);
            assert!(r.x + r.w <= left, "{name} at {width}");
        }
        cx.simulate_keystrokes("escape escape");
    }
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ShowSettings", window, cx)
    });
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.drawn_question().is_none()));
    cx.simulate_resize(size(px(1372.), px(860.)));
    click("window-close", cx);
    assert!(
        cx.windows().is_empty(),
        "Close works beside an open Settings dialog"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-39: Close asks about running work and unsaved text as the system's close button does; the
/// window stays until the answer.
#[gpui::test]
fn close_asks_as_the_system_button_does(cx: &mut TestAppContext) {
    let dir = folder("close", Some(Missing::Toolbar), cx);
    let (bench, cx) = window(&dir, cx);
    cx.simulate_input("new ");
    click("window-close", cx);
    assert!(
        bench.read_with(cx, |b, _| b.drawn_question().is_some()),
        "the question about the unsaved text"
    );
    assert_eq!(cx.windows().len(), 1, "the window waits for the answer");
    let file = dir.join("project/notes.txt");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-40: the Welcome window gets a title bar with the buttons only where nobody draws one.
#[gpui::test]
fn the_welcome_window_has_a_title_bar_without_decorations(cx: &mut TestAppContext) {
    let dir = folder("welcome", Some(Missing::Everywhere), cx);
    cx.update(show);
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    let close = place("window-close", cx).unwrap();
    let menu = place("main-menu-button", cx).unwrap();
    assert!(close.y == 0. && menu.y >= close.h, "{close:?} {menu:?}");
    cx.update(|window, cx| {
        cx.set_global(DrawnButtons(Missing::Toolbar));
        window.refresh();
    });
    assert!(
        place("window-close", cx).is_none(),
        "Windows draws this window's title bar itself"
    );
    cx.update(|window, cx| {
        cx.set_global(DrawnButtons(Missing::Everywhere));
        window.refresh();
    });
    click("window-close", cx);
    assert!(cx.windows().is_empty(), "closed");
    let _ = std::fs::remove_dir_all(&dir);
}

/// macOS keeps its own buttons.
#[gpui::test]
fn macos_draws_no_buttons(cx: &mut TestAppContext) {
    let dir = folder("macos", None, cx);
    let (_bench, cx) = window(&dir, cx);
    for id in BUTTONS {
        assert!(place(id, cx).is_none(), "{id}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
