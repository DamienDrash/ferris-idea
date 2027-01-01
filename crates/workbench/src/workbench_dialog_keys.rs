//! What the keys of every dialog and popup of the window do, told to the UI driver (`SPEC-0319`
//! v15 behaviour 56f): Enter in a dialog has the effect of the button it presses, not that of
//! Enter in an editor. A dialog is drawn through [`WorkbenchView::dialog`] and a popup through
//! [`WorkbenchView::closing_popup`]; both name what they draw, so a new one does not build before
//! its keys are declared here.

use ferris_idea_i18n::{protected, t};
use gpui::{App, Div, div, prelude::*};

use super::{Popup, WorkbenchView};
use crate::semantics::{Annotated, Effect, KeyDoes, Reserved, Role, Semantics};

/// A dialog drawn over the window, and the popups that are not in [`Popup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Attach,
    Breakpoint,
    Breakpoints,
    Bundle,
    Connection,
    CopyTable,
    DbRename,
    Devices,
    ImportPreview,
    Inspect,
    Join,
    Pair,
    PluginNetwork,
    PluginRun,
    Push,
    Rebase,
    ReleaseText,
    RenamePreview,
    Report,
    RoomComment,
    RoomHistory,
    RunConfig,
    Settings,
    Share,
    SqlChoice,
    Stash,
    TabList,
    Update,
}

impl Dialog {
    /// Every dialog of the window.
    pub(super) const ALL: [Dialog; 28] = [
        Dialog::Attach,
        Dialog::Breakpoint,
        Dialog::Breakpoints,
        Dialog::Bundle,
        Dialog::Connection,
        Dialog::CopyTable,
        Dialog::DbRename,
        Dialog::Devices,
        Dialog::ImportPreview,
        Dialog::Inspect,
        Dialog::Join,
        Dialog::Pair,
        Dialog::PluginNetwork,
        Dialog::PluginRun,
        Dialog::Push,
        Dialog::Rebase,
        Dialog::ReleaseText,
        Dialog::RenamePreview,
        Dialog::Report,
        Dialog::RoomComment,
        Dialog::RoomHistory,
        Dialog::RunConfig,
        Dialog::Settings,
        Dialog::Share,
        Dialog::SqlChoice,
        Dialog::Stash,
        Dialog::TabList,
        Dialog::Update,
    ];
}

/// Keys that choose a row, move between fields or close: they do nothing outside the window.
const MOVES: &[&str] = &[
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
    "tab",
    "shift-tab",
    "escape",
];

/// What Enter in a list does that was opened without saying what a choice does.
fn does(effects: Option<Vec<Effect>>) -> KeyDoes {
    effects.map_or(KeyDoes::Unknown, KeyDoes::Effects)
}

/// A dialog or popup whose Enter does `enter` and whose keys in [`MOVES`] do nothing.
fn keys(id: &str, name: impl Into<String>, enter: KeyDoes) -> Semantics {
    Semantics::new(Role::Dialog)
        .name(name)
        .test_id(format!("keys-{id}"))
        .takes(MOVES, KeyDoes::Effects(vec![Effect::None]))
        .takes(&["enter"], enter)
}

fn effects(list: &[Effect]) -> KeyDoes {
    KeyDoes::Effects(list.to_vec())
}

