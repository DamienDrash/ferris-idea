//! The question before assistive tools read the text of a file that may hold credentials, and the line
//! that shows while they can (`SPEC-0319` v22 behaviour 45g). Only the person answers it: no key of a
//! program, held, at once or where a program's Tab led, and none where keys have no known sender.

use std::time::Instant;

use ferris_idea_i18n::{protected, t};
use gpui::{ClickEvent, EventEmitter, KeyDownEvent, Subscription};

use super::*;
use crate::ai_chat_view::KEY_SETTLE;
use crate::context_menu::{MenuEntry, MenuItem};
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::editor_layout::GroupId;
use crate::editor_view::Release;
use crate::semantics::{self, Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::tool_keys::NotYours;

/// Asks, or hides the text again.
const ACTION: &str = "FerrisIDEA.ReleaseHeldBackText";
const KEEP: &str = "release-text-keep";
const SHOW: &str = "release-text-show";

/// The open question.
pub(super) struct Asked {
    view: Entity<ReleaseQuestion>,
    _answer: Subscription,
}

/// The person's answer.
#[derive(Clone, Copy)]
struct Answer {
    show: bool,
}

/// The question for one file.
pub(super) struct ReleaseQuestion {
    /// The file as it was when it was asked about.
    release: Release,
    keys: DialogKeys,
    opened: Instant,
    /// Why a key did nothing.
    note: Option<String>,
    focus: FocusHandle,
}

impl EventEmitter<Answer> for ReleaseQuestion {}

/// `text` without signs that would change how the question around it reads.
fn plain(text: &str) -> String {
    let turns = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.chars()
        .map(|c| match c.is_control() || turns(c) {
            true => '\u{fffd}',
            false => c,
        })
        .collect()
}

fn controls() -> [Control; 2] {
    [Control::button(KEEP), Control::button(SHOW).decides(true)]
}

impl ReleaseQuestion {
    pub(super) fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if e.keystroke.key == "tab" {
            self.note = None;
        }
        let refused = match self.keys.key(e, &controls(), window, cx) {
            DialogKey::Pass => return,
            DialogKey::Taken => {
                // A key right after Tab was meant for something else.
                if e.keystroke.key == "tab" {
                    self.keys.wait();
                }
                None
            }
            DialogKey::Close => {
                cx.emit(Answer { show: false });
                None
            }
            DialogKey::Refused(why) => Some(why.text_in_dialog()),
            DialogKey::Press(id) if id == SHOW => {
                if semantics::key_without_origin() {
                    Some(NotYours::NoOrigin.text())
                } else {
                    cx.emit(Answer { show: true });
                    None
                }
            }
            DialogKey::Press(_) => {
                cx.emit(Answer { show: false });
                None
            }
        };
        if refused.is_some() {
            self.note = refused;
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn button(&self, id: &'static str, label: String, cx: &mut Context<Self>) -> gpui::Div {
        let show = id == SHOW;
        let said = Semantics::new(Role::Button)
            .name(label.clone())
            .test_id(id)
            .action(AxAction::Click)
            .focused(self.keys.focused() == Some(id))
            .effects(&[if show { Effect::Trust } else { Effect::None }])
            .reserved(Reserved::Secret);
        let button = crate::metrics::button(id, label, !show)
            .relative()
            .semantics(said)
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                // Keys are judged when they go down. A click at once was meant for what lay here before.
                let click = !matches!(e, ClickEvent::Keyboard(_));
                let theirs = !semantics::is_made_here() && this.opened.elapsed() >= KEY_SETTLE;
                if click && (!show || theirs) {
                    cx.emit(Answer { show });
                }
            }));
        self.keys.framed(id, button)
    }
}

impl Render for ReleaseQuestion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        self.keys.sync("ask", true, &controls(), KEEP, window, cx);
        let path = self.release.path();
        let name = path.file_name().unwrap_or(path.as_os_str());
        let title = String::from(protected!(
            "release-ask-title",
            file = plain(&name.to_string_lossy())
        ));
        let line = |id: &'static str, text: String| {
            let said = Semantics::new(Role::Label).name(text.clone()).test_id(id);
            div().relative().semantics(said).child(text)
        };
        let keep = self.button(KEEP, protected!("release-ask-keep").into(), cx);
        let show = self.button(SHOW, protected!("release-ask-show").into(), cx);
        let click = semantics::keys_have_no_origin(cx)
            .then(|| line("release-text-click", protected!("release-ask-click").into()));
        div()
            .id("release-text")
            .relative()
            .semantics(semantics::for_the_person(
                "release-text",
                title.clone(),
                Reserved::Secret,
            ))
            .track_focus(&self.focus)
            .occlude()
            .on_key_down(cx.listener(Self::on_key))
            .w(px(520.))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(8.))
            .border_1()
            .border_color(c(p.separator))
            .bg(c(p.island))
            .shadow_lg()
            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(title))
            .children(crate::language::own_words())
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(plain(&path.to_string_lossy())),
            )
            .child(line(
                "release-text-why",
                protected!("release-ask-why").into(),
            ))
            .children(click)
            .children(
                self.note
                    .clone()
                    .map(|note| line("release-text-note", note).text_color(c(p.error_text))),
            )
            .child(div().flex().justify_end().gap_2().child(keep).child(show))
    }
}

