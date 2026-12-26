//! The faults of hand test 211 (M5.15) in a window of the test harness: what the Edit menu does
//! while a dialog is open (`SPEC-0124` v22), the menu of a text field, the connection dialog's SSL
//! warning and the cursor after Save (`SPEC-0108` v16), and ⇧⌘A in a result (`SPEC-0099` v5).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_database::SslMode;
use ferris_idea_workbench::menu_bar::IdeAction;
use ferris_idea_workbench::{ConnectionDialog, StorePage, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

const TEXT: &str = "one two\ntwo one\nlast\n";

/// The items of the Edit menu that change or select text.
const ITEMS: [&str; 20] = [
    "$Undo",
    "$Redo",
    "$Cut",
    "$Copy",
    "$Paste",
    "$Delete",
    "$SelectAll",
    "PasteMultiple",
    "SelectNextOccurrence",
    "SelectAllOccurrences",
    "EditorSelectWord",
    "EditorToggleCase",
    "EditorJoinLines",
    "EditorDuplicate",
    "EditorSortLines",
    "EditorReverseLines",
    "EditorTranspose",
    "EditorDeleteLine",
    "EditorIndentSelection",
    "ConvertIndentsToTabs",
];

fn window(
    tag: &str,
    cx: &mut TestAppContext,
) -> (
    PathBuf,
    Entity<WorkbenchView>,
    &'static mut VisualTestContext,
) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.executor().allow_parking();
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-dialog-faults-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(root.join("a.txt"), TEXT).unwrap();
    let root = root.canonicalize().unwrap();
    let dir = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&dir, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(1000.)));
    bench.update_in(cx, |b, window, cx| {
        b.open_at(&root.join("a.txt"), Some(1), Some(1), window, cx);
    });
    cx.run_until_parked();
    // A step that Undo would take back.
    cx.simulate_input("x");
    cx.run_until_parked();
    assert_eq!(text(&bench, cx), format!("x{TEXT}"));
    (root, bench, cx)
}

fn text(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.active_text(cx))
        .expect("the file is open")
}

fn dialog(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Entity<ConnectionDialog> {
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the dialog is open")
}

fn menu(id: &str, cx: &mut VisualTestContext) {
    cx.dispatch_action(IdeAction { id: id.into() });
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, id: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let r = tree
            .iter()
            .find(|n| n.test_id() == Some(id))?
            .visible_bounds
            .filter(|r| r.w > 0. && r.h > 0.)?;
        Some(gpui::Bounds::new(
            point(px(r.x), px(r.y)),
            gpui::size(px(r.w), px(r.h)),
        ))
    })
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let at = bounds(cx, id).unwrap_or_else(|| panic!("{id} is drawn"));
    cx.simulate_click(at.center(), Modifiers::none());
    cx.run_until_parked();
}

fn clipboard(cx: &mut VisualTestContext, text: &str) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_owned()));
}

fn password(dialog: &Entity<ConnectionDialog>, cx: &mut VisualTestContext) -> String {
    let field = dialog.read_with(cx, |d, _| d.field("Password").unwrap());
    field.read_with(cx, |f, _| f.state.buffer.text())
}

fn gone(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
}

/// SPEC-0124 v22 AK-22: a password pasted from the menu was in the editor behind the dialog.
#[gpui::test]
fn the_edit_menu_acts_on_the_dialogs_field_and_never_on_the_editor_behind(cx: &mut TestAppContext) {
    let (root, bench, cx) = window("menu", cx);
    let before = text(&bench, cx);
    let dialog = dialog(&bench, cx);
    // Name, Host, Port, Database, User, Password.
    cx.simulate_keystrokes("tab tab tab tab tab");
    clipboard(cx, "geheim");
    menu("$Paste", cx);
    assert_eq!(password(&dialog, cx), "geheim");
    assert_eq!(text(&bench, cx), before, "the editor behind is unchanged");
    menu("$Undo", cx);
    assert_eq!(password(&dialog, cx), "", "Undo is the field's");
    menu("$Redo", cx);
    assert_eq!(password(&dialog, cx), "geheim");
    menu("$SelectAll", cx);
    clipboard(cx, "other");
    menu("$Copy", cx);
    menu("$Cut", cx);
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("other"), "a password is not copied");
    menu("$Delete", cx);
    assert_eq!(password(&dialog, cx), "");
    assert_eq!(text(&bench, cx), before);

    for item in ITEMS.into_iter().filter(|i| *i != "PasteMultiple") {
        menu(item, cx);
        assert_eq!(text(&bench, cx), before, "{item} from the Password field");
    }
    // Paste from History… lies over the dialog and pastes into its field.
    dialog.update(cx, |d, cx| d.set_field("Password", "", cx));
    ferris_idea_editor::paste_history::PasteHistory::global().record("aus dem Verlauf");
    menu("PasteMultiple", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(password(&dialog, cx), "aus dem Verlauf");
    assert_eq!(text(&bench, cx), before);
    cx.simulate_input("!");
    assert_eq!(
        password(&dialog, cx),
        "aus dem Verlauf!",
        "the focus is back in the field"
    );

    // ⇧⌘V is the same list by its key; it pasted into the editor behind, too.
    dialog.update(cx, |d, cx| d.set_field("Password", "", cx));
    cx.simulate_keystrokes("shift-cmd-v");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(password(&dialog, cx), "aus dem Verlauf");
    assert_eq!(text(&bench, cx), before, "⇧⌘V from the Password field");

    // With the focus on a button nothing can take an item: nothing happens.
    cx.simulate_keystrokes("shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab");
    assert!(
        dialog
            .update_in(cx, |d, window, _| d.focused_button(window))
            .is_some()
    );
    for item in ITEMS {
        menu(item, cx);
        assert_eq!(text(&bench, cx), before, "{item} from a button");
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_none()));

    // A popup with a search field of its own.
    menu("GotoAction", cx);
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()));
    for item in ITEMS {
        menu(item, cx);
        assert_eq!(text(&bench, cx), before, "{item} from Find Action");
    }
    // Paste from History… opened its list over the search field: Escape closes the list first.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_none()));

    // In the editor itself the items work as before.
    menu("$Undo", cx);
    assert_eq!(text(&bench, cx), TEXT);
    gone(&root);
}