/// What the keys of `dialog` do; `None` for one that describes itself: reserved for the person as
/// a whole, or with controls that each declare their own effect.
fn dialog_keys(view: &WorkbenchView, dialog: Dialog, cx: &App) -> Option<Semantics> {
    use Effect::{Debug, None as Nothing, Remote, VcsWrite, Write};
    let person = KeyDoes::Reserved(Reserved::Decision);
    Some(match dialog {
        Dialog::CopyTable
        | Dialog::DbRename
        | Dialog::PluginNetwork
        | Dialog::PluginRun
        | Dialog::ReleaseText => return None,
        // No client acts while the Settings are open.
        Dialog::Devices | Dialog::Pair | Dialog::Settings | Dialog::Share => return None,
        Dialog::Attach => keys("attach", t!("dialog-name-attach"), effects(&[Debug])),
        // Up and Down go through the breakpoints and store what was typed for the one before.
        Dialog::Breakpoint => keys(
            "breakpoint",
            t!("dialog-name-breakpoint"),
            effects(&[Debug]),
        )
        .takes(&["up", "down"], effects(&[Debug])),
        Dialog::Breakpoints => keys("breakpoints", t!("breakpoints-title"), effects(&[Debug]))
            .takes(&["up", "down"], effects(&[Debug])),
        // Leaving a key, also with Escape, writes its value into the bundle's files.
        Dialog::Bundle => keys("bundle", t!("dialog-name-bundle"), effects(&[Write]))
            .takes(&["up", "down", "escape"], effects(&[Write])),
        Dialog::Connection => keys(
            "connection",
            t!("dialog-name-connection"),
            effects(&[Write]),
        ),
        // It replaces the person's themes, keymaps and the like, as the Settings do.
        Dialog::ImportPreview => keys("import-preview", t!("dialog-name-import"), person),
        Dialog::Inspect => keys(
            "inspect",
            t!("dialog-name-scope"),
            effects(&[match view.copyright_dialog {
                true => Write,
                false => Nothing,
            }]),
        ),
        // Joining reaches another person's machine with the person's name.
        Dialog::Join => keys("join", t!("dialog-name-join"), person),
        Dialog::Push => keys(
            "push",
            protected!("git-asks-push"),
            effects(&[VcsWrite, Remote]),
        ),
        Dialog::Rebase => keys("rebase", t!("dialog-name-rebase"), effects(&[VcsWrite])),
        Dialog::RenamePreview => keys("rename-preview", t!("common-rename"), effects(&[Write]))
            .takes(&["space"], effects(&[Nothing])),
        Dialog::Report => keys("report", t!("welcome-learn-report"), effects(&[Nothing])),
        // A comment is sent in the person's name.
        Dialog::RoomComment => keys("room-comment", t!("dialog-name-comment"), person),
        Dialog::RoomHistory => keys(
            "room-history",
            t!("dialog-name-room-history"),
            effects(&[Nothing]),
        ),
        Dialog::RunConfig => keys("run-config", t!("run-list-title"), effects(&[Write])),
        Dialog::SqlChoice => {
            let list = view.sql_popup.as_ref()?.0.read(cx);
            keys("sql-choice", list.title(), does(list.effects()))
        }
        Dialog::Stash => keys(
            "stash",
            protected!("git-asks-stash-changes"),
            effects(&[VcsWrite]),
        ),
        Dialog::TabList => keys("tab-list", t!("dialog-name-tabs"), effects(&[Nothing])),
        Dialog::Update => keys(
            "update",
            protected!("git-asks-update-title"),
            effects(&[VcsWrite, Remote]),
        ),
    })
}

/// What the keys of `popup` do; `None` for the quick documentation, which takes no key.
fn popup_keys(view: &WorkbenchView, popup: Popup, cx: &App) -> Option<Semantics> {
    use Effect::{Debug, None as Nothing, Remote, Run, VcsWrite, Write};
    let list = |id: &str, v: &Option<gpui::Entity<crate::ChoiceView>>| {
        let v = v.as_ref()?.read(cx);
        Some(keys(id, v.title(), does(v.effects())))
    };
    let git = effects(&[VcsWrite, Remote]);
    Some(match popup {
        Popup::Doc => return None,
        Popup::RunMarker => list("choice", &view.jvm_popup)?,
        Popup::Python => list("python", &view.python_popup)?,
        Popup::CompareTargets => list("compare", &view.compare_targets)?,
        Popup::RunChooser => keys("run-chooser", t!("menu-group-run"), effects(&[Run, Debug])),
        Popup::Goto => {
            let enter = view.goto.as_ref().map(|v| v.read(cx).enter_effect());
            keys("goto", t!("dialog-name-goto"), does(enter.map(|e| vec![e])))
        }
        Popup::Everywhere => keys("everywhere", t!("search-popup"), does(chosen_row(view, cx))),
        Popup::Structure => keys(
            "structure",
            t!("menu-file-structure-popup"),
            effects(&[Nothing]),
        ),
        Popup::Usages => keys("usages", t!("dialog-name-usages"), effects(&[Nothing])),
        Popup::Branches => keys("branches", t!("dialog-name-branches"), git)
            .takes(&["left", "space"], effects(&[Nothing])),
        // A row opens another project; the forms clone and create one.
        Popup::Projects => keys(
            "projects",
            t!("welcome-section-projects"),
            match view
                .projects
                .as_ref()
                .is_some_and(|v| v.read(cx).form().is_some())
            {
                true => effects(&[Write, Remote]),
                false => KeyDoes::Unknown,
            },
        ),
        Popup::VcsOps => keys("vcs-operations", t!("git-ops-title"), git),
        Popup::Stashes => keys("stashes", t!("dialog-name-stashes"), effects(&[VcsWrite])),
        // It writes the user's settings.
        Popup::Themes => keys("themes", t!("dialog-name-themes"), effects(&[Write])),
        Popup::Intentions => keys(
            "intentions",
            t!("dialog-name-intentions"),
            effects(&[Write]),
        ),
        Popup::SqlHistory => keys(
            "sql-history",
            t!("dialog-name-sql-history"),
            effects(&[Write]),
        ),
        Popup::Bookmarks => keys("bookmarks", t!("menu-group-bookmarks"), effects(&[Write])),
    })
}

