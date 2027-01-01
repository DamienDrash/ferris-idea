//! The status line at the foot of the Settings dialog (`SPEC-0388` behaviours 18 to 20): what the
//! last change was, with both values and the file written, and Undo; an error in words with an
//! icon; the question before a page is reset. It stands outside the page, so it is the same line
//! on every page.
//!
//! Undo takes back what [`IdeSettings`] holds, the two switches of Dev Containers and the rights
//! withdrawn from agents. A removed
//! shortcut, trusted folder, plugin, dictionary or registry lives in a file of its own: its note
//! stands here without Undo.

use ferris_idea_containers::devcontainer::HARDENING_FILE;
use ferris_idea_core::IdeSettings;
use ferris_idea_i18n::{own_in_use, protected, t};
use gpui::{Context, SharedString, Window, div, prelude::*, px};

use super::rights_page::Taken;
use super::{KeyZone, SettingsView, change_words};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::{Page, copy_page};
use crate::workbench_view::c;

/// The switch of Dev Containers in row `row` is `on` now, in the words of a change.
fn switch_words(row: usize, on: bool) -> String {
    let label = crate::settings_rows::label_at(Page::DevContainers, row);
    if on {
        t!("settings-switch-now-on", setting = label)
    } else {
        t!("settings-switch-now-off", setting = label)
    }
}

/// The last change of the settings and the way back.
pub(super) struct Undo {
    before: IdeSettings,
    /// Where the change was made: Undo gives the keys back to this row.
    page: Page,
    pub(super) row: usize,
    text: String,
    /// The note that tells more of this change, if one does: Undo may stand beside it and beside
    /// what is added to it.
    about: Option<String>,
    /// It changes a setting only the person may change.
    guarded: bool,
    /// The change was made to a file of its own.
    elsewhere: Option<Elsewhere>,
}

/// A change outside the IDE settings.
enum Elsewhere {
    /// A switch of Dev Containers: its value before.
    Switch(bool),
    /// Rights taken from the agents of a project.
    Rights(Taken),
}

/// A button of the status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusButton {
    Undo,
    /// The answers to Reset Page…
    Keep,
    Reset,
    /// The answers to Withdraw All…
    KeepRights,
    Withdraw,
    /// The answers before closing with AI fields not applied.
    Stay,
    Discard,
    Apply,
}

impl SettingsView {
    /// Remembers that the settings were `before`: the status line names the change and offers
    /// Undo; a note about something else goes.
    pub(super) fn remember(&mut self, before: IdeSettings) {
        self.note = None;
        self.asking_reset = None;
        self.asking_close = false;
        self.undo = change_words::change(&before, &self.ide).map(|text| Undo {
            page: self.page,
            row: self.selected,
            text,
            about: None,
            guarded: change_words::guarded(&self.ide, &before),
            elsewhere: None,
            before,
        });
    }

    /// Remembers that the switch of Dev Containers in row `row` was `was`.
    pub(super) fn remember_switch(&mut self, row: usize, was: bool) {
        self.asking_reset = None;
        self.asking_close = false;
        self.undo = Some(Undo {
            page: Page::DevContainers,
            row,
            text: switch_words(row, !was),
            about: None,
            guarded: true,
            elsewhere: Some(Elsewhere::Switch(was)),
            before: self.ide.clone(),
        });
    }

    /// Remembers the rights just taken from the agents of a project.
    pub(super) fn remember_rights(&mut self, taken: Taken) {
        self.note = None;
        self.asking_reset = None;
        self.asking_close = false;
        self.undo = Some(Undo {
            page: Page::AgentRights,
            row: self.selected,
            text: taken.words(false),
            about: None,
            guarded: true,
            elsewhere: Some(Elsewhere::Rights(taken)),
            before: self.ide.clone(),
        });
    }

    /// Says `note` about the last change, whose Undo stays beside it.
    pub(super) fn say_beside_undo(&mut self, note: String) {
        if let Some(u) = &mut self.undo {
            u.about = Some(note.clone());
        }
        self.note = Some(note);
    }

