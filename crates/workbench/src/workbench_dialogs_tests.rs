//! Every dialog can be left by mouse alone and by keyboard alone, and nothing beside it reaches the
//! window below (`SPEC-0275` AK-57). A new [`Dialog`] fails [`every_dialog_is_checked`] until it is
//! opened here or named with its reason.

use std::path::{Path, PathBuf};

use ferris_idea_ui::tool_windows::ToolWindow;
use gpui::{
    AppContext, Context, Entity, Modifiers, TestAppContext, VisualTestContext, Window, point, px,
};

use super::{Dialog, LAYERS};
use crate::WorkbenchView;
use crate::semantics::{self, Role};

/// The button of the Project tool window in the left stripe: it lies beside every dialog.
const PROJECT: &str = "stripe-project";

type Open = fn(&mut WorkbenchView, &Path, &mut Window, &mut Context<WorkbenchView>);

/// Each dialog with the button that leaves it.
const CHECKED: [(Dialog, &str, Open); 20] = [
    (Dialog::Inspect, "inspect-dialog-cancel", |b, _, w, cx| {
        b.inspect_code(w, cx)
    }),
    (Dialog::Settings, "settings-close", |b, _, w, cx| {
        b.open_settings(crate::settings_model::Page::SystemSettings, w, cx)
    }),
    (Dialog::Bundle, "bundle-close", |b, root, w, cx| {
        b.open_bundle_editor_for(&root.join("texts.properties"), w, cx);
    }),
    (Dialog::CopyTable, "copy-table-cancel", |b, _, w, cx| {
        b.open_copy_table(table(), w, cx)
    }),
    (
        Dialog::ReleaseText,
        "release-text-keep",
        |b, root, w, cx| {
            std::fs::write(root.join(".env"), "A=1\n").unwrap();
            b.open(&root.join(".env"), w, cx);
            b.menu_action("FerrisIDEA.ReleaseHeldBackText", w, cx)
        },
    ),
    (Dialog::DbRename, "db-rename-cancel", |b, _, w, cx| {
        b.open_db_rename(table(), w, cx)
    }),
    (Dialog::ImportPreview, "import-cancel", |b, root, w, cx| {
        b.open_import(&root.join("texts.properties"), w, cx)
    }),
    (
        Dialog::RenamePreview,
        "rename-preview-cancel",
        |b, _, w, cx| {
            let plan = ferris_idea_languages::rename::RenamePlan {
                old_name: "old".into(),
                new_name: "new".into(),
                files: Vec::new(),
            };
            b.open_rename_preview(plan, Vec::new(), Vec::new(), w, cx)
        },
    ),
    (Dialog::Attach, "attach-cancel", |b, _, w, cx| {
        let view = cx.new(|cx| crate::AttachView::new(Vec::new(), cx));
        b.show_attach_dialog(view, w, cx)
    }),
    (Dialog::Breakpoints, "breakpoint-done", |b, _, w, cx| {
        b.open_breakpoints(None, w, cx)
    }),
    (Dialog::RunConfig, "run-config-cancel", |b, _, w, cx| {
        b.open_run_config_editor(None, w, cx)
    }),
    (Dialog::Connection, "conn-cancel", |b, _, w, cx| {
        b.open_connection_dialog(None, w, cx)
    }),
    (Dialog::Devices, "devices-close", |b, _, w, cx| {
        b.open_devices_dialog(w, cx)
    }),
    // Without a project served in this program the dialog says why and offers Close.
    (Dialog::Pair, "pair-close", |b, _, w, cx| {
        b.open_pair_dialog(w, cx)
    }),
    (Dialog::Join, "room-join-cancel", |b, _, w, cx| {
        b.open_join_dialog(w, cx)
    }),
    (Dialog::Report, "report-cancel", |b, _, w, cx| {
        let connector = ferris_idea_database::connector::catalogue().connectors[0].clone();
        let step = ferris_idea_database::report::ReportStep::Connect;
        b.open_report_dialog(connector, None, step, "no answer".into(), None, w, cx)
    }),
    (Dialog::Rebase, "rebase-cancel", |b, _, w, cx| {
        let entry = ferris_idea_vcs::TodoEntry {
            action: ferris_idea_vcs::TodoAction::Pick,
            id: "0".repeat(40),
            short_id: "0000000".into(),
            subject: "a commit".into(),
            message: None,
        };
        b.show_rebase("main".into(), "main".into(), vec![entry], None, w, cx)
    }),
    (Dialog::Stash, "stash-cancel", |b, _, w, cx| {
        b.open_stash_dialog(w, cx)
    }),
    (Dialog::Update, "update-cancel", |b, _, w, cx| {
        b.open_update(w, cx)
    }),
    (Dialog::Push, "push-cancel", |b, _, w, cx| {
        b.show_push(Err("no remote".into()), w, cx)
    }),
];

/// Dialogs that need another program or a host to open; the layer and the keys are the same code.
const NOT_OPENED: [(Dialog, &str); 4] = [
    (Dialog::PluginRun, "a plugin with a run type"),
    (Dialog::PluginNetwork, "a connector plugin"),
    (Dialog::RoomHistory, "a project on a host"),
    (Dialog::Share, "a project on a host"),
];

