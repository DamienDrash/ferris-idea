//! Window checks of the main menu drawn in the window (`SPEC-0124` AK-24 to AK-27), as Linux and
//! Windows show it. `InWindow` switches it on, so the checks run on macOS too. Nothing is drawn on
//! a screen.

#![cfg(target_os = "macos")]

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ferris_idea_ui::menus::MENUS;
use ferris_idea_ui::window_layouts::{Arrangement, Layouts};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::drawn_prompt;
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::menu_bar::LayoutMenu;
use ferris_idea_workbench::project_windows::{QuitsInHarness, RecentProjectsFile};
use ferris_idea_workbench::semantics::{self, Rect};
use ferris_idea_workbench::trust_model;
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, show, welcome_window};
use ferris_idea_workbench::window_menu::InWindow;
use gpui::{Entity, Modifiers, PromptLevel, TestAppContext, VisualTestContext, point, px, size};

/// A test's own folder and settings, with the menu in the window.
fn folder(tag: &str, cx: &mut TestAppContext) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-main-menu-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(dir.join("project/notes.txt"), "one\n").unwrap();
    let dir = dir.canonicalize().unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let d = dir.clone();
    cx.update(move |cx| {
        cx.set_global(InWindow(true));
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
    dir: &Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let root = dir.join("project");
    let file = root.join("notes.txt");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    cx.update(|window, _| window.activate_window());
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    (bench, cx)
}

/// What the semantic tree says of the element `id`.
struct Seen {
    whole: Rect,
    visible: Option<Rect>,
    enabled: bool,
    checked: Option<bool>,
    announced: bool,
}

fn seen(id: &str, cx: &mut VisualTestContext) -> Option<Seen> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        Some(Seen {
            whole: n.bounds(),
            visible: n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.),
            enabled: n.enabled(),
            checked: n.checked(),
            announced: tree.announced().is_some_and(|a| a.id == n.id),
        })
    })
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let r = seen(id, cx)
        .and_then(|s| s.visible)
        .unwrap_or_else(|| panic!("{id} is not to be seen"));
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn alt(down: bool, cx: &mut VisualTestContext) {
    cx.simulate_modifiers_change(Modifiers {
        alt: down,
        ..Modifiers::default()
    });
    cx.run_until_parked();
}

fn tap_alt(cx: &mut VisualTestContext) {
    alt(true, cx);
    alt(false, cx);
}

/// Presses `key` until `done`; a menu has fewer than 100 entries.
fn press_until(
    key: &str,
    cx: &mut VisualTestContext,
    done: impl Fn(&mut VisualTestContext) -> bool,
) {
    for _ in 0..100 {
        if done(cx) {
            return;
        }
        cx.simulate_keystrokes(key);
    }
    panic!("{key} never gets there");
}