    /// The settings were `was` before a change from outside: Undo takes back only the change made
    /// here and leaves that one (`SPEC-0129` behaviour 13).
    pub(super) fn undo_keeps(&mut self, was: &IdeSettings) {
        if let Some(u) = (self.undo.as_mut()).filter(|u| u.elsewhere.is_none()) {
            match ferris_idea_core::with_changes(&u.before, was, &self.ide) {
                Ok(before) => u.before = before,
                Err(_) => self.undo = None,
            }
        }
        // Somebody set the value again: there is nothing left to take back.
        if (self.undo.as_ref()).is_some_and(|u| u.elsewhere.is_none() && u.before == self.ide) {
            self.undo = None;
        }
        if self.asking_reset.is_some() {
            self.asking_reset = Some(change_words::count(&self.ide, &self.page_reset()));
        }
    }

    /// The last change was made on row `row` of `page`, though another page may be shown by now:
    /// a text row applies when it is left.
    pub(super) fn change_was_at(&mut self, page: Page, row: usize) {
        if let Some(u) = &mut self.undo {
            (u.page, u.row) = (page, row);
        }
    }

    /// Says `note`; when the settings are no longer `before` it is about that change, whose Undo
    /// stays beside it.
    pub(super) fn say_of_change(&mut self, before: &IdeSettings, note: String) {
        if *before != self.ide
            && let Some(u) = &mut self.undo
        {
            u.about = Some(note.clone());
        }
        self.note = Some(note);
    }

    /// Says what an action answered; an error stands in the error colour with an icon.
    pub(super) fn tell(&mut self, answer: Result<String, String>) {
        if let Err(e) = &answer {
            self.error = Some(e.clone());
        }
        self.note = Some(answer.unwrap_or_else(|e| e));
    }

    /// The settings are in effect but their file was not written.
    pub fn not_saved(&mut self, error: &str, cx: &mut Context<Self>) {
        self.tell(Err(t!("settings-not-saved", why = error)));
        cx.notify();
    }

    /// The note goes, and with a note about something else the change before it: the last change
    /// is no longer that one.
    pub(super) fn clear_note(&mut self) {
        if self.undo_offered().is_none() {
            self.undo = None;
        }
        self.note = None;
        self.asking_reset = None;
        self.rights.asking = None;
    }

    /// The change Undo takes back; none while the line tells of something else.
    fn undo_offered(&self) -> Option<&Undo> {
        self.undo.as_ref().filter(|u| match (&self.note, &u.about) {
            (None, _) => true,
            (Some(n), Some(about)) => n.starts_with(about),
            _ => false,
        })
    }

    /// The buttons the line shows now, in their order.
    pub(super) fn status_buttons(&self) -> Vec<StatusButton> {
        if self.asking_close {
            vec![
                StatusButton::Stay,
                StatusButton::Discard,
                StatusButton::Apply,
            ]
        } else if self.asking_reset.is_some() {
            vec![StatusButton::Keep, StatusButton::Reset]
        } else if self.rights.asking.is_some() {
            vec![StatusButton::KeepRights, StatusButton::Withdraw]
        } else if self.undo_offered().is_some() {
            vec![StatusButton::Undo]
        } else {
            Vec::new()
        }
    }

    /// The text of the line and whether it is an error.
    pub fn status_text(&self, cx: &gpui::App) -> (String, bool) {
        if let Some(why) = self.led.refused() {
            return (why, false);
        }
        if self.asking_close {
            let open = self.ai_unapplied(cx);
            let names: Vec<String> = (open.iter())
                .map(|i| crate::settings_rows::label_at(Page::Ai, super::AI_OPTION_ROWS + i))
                .collect();
            return (
                protected!("settings-close-ask", fields = names.join(", ")).into(),
                false,
            );
        }
        if let Some(n) = self.asking_reset {
            let ask = t!("settings-reset-ask", n = n, page = self.page.shown());
            return (ask, false);
        }
        if let Some(question) = self.rights_question() {
            return (question.into(), false);
        }
        let mut parts = Vec::new();
        if let Some(u) = self.undo_offered() {
            let file = crate::appearance::ide_settings_file(cx);
            let name = (file.as_ref().and_then(|f| f.file_name())).map(|f| f.to_string_lossy());
            let name = match u.elsewhere {
                Some(Elsewhere::Switch(_)) => Some(HARDENING_FILE.into()),
                // Its words name the file.
                Some(Elsewhere::Rights(_)) => None,
                None => name,
            };
            parts.push(match name {
                Some(f) => t!("settings-saved-in", change = &u.text, file = f.to_string()),
                None => u.text.clone(),
            });
        }
        parts.extend(self.note.clone());
        let error = self.note.is_some() && self.note == self.error;
        (parts.join(" · "), error)
    }