/// They lie at a line or a tab and close on a press beside them.
const NO_LAYER: [Dialog; 4] = [
    Dialog::Breakpoint,
    Dialog::RoomComment,
    Dialog::SqlChoice,
    Dialog::TabList,
];

fn table() -> crate::database_view::RenameTarget {
    crate::database_view::RenameTarget {
        profile: ferris_idea_database::ConnectionProfile::from_url("t", "sqlite:/nowhere/t.sqlite")
            .unwrap(),
        tables: Vec::new(),
        table: "users".into(),
        column: None,
        what: ferris_idea_database::Refactoring::Rename,
        constraints: Vec::new(),
        home_schema: None,
    }
}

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
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-dialogs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(root.join("texts.properties"), "hello=Hello\n").unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(crate::keymaps::UserKeymapFile(dir.join("keymap.toml")));
        cx.set_global(crate::appearance::IdeSettingsFile(
            dir.join("settings.toml"),
        ));
        cx.set_global(crate::appearance::ThemeFile(dir.join("theme")));
        cx.set_global(crate::appearance::CurrentIdeSettings(
            ferris_idea_core::IdeSettings::default(),
        ));
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, w, cx| b.open(&root.join("a.txt"), w, cx));
    cx.run_until_parked();
    (Folder(dir), bench, cx)
}

/// The centre, role and name of the node `id`.
fn node(id: &str, cx: &mut VisualTestContext) -> Option<(gpui::Point<gpui::Pixels>, Role, String)> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
        let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
        Some((at, n.role(), n.name().unwrap_or_default().to_owned()))
    })
}

fn click(id: &str, what: &str, cx: &mut VisualTestContext) {
    let (at, role, name) = node(id, cx).unwrap_or_else(|| panic!("{what}: no {id} in view"));
    if id != PROJECT {
        assert_eq!((role, name.is_empty()), (Role::Button, false), "{what}");
    }
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[test]
fn every_dialog_is_checked() {
    for d in Dialog::ALL {
        let opened = CHECKED.iter().filter(|c| c.0 == d).count();
        let named = NOT_OPENED.iter().filter(|c| c.0 == d).count();
        let popover = NO_LAYER.contains(&d);
        assert_eq!(opened + named + usize::from(popover), 1, "{d:?}");
        assert_eq!(LAYERS.contains(&d), !popover, "{d:?}");
    }
}

#[gpui::test]
fn every_dialog_is_left_by_mouse_and_by_keyboard(cx: &mut TestAppContext) {
    let (dir, bench, cx) = window("leave", cx);
    let root = dir.0.join("project");
    let shown = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Project))
    };
    // Without a dialog the click does switch the tool window: the checks below can fail.
    let before = shown(cx);
    click(PROJECT, "no dialog", cx);
    assert_ne!(shown(cx), before);
    click(PROJECT, "no dialog", cx);
    assert_eq!(shown(cx), before);

    #[derive(Debug, Clone, Copy)]
    enum Leave {
        Button,
        ClickBesideThenButton,
        Escape,
        ClickBesideThenEscape,
        FocusBelowThenEscape,
    }
    for (dialog, close, open) in CHECKED {
        for way in [
            Leave::Button,
            Leave::ClickBesideThenButton,
            Leave::Escape,
            Leave::ClickBesideThenEscape,
            Leave::FocusBelowThenEscape,
        ] {
            let what = format!("{dialog:?}, {way:?}");
            bench.update_in(cx, |b, w, cx| open(b, &root, w, cx));
            cx.run_until_parked();
            let is_open =
                |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.dialog_open(dialog));
            assert!(is_open(cx), "{what}: opens");
            match way {
                Leave::ClickBesideThenButton | Leave::ClickBesideThenEscape => {
                    click(PROJECT, &what, cx);
                    assert_eq!(shown(cx), before, "{what}: the click went through");
                    assert!(is_open(cx), "{what}: the click closed it");
                }
                Leave::FocusBelowThenEscape => {
                    bench.update_in(cx, |b, w, cx| b.focus_editor(w, cx));
                    cx.run_until_parked();
                }
                Leave::Button | Leave::Escape => {}
            }
            match way {
                Leave::Button | Leave::ClickBesideThenButton => click(close, &what, cx),
                _ => {
                    cx.simulate_keystrokes("escape");
                    cx.run_until_parked();
                }
            }
            assert!(!is_open(cx), "{what}: still open");
        }
    }
}

#[gpui::test]
fn the_name_field_is_left_by_mouse_and_by_keyboard(cx: &mut TestAppContext) {
    let (dir, bench, cx) = window("name", cx);
    let file = dir.0.join("project/a.txt");
    let shown = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Project))
    };
    let before = shown(cx);
    for by_mouse in [true, false] {
        bench.update_in(cx, |b, w, cx| b.start_rename(file.clone(), w, cx));
        cx.run_until_parked();
        let open = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.name_prompt.is_some());
        assert!(open(cx));
        click(PROJECT, "the name field", cx);
        assert_eq!(shown(cx), before);
        assert!(open(cx));
        if by_mouse {
            click("name-cancel", "the name field", cx);
        } else {
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
        }
        assert!(!open(cx), "by mouse: {by_mouse}");
        assert!(file.is_file());
    }
}