fn chosen(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<String> {
    bench.read_with(cx, |b, cx| {
        b.window_menu()
            .map(|m| m.read(cx).chosen(cx))
            .unwrap_or_default()
    })
}

fn editor_focused(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    bench.update_in(cx, |b, window, cx| {
        let editor = b.active_editor_entity().unwrap();
        editor.read(cx).focus().is_focused(window)
    })
}

/// SPEC-0124 AK-24: with the mouse alone the button unfolds the menu names, and File › Save All
/// writes the file; the editor keeps the focus.
#[gpui::test]
fn the_mouse_saves_by_the_main_menu(cx: &mut TestAppContext) {
    let dir = folder("mouse", cx);
    let (bench, cx) = window(&dir, cx);
    cx.simulate_input("new ");
    let file = dir.join("project/notes.txt");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n");

    assert!(seen("main-menu-File", cx).is_none(), "folded at first");
    click("main-menu-button", cx);
    for (name, _) in MENUS {
        let s = seen(&format!("main-menu-{name}"), cx).expect(name);
        assert!(s.visible.is_some(), "{name}");
    }
    assert_eq!(chosen(&bench, cx), ["File"]);
    click("menu-Save All", cx);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "new one\n");
    assert!(chosen(&bench, cx).is_empty(), "closed");
    assert!(editor_focused(&bench, cx));

    // Another menu while one is open, a submenu, and a press beside it, which only closes it.
    click("main-menu-button", cx);
    let view = seen("main-menu-View", cx).unwrap().whole;
    let at = point(px(view.x + 4.), px(view.y + 4.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    click("menu-Tool Windows", cx);
    assert_eq!(chosen(&bench, cx), ["View", "Tool Windows"]);
    assert!(seen("menu-Terminal", cx).is_some());
    cx.simulate_click(point(px(1300.), px(800.)), Modifiers::default());
    assert!(chosen(&bench, cx).is_empty());
    assert!(editor_focused(&bench, cx));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-25: with the keyboard alone; Alt combinations and gestures stay what they are.
#[gpui::test]
fn alt_opens_it_and_the_keys_move_in_it(cx: &mut TestAppContext) {
    let dir = folder("keys", cx);
    let (bench, cx) = window(&dir, cx);
    cx.simulate_input("new ");

    tap_alt(cx);
    assert_eq!(chosen(&bench, cx), ["File"]);
    assert!(seen("main-menu-File", cx).unwrap().announced);
    // Keys go to the menu, not into the text.
    cx.simulate_keystrokes("x");
    cx.simulate_keystrokes("right down");
    let undo = chosen(&bench, cx);
    assert_eq!(undo[0], "Edit");
    assert!(undo[1].starts_with("Undo"), "{undo:?}");
    assert!(seen(&format!("menu-{}", undo[1]), cx).unwrap().announced);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let text = bench.read_with(cx, |b, cx| b.active_text(cx)).unwrap();
    assert_eq!(text, "one\n", "Undo ran in the editor");
    assert!(chosen(&bench, cx).is_empty());
    assert!(editor_focused(&bench, cx));

    // Submenus: in with →, out with ←; Escape closes one step at a time.
    tap_alt(cx);
    cx.simulate_keystrokes("right right down");
    press_until("down", cx, |cx| chosen(&bench, cx)[1] == "Tool Windows");
    cx.simulate_keystrokes("right");
    assert_eq!(chosen(&bench, cx), ["View", "Tool Windows", "Project"]);
    cx.simulate_keystrokes("left");
    assert_eq!(chosen(&bench, cx), ["View", "Tool Windows"]);
    cx.simulate_keystrokes("left");
    assert_eq!(chosen(&bench, cx)[0], "Edit");
    cx.simulate_keystrokes("escape");
    assert_eq!(chosen(&bench, cx), ["Edit"]);
    cx.simulate_keystrokes("escape");
    assert!(chosen(&bench, cx).is_empty());
    tap_alt(cx);
    tap_alt(cx);
    assert!(chosen(&bench, cx).is_empty(), "a second tap closes it");

    // Alt with a key or a press in between opens nothing.
    alt(true, cx);
    cx.simulate_keystrokes("alt-j");
    alt(false, cx);
    assert!(chosen(&bench, cx).is_empty());
    alt(true, cx);
    cx.simulate_click(
        point(px(700.), px(400.)),
        Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    );
    alt(false, cx);
    assert!(chosen(&bench, cx).is_empty());

    // Nothing opens under a dialog.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ShowSettings", window, cx)
    });
    cx.run_until_parked();
    tap_alt(cx);
    assert!(chosen(&bench, cx).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The menu asks the view for its dialogs when a key comes, so a key the view itself sends has to
/// arrive after the view's own work: Edit › Copy in the tree sends one, and so may any action.
#[gpui::test]
fn a_key_sent_by_the_view_reaches_the_open_menu(cx: &mut TestAppContext) {
    let dir = folder("sent", cx);
    let (bench, cx) = window(&dir, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateProjectToolWindow", window, cx)
    });
    cx.run_until_parked();
    tap_alt(cx);
    assert_eq!(chosen(&bench, cx), ["File"]);
    bench.update_in(cx, |b, window, cx| b.menu_action("$Copy", window, cx));
    cx.run_until_parked();
    assert_eq!(chosen(&bench, cx), ["File"], "the menu took the key");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-26: in a narrow and low window every name and the chosen item stay in it, and the
/// states of the layouts are shown.
#[gpui::test]
fn it_stays_inside_a_narrow_window(cx: &mut TestAppContext) {
    let dir = folder("narrow", cx);
    let (bench, cx) = window(&dir, cx);
    let (w, h) = (480., 360.);
    cx.simulate_resize(size(px(w), px(h)));
    let window = Rect::new(0., 0., w, h);
    tap_alt(cx);
    assert_eq!(chosen(&bench, cx), ["File"]);
    for (name, _) in MENUS {
        let s = seen(&format!("main-menu-{name}"), cx).expect(name);
        assert!(window.contains_rect(&s.whole), "{name}: {:?}", s.whole);
    }
    for (name, _) in MENUS {
        cx.simulate_keystrokes("up");
        let at = chosen(&bench, cx);
        assert_eq!(at[0], *name);
        let list = seen("main-menu-level-0", cx).unwrap().whole;
        assert!(window.contains_rect(&list), "{name}: {list:?}");
        let last = seen(&format!("menu-{}", at[1]), cx).unwrap();
        assert_eq!(last.visible, Some(last.whole), "{at:?} is in sight");
        cx.simulate_keystrokes("escape right");
    }

    let mut layouts = Layouts::default();
    let arrangement = Arrangement::new(&Default::default(), &[], None);
    layouts.save_new("Review", arrangement).unwrap();
    cx.update(|_, cx| cx.set_global(LayoutMenu(layouts.menu())));
    press_until("right", cx, |cx| chosen(&bench, cx)[0] == "Window");
    cx.simulate_keystrokes("down");
    press_until("down", cx, |cx| chosen(&bench, cx)[1] == "Layouts");
    cx.simulate_keystrokes("right down right");
    assert_eq!(
        chosen(&bench, cx),
        ["Window", "Layouts", "✓ Review", "Restore"]
    );
    let list = seen("main-menu-level-2", cx).unwrap().whole;
    assert!(window.contains_rect(&list), "{list:?}");
    assert!(!seen("menu-Delete…", cx).unwrap().enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The default layout is in use: it has the tick (AK-26).
#[gpui::test]
fn the_layout_in_use_is_ticked(cx: &mut TestAppContext) {
    let dir = folder("ticked", cx);
    let (bench, cx) = window(&dir, cx);
    cx.update(|_, cx| cx.set_global(LayoutMenu(Layouts::default().menu())));
    click("main-menu-button", cx);
    click("main-menu-Window", cx);
    click("menu-Layouts", cx);
    assert_eq!(chosen(&bench, cx), ["Window", "Layouts"]);
    let label = format!("menu-{}", ferris_idea_ui::window_layouts::DEFAULT_TITLE);
    assert_eq!(seen(&label, cx).unwrap().checked, Some(true));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-27: the Welcome window has the menu with what it can carry out.
#[gpui::test]
fn the_welcome_window_opens_settings_by_the_menu(cx: &mut TestAppContext) {
    let dir = folder("welcome", cx);
    cx.update(show);
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).unwrap();
    let view = handle.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    click("main-menu-button", cx);
    assert!(seen("menu-Open…", cx).is_some() && seen("menu-Exit", cx).is_some());
    assert!(seen("menu-Save All", cx).is_none(), "nothing to save here");
    assert!(seen("main-menu-Edit", cx).is_none());
    cx.simulate_keystrokes("escape escape");
    tap_alt(cx);
    cx.simulate_keystrokes("down");
    press_until("down", cx, |cx| {
        seen("menu-Settings…", cx).unwrap().announced
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.settings_dialog().is_some()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-30: in a low window a list starts under the names and scrolls, so the pointer that
/// opened it presses the name and not an entry.
#[gpui::test]
fn a_high_list_stays_under_the_names(cx: &mut TestAppContext) {
    let dir = folder("low", cx);
    let (bench, cx) = window(&dir, cx);
    cx.simulate_resize(size(px(1024.), px(700.)));
    cx.simulate_input("new ");
    let text = |cx: &mut VisualTestContext| bench.read_with(cx, |b, cx| b.active_text(cx)).unwrap();

    click("main-menu-button", cx);
    let name = seen("main-menu-Edit", cx).unwrap().whole;
    let at = point(px(name.x + name.w / 2.), px(name.y + name.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(chosen(&bench, cx), ["Edit"], "opened by the pointer");
    let list = seen("main-menu-level-0", cx).unwrap().whole;
    assert!(list.y >= name.y + name.h, "{list:?} under {name:?}");
    assert!(list.y + list.h <= 700., "{list:?}");
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(text(cx), "new one\n", "the press runs nothing");
    assert_eq!(chosen(&bench, cx), ["Edit"]);

    // The last entry by keys, then by the wheel and by the arrow under the list.
    cx.simulate_keystrokes("up");
    let last = format!("menu-{}", chosen(&bench, cx)[1]);
    let in_sight = |cx: &mut VisualTestContext| {
        seen(&last, cx).is_some_and(|s| s.visible.is_some_and(|v| v.h >= s.whole.h - 0.5))
    };
    assert!(in_sight(cx), "{last} by keys");
    assert!(seen("main-menu-more-up-0", cx).is_some());
    assert!(seen("main-menu-more-down-0", cx).is_none(), "the end");
    cx.simulate_keystrokes("home");
    assert!(!in_sight(cx), "the list is higher than its room");
    assert!(seen("main-menu-more-up-0", cx).is_none());
    assert!(seen("main-menu-more-down-0", cx).is_some());
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(list.x + 40.), px(list.y + 200.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-2000.))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    assert!(in_sight(cx), "{last} by the wheel");
    cx.simulate_keystrokes("home");
    for _ in 0..9 {
        if seen("main-menu-more-down-0", cx).is_some() {
            click("main-menu-more-down-0", cx);
        }
    }
    assert!(in_sight(cx), "{last} by the arrow");
    assert_eq!(text(cx), "new one\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-30: a submenu that opens over the pointer for want of room gets no press that was
/// meant for its parent.
#[gpui::test]
fn a_press_on_the_parent_runs_nothing_in_the_submenu(cx: &mut TestAppContext) {
    let dir = folder("parent", cx);
    let (bench, cx) = window(&dir, cx);
    cx.simulate_resize(size(px(480.), px(360.)));
    click("main-menu-button", cx);
    click("main-menu-View", cx);
    for x in [30., 110., 190.] {
        let list = seen("main-menu-level-0", cx).unwrap().whole;
        let row = seen("menu-Tool Windows", cx).unwrap().whole;
        cx.simulate_mouse_move(
            point(px(list.x + 60.), px(list.y + 5.)),
            None,
            Modifiers::default(),
        );
        let at = point(px(row.x + x), px(row.y + row.h / 2.));
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(chosen(&bench, cx), ["View", "Tool Windows"]);
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(chosen(&bench, cx), ["View", "Tool Windows"], "at {x}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Asks the trust question with its own answers; the slot gets the index of the one given.
fn ask_trust(cx: &mut VisualTestContext) -> Rc<Cell<Option<usize>>> {
    let answers = trust_model::answers(Path::new("/work/shop"), true);
    let buttons = trust_model::prompt_buttons(&answers);
    let reply = cx.update(|window, cx| {
        window.activate_window();
        window.prompt(PromptLevel::Warning, "Trust?", None, &buttons, cx)
    });
    let slot = Rc::new(Cell::new(None));
    let given = slot.clone();
    let wait = async move { given.set(reply.await.ok()) };
    cx.foreground_executor().spawn(wait).detach();
    cx.run_until_parked();
    cx.executor().advance_clock(drawn_prompt::SETTLE);
    slot
}

/// Every way to open the menu, with the real events.
fn try_to_open(cx: &mut VisualTestContext) {
    tap_alt(cx);
    alt(true, cx);
    cx.simulate_keystrokes("alt-f");
    alt(false, cx);
    let button = Rect::new(8., 8., 24., 24.);
    let at = seen("main-menu-button", cx).map_or(button, |s| s.whole);
    let at = point(px(at.x + at.w / 2.), px(at.y + at.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

/// SPEC-0124 AK-28: the trust question keeps the keyboard. Neither Alt nor the button opens the
/// menu behind it, an open menu closes, and Tab, Tab, Enter answer the question.
#[gpui::test]
fn a_question_keeps_the_keyboard(cx: &mut TestAppContext) {
    let dir = folder("question", cx);
    cx.update(|cx| cx.set_prompt_builder(drawn_prompt::renderer));
    let (bench, cx) = window(&dir, cx);
    for open_before in [false, true] {
        if open_before {
            tap_alt(cx);
            cx.simulate_keystrokes("down");
            assert_eq!(chosen(&bench, cx).len(), 2);
        }
        let answer = ask_trust(cx);
        assert!(chosen(&bench, cx).is_empty(), "the question closes it");
        try_to_open(cx);
        assert!(chosen(&bench, cx).is_empty(), "nothing opens behind it");
        assert!(seen("main-menu-File", cx).is_none());
        let focused = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| drawn_prompt::shown(window)?.read(cx).focused_answer())
        };
        let first = focused(cx).unwrap();
        cx.simulate_keystrokes("tab tab");
        let now = focused(cx).unwrap();
        assert_ne!(now, first, "Tab moves in the question");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(answer.get(), Some(now));
    }
    tap_alt(cx);
    assert_eq!(chosen(&bench, cx), ["File"], "free again");
    // An item chosen in the moment a question appears does not run any more.
    cx.simulate_keystrokes("escape");
    cx.simulate_input("new ");
    click("main-menu-button", cx);
    let save = seen("menu-Save All", cx).unwrap().whole;
    let at = point(px(save.x + 9.), px(save.y + 9.));
    cx.update(|window, cx| {
        window.defer(cx, |window, cx| {
            drop(window.prompt(PromptLevel::Info, "?", None, &["OK"], cx));
        });
    });
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
    let text = std::fs::read_to_string(dir.join("project/notes.txt")).unwrap();
    assert_eq!(text, "one\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-28: the same under the window's own dialogs and popups. That every one of them
/// counts is held by `workbench_dialog_keys`.
#[gpui::test]
fn nothing_opens_it_under_a_dialog_or_popup(cx: &mut TestAppContext) {
    let dir = folder("covered", cx);
    let (bench, cx) = window(&dir, cx);
    for (action, by_button) in [
        ("ShowSettings", true),
        ("GotoAction", false),
        ("GotoLine", false),
        ("RecentFiles", false),
        ("QuickChangeScheme", false),
        ("editRunConfigurations", true),
        ("ViewBreakpoints", true),
        ("Remote.JoinByLink", true),
    ] {
        tap_alt(cx);
        assert_eq!(chosen(&bench, cx), ["File"], "before {action}");
        bench.update_in(cx, |b, window, cx| b.menu_action(action, window, cx));
        cx.run_until_parked();
        assert!(bench.read_with(cx, |b, _| b.covered()), "{action} opens");
        assert!(chosen(&bench, cx).is_empty(), "{action} closes the menu");
        tap_alt(cx);
        assert!(chosen(&bench, cx).is_empty(), "Alt under {action}");
        // A press beside a popup closes the popup; a dialog stays and lets no press through.
        if by_button {
            try_to_open(cx);
            assert!(chosen(&bench, cx).is_empty(), "the button under {action}");
        }
        press_until("escape", cx, |cx| !bench.read_with(cx, |b, _| b.covered()));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0124 AK-29: Alt+Tab, a press before the window came to the front, and a change of the focus
/// between press and release are no tap.
#[gpui::test]
fn alt_counts_only_in_the_window_at_rest(cx: &mut TestAppContext) {
    let dir = folder("rest", cx);
    let (bench, cx) = window(&dir, cx);
    // Alt+Tab away: the release comes late or not at all.
    alt(true, cx);
    cx.deactivate_window();
    alt(false, cx);
    assert!(chosen(&bench, cx).is_empty(), "released outside");
    tap_alt(cx);
    assert!(chosen(&bench, cx).is_empty(), "in a window behind");
    // Alt+Tab back: pressed outside, released here.
    alt(true, cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    alt(false, cx);
    assert!(chosen(&bench, cx).is_empty(), "pressed outside");
    alt(true, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateProjectToolWindow", window, cx)
    });
    cx.run_until_parked();
    assert!(!editor_focused(&bench, cx));
    alt(false, cx);
    assert!(chosen(&bench, cx).is_empty(), "the focus moved");
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.run_until_parked();
    tap_alt(cx);
    assert_eq!(chosen(&bench, cx), ["File"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// macOS keeps its menu bar and gets no button.
#[gpui::test]
fn macos_has_no_menu_in_the_window(cx: &mut TestAppContext) {
    let dir = folder("macos", cx);
    cx.update(|cx| cx.remove_global::<InWindow>());
    let (bench, cx) = window(&dir, cx);
    assert!(bench.read_with(cx, |b, _| b.window_menu().is_none()));
    assert!(seen("main-menu-button", cx).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0075/AK-10: Optimize Imports in a Rust file by the main menu with the mouse alone and by
/// its key alone; the project has no Cargo file, so nothing is started.
#[gpui::test]
fn rust_imports_are_sorted_by_mouse_alone_and_by_key_alone(cx: &mut TestAppContext) {
    const SOURCE: &str = "use b::B;\nuse a::A;\n";
    let dir = folder("rust-imports", cx);
    let file = dir.join("project/lib.rs");
    std::fs::write(&file, SOURCE).unwrap();
    let (bench, cx) = window(&dir, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    let text = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            let editor = b.active_editor_entity().unwrap();
            editor.read(cx).state.buffer.text()
        })
    };
    let sorted = |cx: &mut VisualTestContext| {
        for _ in 0..600 {
            cx.run_until_parked();
            if text(cx) != SOURCE {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(text(cx), "use a::A;\nuse b::B;\n");
    };
    click("main-menu-button", cx);
    click("main-menu-Code", cx);
    click("menu-Optimize Imports", cx);
    sorted(cx);
    click("main-menu-button", cx);
    click("main-menu-Edit", cx);
    click("menu-Undo", cx);
    assert_eq!(text(cx), SOURCE);

    cx.simulate_keystrokes("ctrl-alt-o");
    sorted(cx);
    cx.simulate_keystrokes("cmd-z");
    cx.run_until_parked();
    assert_eq!(text(cx), SOURCE);
    let _ = std::fs::remove_dir_all(&dir);
}
