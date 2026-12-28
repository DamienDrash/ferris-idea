//! `SPEC-0061` v30 behaviour 61, AK-55: a double click on the empty part of the header asks for what
//! the system settings say, once; one on a control, or half on a control, does not. What the system
//! then does with the window needs a screen: the self-test group `title-bar-clicks`.

#![cfg(target_os = "macos")]

use std::cell::Cell;

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::semantics::{self, Rect};
use ferris_idea_workbench::title_bar::{EmptyClicks, register, register_empty};
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px, size,
};

thread_local! {
    static PRESSED: Cell<usize> = const { Cell::new(0) };
    static DOUBLE: Cell<usize> = const { Cell::new(0) };
}

fn window(cx: &mut TestAppContext) -> (std::path::PathBuf, &'static mut VisualTestContext) {
    register(|_| {});
    register_empty(EmptyClicks {
        pressed: |_| PRESSED.set(PRESSED.get() + 1),
        double_click: |_| DOUBLE.set(DOUBLE.get() + 1),
    });
    let dir = std::env::temp_dir().join(format!("ferris-idea-title-bar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let d = dir.clone();
    cx.update(move |cx| {
        cx.set_global(IdeSettingsFile(d.join("settings.toml")));
        cx.set_global(ThemeFile(d.join("theme")));
        cx.set_global(UserKeymapFile(d.join("keymap.toml")));
    });
    let root = dir.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    cx.run_until_parked();
    (dir, cx)
}

fn place(id: &str, cx: &mut VisualTestContext) -> Rect {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
        tree.iter()
            .find(|n| n.test_id() == Some(id))
            .and_then(|n| n.visible_bounds)
            .unwrap_or_else(|| panic!("{id} is not to be seen"))
    })
}

/// The `n`th click of a row of quick clicks at `position`.
fn click(position: Point<Pixels>, n: usize, cx: &mut VisualTestContext) {
    let modifiers = Modifiers::default();
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers,
        click_count: n,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers,
        click_count: n,
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_double_click_beside_the_controls_is_the_title_bars(cx: &mut TestAppContext) {
    let (dir, cx) = window(cx);
    let (project, run) = (place("project-widget", cx), place("run-widget", cx));
    let middle = px(run.y + run.h / 2.);
    let empty = point(px((project.x + project.w + run.x) / 2.), middle);
    // The last row of the header, below the strip that macOS takes for the title bar.
    let low = point(empty.x, px(run.y + run.h + 1.));
    let control = point(px(run.x + run.w / 2.), middle);

    click(empty, 1, cx);
    assert_eq!((PRESSED.take(), DOUBLE.take()), (1, 0), "one click");
    click(empty, 2, cx);
    assert_eq!((PRESSED.take(), DOUBLE.take()), (1, 1), "the second");
    click(empty, 3, cx);
    assert_eq!((PRESSED.take(), DOUBLE.take()), (1, 0), "a third");

    click(low, 1, cx);
    click(low, 2, cx);
    assert_eq!((PRESSED.take(), DOUBLE.take()), (2, 1), "at the lower edge");

    click(empty, 1, cx);
    click(control, 2, cx);
    assert_eq!((PRESSED.take(), DOUBLE.take()), (1, 0), "then on a control");
    cx.simulate_keystrokes("escape");

    click(control, 1, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click(empty, 2, cx);
    assert_eq!(
        (PRESSED.take(), DOUBLE.take()),
        (1, 0),
        "first on a control"
    );

    // Under the header.
    let under = point(empty.x, px(430.));
    click(under, 1, cx);
    click(under, 2, cx);
    assert_eq!((PRESSED.take(), DOUBLE.take()), (0, 0), "in the editor");
    let _ = std::fs::remove_dir_all(&dir);
}
