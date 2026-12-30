//! Names and keys under the buttons of the side bars, words in the header and their switch
//! (`SPEC-0061` v28 behaviours 75 to 77, AK-49 to AK-51). The real font, German and the zoom are in
//! `crates/app/tests/button_names.rs`: here every letter has the same width.

#![cfg(target_os = "macos")]

use std::path::Path;

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::Area;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use ferris_idea_workbench::semantics::{self, Rect, Role};

use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{Bench, keys, open, typed, workspace};

const SWITCH: &str = "FerrisIDEA.ButtonNames";

/// A window with settings of its own: these tests switch some.
fn window(root: &Path, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(root.join(".settings.toml")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    crate::db_refactor_retest::window(root, cx)
}

/// The described buttons whose test id starts with `prefix`: id, name, bounds.
fn drawn(cx: &mut VisualTestContext, prefix: &str) -> Vec<(String, String, Rect)> {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
        let said = tree.iter().filter(|n| {
            matches!(n.role(), Role::Button | Role::Switch | Role::MenuItem)
                && n.test_id().is_some_and(|id| id.starts_with(prefix))
        });
        said.map(|n| {
            let id = n.test_id().unwrap_or_default().to_owned();
            (id, n.name().unwrap_or_default().to_owned(), n.bounds())
        })
        .collect()
    })
}