/// SPEC-0124 v22 AK-23: with the mouse alone; Escape closes only the menu.
#[gpui::test]
fn a_right_click_in_a_field_opens_its_menu(cx: &mut TestAppContext) {
    let (root, bench, cx) = window("field-menu", cx);
    let before = text(&bench, cx);
    let dialog = dialog(&bench, cx);
    clipboard(cx, "geheim");
    let field = dialog.read_with(cx, |d, _| d.field("Password").unwrap());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The caret's place is given as the lower end of its line.
    let below = field.read_with(cx, |f, _| f.point_near(0).expect("the field is drawn"));
    let at = point(below.x + px(4.), below.y - px(6.));
    let right = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
    };
    right(cx);
    click(cx, "field-menu-Paste");
    assert_eq!(password(&dialog, cx), "geheim");
    assert!(bounds(cx, "field-menu-Paste").is_none(), "the menu is gone");

    right(cx);
    assert!(bounds(cx, "field-menu-Paste").is_some());
    cx.simulate_keystrokes("escape");
    assert!(bounds(cx, "field-menu-Paste").is_none());
    assert!(
        bench.read_with(cx, |b, _| b.connection_dialog().is_some()),
        "Escape closed only the menu"
    );
    // A press beside the menu closes it and presses nothing.
    right(cx);
    click(cx, "conn-cancel");
    assert!(bounds(cx, "field-menu-Paste").is_none());
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_some()));
    // With the keys: Select All is the last row, Delete the one before it.
    right(cx);
    cx.simulate_keystrokes("up enter");
    right(cx);
    cx.simulate_keystrokes("up up enter");
    assert_eq!(password(&dialog, cx), "");
    assert_eq!(text(&bench, cx), before);
    gone(&root);
}

/// SPEC-0108 v16 AK-30: the button was drawn right of the dialog and only Tab found it.
#[gpui::test]
fn the_ssl_warning_wraps_beside_its_button(cx: &mut TestAppContext) {
    let (root, bench, cx) = window("ssl", cx);
    let dialog = dialog(&bench, cx);
    for system in ["postgresql", "mysql", "mongodb", "redis"] {
        dialog.update(cx, |d, cx| d.set_system(system, cx));
        for mode in [SslMode::Disable, SslMode::Prefer, SslMode::Require] {
            dialog.update(cx, |d, cx| d.set_ssl(mode, cx));
            if dialog.read_with(cx, |d, _| d.ssl_warning().is_none()) {
                continue;
            }
            let save = bounds(cx, "conn-save").expect("Save is drawn");
            let button = bounds(cx, "conn-ssl-stronger").expect("the button is drawn");
            assert!(
                button.right() <= save.right() && button.size.width > px(80.),
                "{system} {mode:?}: {button:?} beside {save:?}"
            );
        }
    }
    dialog.update(cx, |d, cx| {
        d.set_system("postgresql", cx);
        d.set_ssl(SslMode::Prefer, cx);
    });
    click(cx, "conn-ssl-stronger");
    assert!(dialog.read_with(cx, |d, _| d.ssl_warning().is_none()));
    gone(&root);
}

/// SPEC-0108 v16 AK-31.
#[gpui::test]
fn a_saved_store_has_the_cursor(cx: &mut TestAppContext) {
    let (root, bench, cx) = window("saved", cx);
    bench.update_in(cx, |b, window, cx| {
        if b.database_view().is_none() {
            b.toggle_database(window, cx);
        }
    });
    let dialog = dialog(&bench, cx);
    dialog.update(cx, |d, cx| {
        d.set_system("redis", cx);
        d.set_field("Name", "cache", cx);
    });
    click(cx, "conn-save");
    for _ in 0..400 {
        cx.run_until_parked();
        if bench.read_with(cx, |b, _| b.connection_dialog().is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let view = bench
        .read_with(cx, |b, _| b.database_view())
        .expect("the Database window is open");
    assert_eq!(
        view.read_with(cx, |v, _| v.selected_label()).as_deref(),
        Some("cache")
    );
    assert!(view.update_in(cx, |v, window, _| v.focus().is_focused(window)));
    gone(&root);
}

/// SPEC-0099 v5 AK-11 and SPEC-0310 v10 AK-22.
#[gpui::test]
fn find_action_opens_from_a_result(cx: &mut TestAppContext) {
    let (root, bench, cx) = window("result", cx);
    menu("ActivateServicesToolWindow", cx);
    let services = bench
        .read_with(cx, |b, _| b.services_view())
        .expect("the Services window is open");
    services.update_in(cx, |v, window, cx| {
        v.open_store_view("orders".into(), StorePage::default(), cx);
        window.focus(&v.focus(), cx);
    });
    cx.run_until_parked();
    assert!(bounds(cx, "services-transpose").is_some());
    assert!(
        bounds(cx, "services-page-size").is_none(),
        "a store's pages have a fixed size"
    );
    cx.simulate_keystrokes("shift-cmd-a");
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()));
    gone(&root);
}