/// What Enter on the selected row of Search Everywhere does, as `choose` judges it (`SPEC-0319`
/// behaviour 51); `None` when the person alone may do it or nobody knows.
fn chosen_row(view: &WorkbenchView, cx: &App) -> Option<Vec<Effect>> {
    use ferris_idea_uidriver::command::invokable;
    let everywhere = view.everywhere()?;
    let results = everywhere.read(cx).results();
    let Some(row) = results.selected.and_then(|i| results.rows.get(i)) else {
        return Some(vec![Effect::None]);
    };
    let item = super::DriverItem::of_row(row);
    match item.kind {
        "action" => invokable(item.action.as_deref().unwrap_or_default()).ok(),
        "settings" => None,
        _ => Some(vec![Effect::None]),
    }
}

impl WorkbenchView {
    /// Whether `dialog` is open.
    pub(super) fn dialog_open(&self, dialog: Dialog) -> bool {
        let room = self.remote_project.as_ref().map(|r| &r.room);
        match dialog {
            Dialog::Attach => self.attach_dialog.is_some(),
            Dialog::Breakpoint => self.breakpoint_popup.is_some(),
            Dialog::Breakpoints => self.breakpoint_dialog.is_some(),
            Dialog::Bundle => self.bundle_editor.is_some(),
            Dialog::Connection => self.connection_dialog.is_some(),
            Dialog::CopyTable => self.copy_table.is_some(),
            Dialog::DbRename => self.db_rename.is_some(),
            Dialog::Devices => self.devices_dialog.is_some(),
            Dialog::ImportPreview => self.import_preview.is_some(),
            Dialog::Inspect => self.inspect_dialog.is_some(),
            Dialog::Join => self.room_join.is_some(),
            Dialog::Pair => self.pair_dialog.is_some(),
            Dialog::PluginNetwork => self.plugin_network_dialog.is_some(),
            Dialog::PluginRun => self.plugin_run_dialog.is_some(),
            Dialog::Push => self.push.is_some(),
            Dialog::Rebase => self.rebase.is_some(),
            Dialog::ReleaseText => self.release_ask.is_some(),
            Dialog::RenamePreview => self.rename_preview.is_some(),
            Dialog::Report => self.report_dialog.is_some(),
            Dialog::RoomComment => self.room_comment_popup().is_some(),
            Dialog::RoomHistory => room.is_some_and(|r| r.history.is_some()),
            Dialog::RunConfig => self.run_config_dialog.is_some(),
            Dialog::Settings => self.settings.is_some(),
            Dialog::Share => room.is_some_and(|r| r.share.is_some()),
            Dialog::SqlChoice => self.sql_popup.is_some(),
            Dialog::Stash => self.git_ui.stash_dialog.is_some(),
            Dialog::TabList => self.tab_list.is_some(),
            Dialog::Update => self.update.is_some(),
        }
    }

    /// Whether a question, dialog, popup or menu of the window is open: the main menu stays closed
    /// and runs nothing (`SPEC-0124` v24 behaviour 25). Questions the toolkit draws come on top
    /// ([`gpui::Window::has_active_prompt`]).
    pub fn covered(&self) -> bool {
        self.drawn_question.is_some()
            || self.name_prompt.is_some()
            || self.delete_confirm.is_some()
            || self.context_menu.is_some()
            || self.completion.is_some()
            || self.level_popup.is_some()
            || self.toolbar_menu_open()
            || Popup::ALL.iter().any(|p| self.popup_open(*p))
            || Dialog::ALL.iter().any(|d| self.dialog_open(*d))
    }

