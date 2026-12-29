//! `SPEC-0061` v33 behaviour 82 (AK-59): a second click on a button closes the menu it opened,
//! a click on another button closes it and opens the other's, a click beside it only closes it. Every
//! step by the mouse, in a window of the test harness.

#![cfg(target_os = "macos")]

use std::path::Path;

use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

type Bench = Entity<WorkbenchView>;

fn window(root: &Path, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext) {
    ferris_idea_core::trust::trust_for_process(root);
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

/// The middle of what is drawn with this test id.
fn middle(cx: &mut VisualTestContext, id: &str) -> Option<gpui::Point<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let r = tree
            .iter()
            .filter(|n| n.test_id() == Some(id))
            .find_map(|n| n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.))?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    })
}

fn place(cx: &mut VisualTestContext, id: &str) -> gpui::Point<gpui::Pixels> {
    middle(cx, id).unwrap_or_else(|| panic!("{id} is not drawn"))
}

fn click_at(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_click(at, Modifiers::none());
}

/// In the lower left corner of the window, where nothing is to be clicked.
fn click_beside(cx: &mut VisualTestContext) {
    click_at(cx, point(px(2.), px(858.)));
}

fn open(cx: &mut VisualTestContext, menu: &str) -> bool {
    middle(cx, menu).is_some()
}

/// What a click on `button` and then on it again, beside it and on `other` does wrong.
fn faults(
    cx: &mut VisualTestContext,
    (button, menu): (&str, &str),
    (other, others): (&str, &str),
) -> Vec<String> {
    // An open menu's button has no tooltip and no mark: the places are taken before.
    let (at, other_at) = (place(cx, button), place(cx, other));
    let mut wrong = Vec::new();
    let mut check = |cx: &mut VisualTestContext, what: &str, menu: &str, wanted: bool| {
        if open(cx, menu) != wanted {
            wrong.push(format!("{button}: {what}: {menu} open is {}", !wanted));
        }
    };
    for round in ["first", "second"] {
        click_at(cx, at);
        check(cx, &format!("{round} time opened"), menu, true);
        click_at(cx, at);
        check(cx, &format!("{round} time clicked again"), menu, false);
        if open(cx, menu) {
            // So that one fault does not hide the next one.
            click_beside(cx);
        }
    }
    click_at(cx, at);
    click_beside(cx);
    check(cx, "clicked beside it", menu, false);
    click_at(cx, at);
    click_at(cx, other_at);
    check(cx, &format!("then {other}"), menu, false);
    check(cx, &format!("then {other}"), others, true);
    click_at(cx, other_at);
    check(cx, &format!("{other} clicked again"), others, false);
    // A fault here leaves nothing open for the next button.
    click_beside(cx);
    wrong
}

const GEAR: (&str, &str) = ("settings-button", "settings-menu");
const RUN_MORE: (&str, &str) = ("run-more", "run-more-menu");

/// The buttons of the window with nothing special open: the header, its popups, the side bar, a tool
/// window's header.
#[gpui::test]
fn header_side_bar_and_tool_window_buttons(cx: &mut TestAppContext) {
    let Some(root) = super::chords_in_text_inputs::workspace("menus-close") else {
        return;
    };
    // Without a configuration the run widget has no list to open.
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"serve\"\ncommand = [\"echo\", \"1\"]\n",
    )
    .unwrap();
    let (_, cx) = window(&root, cx);
    let mut wrong = Vec::new();
    for (kind, other) in [
        (GEAR, RUN_MORE),
        (RUN_MORE, GEAR),
        (("project-widget", "keys-projects"), GEAR),
        (("branch-widget", "keys-branches"), GEAR),
        (("run-widget", "keys-run-chooser"), GEAR),
        (("search-everywhere-button", "keys-everywhere"), GEAR),
        (("tool-window-more", "more-tool-window-project"), GEAR),
        (("project-header-options", "header-options-menu"), GEAR),
        (
            ("project-view-chooser", "project-view-menu"),
            ("project-header-options", "header-options-menu"),
        ),
        (GEAR, ("branch-widget", "keys-branches")),
    ] {
        wrong.extend(faults(cx, kind, other));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// The Git log's filters and the ⋮ of the Run window.
#[gpui::test]
fn git_log_filters_and_run_window(cx: &mut TestAppContext) {
    let Some(root) = super::chords_in_text_inputs::workspace("menus-close-log") else {
        return;
    };
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
    let mut wrong = Vec::new();
    for filter in ["branch", "user", "date", "paths"] {
        let button = format!("git-log-filter-{filter}");
        wrong.extend(faults(cx, (&button, "git-log-filter-menu"), GEAR));
    }
    // One filter's list gives way to another's: the same menu, the other button's.
    let date = place(cx, "git-log-filter-date");
    let branch = place(cx, "git-log-filter-branch");
    click_at(cx, branch);
    let first = place(cx, "git-log-filter-menu");
    click_at(cx, date);
    let second = middle(cx, "git-log-filter-menu").expect("the other filter's list opened");
    assert!(second.x > first.x, "{first:?} {second:?}");
    click_beside(cx);
    bench.update_in(cx, |b, window, cx| b.toggle_run_window(window, cx));
    wrong.extend(faults(cx, ("run-window-more", "run-window-menu"), GEAR));
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// The chevron of tabs that do not fit, and the SQL console's History.
#[gpui::test]
fn hidden_tabs_and_query_history(cx: &mut TestAppContext) {
    let Some(root) = super::chords_in_text_inputs::workspace("menus-close-tabs") else {
        return;
    };
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/connections.toml"),
        format!(
            "[[connection]]\nid = \"shop\"\nname = \"shop\"\ndialect = \"sqlite\"\npath = \"{}\"\n",
            root.join("shop.db").display()
        ),
    )
    .unwrap();
    let (bench, cx) = window(&root, cx);
    for i in 0..24 {
        let file = root.join(format!("a_file_with_a_long_name_{i}.txt"));
        std::fs::write(&file, "x\n").unwrap();
        bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    }
    let mut wrong = faults(cx, ("tab-list", "keys-tab-list"), GEAR);
    std::fs::write(root.join("q.sql"), "").unwrap();
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("q.sql"), window, cx);
        b.toggle_database(window, cx);
    });
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        let view = b.database_view().expect("the Database window is open");
        view.update(cx, |v, cx| assert!(v.select_label("shop", cx)));
        b.focus_editor(window, cx);
    });
    wrong.extend(faults(cx, ("sql-history", "sql-history-menu"), GEAR));
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&root);
}