    /// The settings as Reset Page… leaves them.
    fn page_reset(&self) -> IdeSettings {
        let mut ide = self.ide.clone();
        copy_page(self.page, &IdeSettings::default(), &mut ide);
        ide
    }

    /// Whether Revert changes changes a setting only the person may change.
    pub(super) fn revert_guarded(&self) -> bool {
        let mut ide = self.ide.clone();
        copy_page(self.page, &self.opened, &mut ide);
        change_words::guarded(&self.ide, &ide)
    }

    /// Reset Page…: asks in the status line, with the focus on Keep (behaviour 19).
    pub fn ask_reset_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asking_reset = Some(change_words::count(&self.ide, &self.page_reset()));
        self.enter_zone(KeyZone::Status(0), window, cx);
        cx.notify();
    }

    /// Puts the page shown to `next` and says so with the number of settings changed, by Undo to
    /// be taken back as one.
    pub(super) fn change_page(
        &mut self,
        next: IdeSettings,
        said: impl FnOnce(usize) -> String,
        cx: &mut Context<Self>,
    ) {
        let before = self.ide.clone();
        self.change_ide(|s| *s = next, cx);
        self.sync_changed_fields(&before, cx);
        let n = change_words::count(&before, &self.ide);
        if before != self.ide
            && let Some(u) = &mut self.undo
        {
            u.text = said(n);
        }
        cx.notify();
    }

    /// Takes the last change back and gives the keys to the row it was made on (behaviour 20).
    pub fn undo_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(u) = self.undo.take() else {
            return;
        };
        let result = match &u.elsewhere {
            Some(Elsewhere::Switch(was)) => self.put_devc_switch_back(u.row, *was, cx),
            Some(Elsewhere::Rights(taken)) => self.give_rights_back(taken, cx),
            None => Ok(()),
        };
        if let Err(e) = result {
            self.tell(Err(e));
            cx.notify();
            return;
        }
        let undone = |t: String| t!("settings-undone", change = t);
        let said = match &u.elsewhere {
            Some(Elsewhere::Switch(was)) => {
                self.exposure_asked = None;
                Some(undone(switch_words(u.row, *was)))
            }
            Some(Elsewhere::Rights(taken)) => Some(taken.words(true)),
            None => {
                let after = self.write_ide(u.before, cx);
                self.sync_changed_fields(&after, cx);
                change_words::change(&after, &self.ide).map(undone)
            }
        };
        if self.misses() {
            self.query.clear();
            self.refresh();
        }
        if u.page != self.page {
            self.show(u.page, cx);
        } else if u.elsewhere.is_some() {
            self.read_info(cx);
        }
        self.selected = u.row.min(self.count().saturating_sub(1));
        self.row_chosen = true;
        self.leave_button(window, cx);
        self.note = said;
        cx.notify();
    }

    /// Presses button `i` of the line.
    pub(super) fn press_status(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.status_is_own(i) && crate::semantics::is_synthesized() {
            self.refuse_program();
            cx.notify();
            return;
        }
        match self.status_buttons().get(i) {
            Some(StatusButton::Undo) => self.undo_last(window, cx),
            Some(StatusButton::Keep) => {
                self.asking_reset = None;
                let at = self
                    .header_buttons()
                    .iter()
                    .position(|b| *b == "settings-restore-defaults");
                self.enter_zone(KeyZone::Header(at.unwrap_or(0)), window, cx);
            }
            Some(StatusButton::Reset) => {
                let page = self.page.shown();
                let next = self.page_reset();
                self.change_page(next, |n| t!("settings-reset-done", n = n, page = page), cx);
                self.leave_button(window, cx);
            }
            Some(b @ (StatusButton::KeepRights | StatusButton::Withdraw)) => {
                self.answer_withdraw_all(*b == StatusButton::Withdraw, window, cx);
            }
            Some(b) => self.answer_close(*b, window, cx),
            None => {}
        }
        cx.notify();
    }

    /// A program pressed what is the person's: the line says so and keeps its buttons.
    pub(super) fn refuse_program(&mut self) {
        let said = protected!("rights-ai-person-only").to_string();
        if self.undo_offered().is_some() {
            self.say_beside_undo(said);
        } else {
            self.note = Some(said);
        }
    }

    /// Whether only the person may press button `i` of the line.
    pub(super) fn status_is_own(&self, i: usize) -> bool {
        match self.status_buttons().get(i) {
            Some(StatusButton::Undo) => self.undo.as_ref().is_some_and(|u| u.guarded),
            Some(StatusButton::Reset) => change_words::guarded(&self.ide, &self.page_reset()),
            Some(StatusButton::Withdraw) => true,
            _ => false,
        }
    }

    pub(super) fn status_line(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let (text, error) = self.status_text(cx);
        let zone = self.key_zone();
        let change = self.undo.as_ref().map_or("", |u| u.text.as_str());
        let plain =
            |id: &'static str, label: String| (id, SharedString::from(label.clone()), label);
        let own: Vec<bool> = (0..self.status_buttons().len())
            .map(|i| self.status_is_own(i))
            .collect();
        let button = |(i, b): (usize, StatusButton)| {
            let (id, label, name) = match b {
                // What only the person takes back says no word of the change in a language of their own
                // (SPEC-0369 behaviour 33); the line beside it does.
                StatusButton::Undo if own[i] && own_in_use().is_some() => {
                    plain("settings-undo", protected!("settings-undo").into())
                }
                StatusButton::Undo => (
                    "settings-undo",
                    String::from(protected!("settings-undo")).into(),
                    protected!("settings-undo-name", change = change).into(),
                ),
                StatusButton::Keep => plain(
                    "settings-reset-keep",
                    protected!("settings-reset-keep").into(),
                ),
                StatusButton::Reset => plain(
                    "settings-reset-page",
                    protected!("settings-reset-now").into(),
                ),
                StatusButton::KeepRights => {
                    plain("settings-withdraw-keep", protected!("rights-keep").into())
                }
                StatusButton::Withdraw => plain(
                    "settings-withdraw-all",
                    protected!("rights-page-withdraw").into(),
                ),
                StatusButton::Stay => plain(
                    "settings-close-stay",
                    protected!("settings-close-stay").into(),
                ),
                StatusButton::Discard => plain(
                    "settings-close-discard",
                    protected!("settings-close-discard").into(),
                ),
                StatusButton::Apply => plain(
                    "settings-close-apply",
                    protected!("settings-close-apply").into(),
                ),
            };
            let effect = match b {
                StatusButton::Keep
                | StatusButton::KeepRights
                | StatusButton::Stay
                | StatusButton::Discard => Effect::None,
                // As Apply beside a field: an address may be asked.
                StatusButton::Apply => Effect::Http,
                _ if own[i] => Effect::Trust,
                _ => Effect::Write,
            };
            let on = zone == KeyZone::Status(i);
            let node = Semantics::new(Role::Button)
                .name(name)
                .test_id(id)
                .selected(on)
                .focused(on)
                .action(AxAction::Click)
                .effects(&[effect]);
            let node = if own[i] {
                node.reserved(Reserved::Settings)
            } else {
                node
            };
            div()
                .id(id)
                .flex_none()
                .h(px(24.))
                .px_2()
                .flex()
                .items_center()
                .rounded(px(4.))
                .bg(c(p.island))
                .border_1()
                .border_color(c(p.separator))
                .cursor_pointer()
                .hover(|s| s.bg(c(p.tree_hover)))
                .relative()
                .child(label)
                .when(on, |d| d.child(super::key_zones::focus_outline()))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.press_status(i, window, cx)
                }))
                .semantics(node)
        };
        div()
            .h(px(28.))
            .flex_none()
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .border_t_1()
            .border_color(c(p.separator))
            .when(error, |d| {
                d.child(crate::icon_images::icon("status/error"))
                    .text_color(c(p.status_text(Status::Error)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .relative()
                    .child(text.clone())
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(text)
                            .test_id("settings-status"),
                    ),
            )
            .children(self.status_buttons().into_iter().enumerate().map(button))
            .into_any_element()
    }
}