/// The entry in the menu of a tab whose file is held back.
pub(super) fn tab_entry(editor: &EditorView) -> Option<MenuEntry> {
    let label = match editor.released() {
        Some(_) => t!("editor-hide-from-readers"),
        None => editor.releasable().map(|_| t!("editor-show-to-readers"))?,
    };
    Some(MenuEntry::Item(MenuItem {
        label,
        action: ACTION.into(),
        enabled: true,
        checked: false,
    }))
}

impl WorkbenchView {
    pub(super) fn release_question(&self) -> Option<Entity<ReleaseQuestion>> {
        self.release_ask.as_ref().map(|asked| asked.view.clone())
    }

    /// `FerrisIDEA.ReleaseHeldBackText`: hides the text of the file in front again, or asks whether
    /// assistive tools may read it.
    pub(super) fn release_or_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor_entity() else {
            return;
        };
        if editor.read(cx).released().is_some() {
            self.hide_again(&editor, cx);
            return;
        }
        let Some(release) = editor.read(cx).releasable() else {
            self.status = Some(t!("editor-nothing-held-back"));
            cx.notify();
            return;
        };
        let view = cx.new(|cx| ReleaseQuestion {
            release,
            keys: DialogKeys::after_a_press(),
            opened: Instant::now(),
            note: None,
            focus: cx.focus_handle(),
        });
        let answered = |this: &mut Self,
                        asked: &Entity<ReleaseQuestion>,
                        answer: &Answer,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            this.release_ask = None;
            if answer.show {
                let release = asked.read(cx).release.clone();
                for view in this.views_of(release.path()) {
                    view.update(cx, |e, cx| {
                        e.release(Some(release.clone()));
                        cx.notify();
                    });
                }
            }
            this.focus_editor(window, cx);
            cx.notify();
        };
        let _answer = cx.subscribe_in(&view, window, answered);
        window.focus(&view.read(cx).focus(), cx);
        self.release_ask = Some(Asked { view, _answer });
        cx.notify();
    }

    fn hide_again(&mut self, editor: &Entity<EditorView>, cx: &mut Context<Self>) {
        editor.update(cx, |e, _| e.end_release());
        let path = editor.read(cx).file_path().map(Path::to_path_buf);
        for view in path.map(|p| self.views_of(&p)).unwrap_or_default() {
            view.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    /// The line above the text of group `gid` while assistive tools can read a held back file.
    pub(super) fn released_line(&self, gid: GroupId, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let path = self.group_tabs(gid)?.active_path().cloned()?;
        let editor = self.group_editor(gid, &path)?;
        editor.read(cx).released()?;
        let p = Palette::current();
        let id = |name: &str| match gid == crate::editor_layout::MAIN {
            true => name.to_owned(),
            false => format!("{name}-{gid}"),
        };
        let text = protected!("editor-released-line").to_string();
        let hide = t!("editor-hide-again");
        let button = crate::metrics::button(
            gpui::SharedString::from(id("editor-hide-again")),
            hide.clone(),
            false,
        )
        .relative()
        .semantics(
            Semantics::new(Role::Button)
                .name(hide)
                .test_id(id("editor-hide-again"))
                .action(AxAction::Click)
                .effects(&[Effect::None]),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.hide_again(&editor, cx)));
        let said = Semantics::new(Role::Label)
            .name(text.clone())
            .test_id(id("editor-released"));
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(c(p.separator))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .semantics(said)
                        .text_color(c(p.status_text(crate::palette::Status::Warning)))
                        .child(text),
                )
                .child(button),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_name_does_not_turn_the_question() {
        assert_eq!(super::plain(".env\n\u{202e}x"), ".env\u{fffd}\u{fffd}x");
        assert_eq!(super::plain("пароль.key"), "пароль.key");
    }
}