    /// `content` drawn as `dialog`, with what its keys do for the UI driver.
    pub(super) fn dialog(&self, dialog: Dialog, content: impl IntoElement, cx: &App) -> Div {
        // A dialog drawn while `covered` does not know of it would lie under the main menu.
        debug_assert!(self.dialog_open(dialog), "{dialog:?} is drawn but not open");
        // Described first: what the dialog's own elements say of themselves lies in it.
        div()
            .when_some(dialog_keys(self, dialog, cx), |d, keys| d.semantics(keys))
            .child(content)
    }

    /// What the keys of `popup` do, drawn around it by [`Self::closing_popup`].
    pub(super) fn popup_semantics(&self, popup: Popup, cx: &App) -> Option<Semantics> {
        popup_keys(self, popup, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::Dialog;

    /// Every variant is in `ALL`, so the main menu stays closed under it (SPEC-0124 AK-28).
    #[test]
    fn every_dialog_counts_as_open() {
        let source = include_str!("workbench_dialog_keys.rs");
        let list = source.split("enum Dialog {").nth(1).unwrap();
        let list = list.split('}').next().unwrap();
        let named: Vec<_> = list.split(',').map(str::trim).collect();
        let all = Dialog::ALL.map(|d| format!("{d:?}"));
        assert_eq!(named[..named.len() - 1], all);
    }

    /// Everything the window draws over itself after the editor area goes through one of the two
    /// functions that declare its keys; a dialog drawn without them fails here.
    #[test]
    fn every_dialog_and_popup_declares_what_its_keys_do() {
        // Drawn over the window without a key of their own.
        const NO_KEYS: &[&str] = &[
            "self.key_diagnostics_overlay()",
            "self.completion_popup(",
            "self.params_overlay(",
            "self.import_hint_overlay(",
            "self.change_bar_overlay(",
            "self.doc_overlay(",
            "crate::semantics::automation_overlay(",
            // A sentence and an ear for clicks.
            "crate::client_choice::overlay(",
            // Sentences for a screen reader: without a look, a focus or a click.
            "self.announcer.frame(",
            "crate::semantics::frame_end(",
        ];
        // Drawn by a function of their own, checked below.
        const OWN: &[(&str, &str, &str)] = &[
            (
                "self.tab_list_overlay(",
                include_str!("workbench_tabs.rs"),
                "Dialog::TabList",
            ),
            (
                "self.intentions_overlay(",
                include_str!("workbench_view.rs"),
                "closing_popup(Popup::Intentions",
            ),
            (
                "self.sql_popup_overlay(",
                include_str!("workbench_sql_console.rs"),
                "Dialog::SqlChoice",
            ),
            (
                "self.inspect_dialog_overlay(",
                include_str!("workbench_problems.rs"),
                "Dialog::Inspect",
            ),
            (
                "self.room_comment_popup_element(",
                include_str!("workbench_room_comments.rs"),
                "Dialog::RoomComment",
            ),
        ];
        let source = include_str!("workbench_view.rs");
        let start = source
            .find(".children(self.key_diagnostics_overlay())")
            .expect("the first thing drawn over the window");
        let drawn = &source[start..];
        let drawn = &drawn[..drawn.find("\n    }\n").expect("the end of the render")];
        assert!(include_str!("workbench_dialogs.rs").contains("self.dialog(dialog, content, cx)"));
        let mut seen = 0;
        for part in drawn.split("\n            .") {
            seen += 1;
            let own = OWN.iter().find(|(call, _, _)| part.contains(call));
            if let Some((call, file, keys)) = own {
                assert!(file.contains(keys), "{call} declares no keys ({keys})");
                continue;
            }
            // `dialog_layer` draws through `self.dialog`.
            let declared = part.contains("self.dialog_layer(")
                || part.contains("self.dialog(")
                || part.contains("self.closing_popup(");
            assert!(
                declared || NO_KEYS.iter().any(|call| part.contains(call)),
                "a dialog or popup drawn without `self.dialog` or `self.closing_popup`, so \
                 nobody declares what its keys do (SPEC-0319 behaviour 56f):\n{part}"
            );
        }
        assert!(seen > 40, "the overlays of the window were found ({seen})");
    }
}