fn one(cx: &mut VisualTestContext, id: &str) -> Option<(String, Rect)> {
    let mut found = drawn(cx, id);
    found.retain(|(i, ..)| i == id);
    assert!(found.len() < 2, "{id} is said {} times", found.len());
    found.pop().map(|(_, name, at)| (name, at))
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let (_, r) = one(cx, id).unwrap_or_else(|| panic!("{id} is not drawn"));
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// Presses and releases `key`: the toolkit presses the focused button on the release.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

fn action(bench: &Bench, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

/// Goes on with the key of the next area until `area` has the focus.
fn to_area(bench: &Bench, cx: &mut VisualTestContext, area: Area) {
    for _ in 0..12 {
        cx.run_until_parked();
        if bench.update_in(cx, |b, window, cx| b.focused_area(window, cx)) == Some(area) {
            return;
        }
        keys(cx, "alt-f6");
    }
    panic!("{area:?} is not reached");
}

fn bar_width(bench: &Bench, cx: &mut VisualTestContext) -> f32 {
    drawn(cx, "stripe-");
    let painted = bench.read_with(cx, |b, _| b.painted_frame());
    painted.iter().find(|(n, _)| *n == "stripe").unwrap().1.w
}

/// AK-49 and AK-51: on by default, said once, and as before with the switch off.
#[gpui::test]
fn names_are_on_and_the_switch_brings_the_icons_back(cx: &mut TestAppContext) {
    let root = workspace("button-names", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    let on = |cx: &mut VisualTestContext| {
        assert_eq!(bar_width(&bench, cx), 52.);
        for w in [ToolWindow::Project, ToolWindow::Git, ToolWindow::AiChat] {
            let id = format!("stripe-{}", w.id());
            let (name, at) = one(cx, &id).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(name, w.title());
            // Icon, name and key stand below each other.
            assert!(at.h >= 20. + 2. * 13., "{id}: {at:?}");
        }
        let (name, save) = one(cx, "save-button").expect("Save is in the header");
        assert_eq!(name, "Save");
        assert!(save.w > 50., "with its word: {save:?}");
        assert!(one(cx, "run-button").expect("Run").1.w > 40.);
    };
    let off = |cx: &mut VisualTestContext| {
        assert_eq!(bar_width(&bench, cx), 37.);
        let (name, at) = one(cx, "stripe-project").expect("Project");
        assert_eq!((name.as_str(), at.w, at.h), ("Project", 30., 30.));
        assert!(one(cx, "save-button").is_none(), "no new button");
        let (name, run) = one(cx, "run-button").expect("Run");
        assert_eq!((name.as_str(), run.w), ("Run", 30.));
    };
    on(cx);
    action(&bench, cx, SWITCH);
    off(cx);
    let saved = std::fs::read_to_string(root.join(".settings.toml")).unwrap();
    assert!(saved.contains("button_names = false"), "{saved}");
    action(&bench, cx, SWITCH);
    on(cx);
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-51: the row in Settings › Appearance, by Return, by Space and by mouse; the language below it
/// stays as it is.
#[gpui::test]
fn the_row_in_the_settings_switches_them(cx: &mut TestAppContext) {
    let root = workspace("button-row", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(
            ferris_idea_workbench::settings_model::Page::Appearance,
            window,
            cx,
        )
    });
    cx.run_until_parked();
    let dialog = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
    let row = ferris_idea_workbench::palette::ThemeId::ALL.len() + 4;
    dialog.update_in(cx, |v, window, cx| {
        v.select_row(row, cx);
        window.focus(&v.focus(), cx);
    });
    let language = dialog.read_with(cx, |v, _| v.ide().appearance.language.clone());
    let mut names = true;
    for key in ["enter", "space", "mouse"] {
        if key == "mouse" {
            let id = format!("settings-theme-{row}");
            semantics::set_consumer(semantics::Consumer::SelfTest, true);
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let r = cx.update(|window, _| {
                let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
                let node = tree.iter().find(|n| n.test_id() == Some(&id));
                node.map(|n| n.bounds())
            });
            let r = r.expect("the row is described");
            cx.simulate_click(point(px(r.x + 8.), px(r.y + r.h / 2.)), Modifiers::none());
            cx.run_until_parked();
        } else {
            keys(cx, key);
        }
        names = !names;
        let now = dialog.read_with(cx, |v, _| v.ide().appearance.clone());
        assert_eq!(now.button_names, names, "{key}");
        assert_eq!(now.language, language, "{key}");
        let width = if names { 52. } else { 37. };
        assert_eq!(bar_width(&bench, cx), width, "at once: {key}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-49: Save by mouse and by keyboard.
#[gpui::test]
fn save_in_the_header_saves(cx: &mut TestAppContext) {
    let root = workspace("button-save", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    let file = root.join("a.txt");
    open(&bench, cx, &file);
    typed(cx, "x");
    click(cx, "save-button");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "xone\n");
    typed(cx, "y");
    to_area(&bench, cx, Area::Header);
    // The stops before it: the overview and the project, no branch here.
    keys(cx, "tab");
    keys(cx, "tab");
    press(cx, "enter");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "xyone\n");
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-50: what does not fit stands under "…" of its bar, by keyboard and by mouse.
#[gpui::test]
fn what_does_not_fit_is_under_more(cx: &mut TestAppContext) {
    let root = workspace(
        "button-more",
        &[("a.txt", "one\n"), ("pom.xml", "<project/>")],
    );
    let (bench, cx) = window(&root, cx);
    let _editor = open(&bench, cx, &root.join("a.txt"));
    let all = drawn(cx, "stripe-");
    assert!(all.iter().all(|(id, ..)| id != "stripe-more-right"));
    let ids = |found: &[(String, String, Rect)]| -> Vec<String> {
        found.iter().map(|(id, ..)| id.clone()).collect()
    };
    let every = ids(&all);
    cx.simulate_resize(gpui::size(px(1100.), px(300.)));
    let small = drawn(cx, "stripe-");
    let shown = ids(&small);
    let gone: Vec<&String> = every.iter().filter(|id| !shown.contains(id)).collect();
    assert!(gone.len() > 2, "{gone:?}");
    // Nothing is cut or covered.
    let painted = bench.read_with(cx, |b, _| b.painted_frame());
    let foot = painted.iter().find(|(n, _)| *n == "status").unwrap().1.y;
    for (i, (id, _, a)) in small.iter().enumerate() {
        assert!(
            a.y >= 40. && a.y + a.h <= foot + 0.5,
            "{id}: {a:?} above {foot}"
        );
        for (other, _, b) in &small[i + 1..] {
            let over = a.intersect(b).is_some_and(|r| r.w > 0.1 && r.h > 0.1);
            assert!(!over, "{id} {a:?} over {other} {b:?}");
        }
    }
    assert!(shown.contains(&"stripe-more".to_owned()));
    assert!(shown.contains(&"stripe-more-right".to_owned()));
    // The shown window keeps its button, the first one too.
    assert!(shown.contains(&"stripe-project".to_owned()), "{shown:?}");

    // By keyboard: to each bar, to its "…", down to a hidden window, Return.
    let is_open = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        bench.read_with(cx, |b, _| b.more_tool_windows_open())
    };
    let is_shown = |cx: &mut VisualTestContext, w| {
        cx.run_until_parked();
        bench.read_with(cx, |b, _| b.tool_window_shown(w))
    };
    for (area, more, wanted) in [
        (Area::LeftBar, "stripe-more", ToolWindow::Terminal),
        (Area::RightBar, "stripe-more-right", ToolWindow::Database),
    ] {
        let button = format!("stripe-{}", wanted.id());
        assert!(!shown.contains(&button), "{button} does not fit");
        to_area(&bench, cx, area);
        let bar = drawn(cx, "stripe-");
        let x = bar.iter().find(|(id, ..)| id == more).expect(more).2.x;
        let same = bar.iter().filter(|(_, _, r)| (r.x - x).abs() < 20.);
        for _ in 0..same.clone().position(|(id, ..)| id == more).unwrap() {
            keys(cx, "tab");
        }
        press(cx, "enter");
        assert!(is_open(cx), "{more} by keyboard");
        // Return with no row marked closes it, and does not open it again on the way up.
        press(cx, "enter");
        assert!(!is_open(cx), "{more} closed by keyboard");
        press(cx, "space");
        assert!(is_open(cx), "{more} by keyboard again");
        let listed = bench.read_with(cx, |b, _| b.more_tool_windows_listed());
        assert_eq!(drawn(cx, "more-tool-window-").len(), listed.len());
        let at = listed.iter().position(|w| *w == wanted).expect("listed");
        for _ in 0..=at {
            keys(cx, "down");
        }
        press(cx, "enter");
        assert!(!is_open(cx));
        assert!(is_shown(cx, wanted), "{wanted:?} by keyboard");
        // A shown window has its button, and the way back is the same.
        assert!(one(cx, &button).is_some(), "{button} while it is shown");
        action(&bench, cx, wanted.action());
        assert!(!is_shown(cx, wanted));
    }
    // By mouse, and Escape closes the list alone.
    click(cx, "stripe-more-right");
    keys(cx, "escape");
    assert!(!is_open(cx));
    click(cx, "stripe-more-right");
    click(cx, "more-tool-window-database");
    assert!(is_shown(cx, ToolWindow::Database), "by mouse");
    let _ = std::fs::remove_dir_all(&root);
}
