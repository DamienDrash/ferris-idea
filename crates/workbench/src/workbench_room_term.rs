//! The room's strip in the Terminal tool window (`SPEC-0323` v29 behaviour 114): what others may do
//! with the shell in front, and the terminals others share, opened here in a tab that only stops
//! watching when it closes.

use ferris_idea_i18n::{protected, t};
use std::sync::{Arc, Weak};
use std::time::Duration;

use ferris_idea_remote::{HostTerminal, TermPhase};
use gpui::{Context, Entity, KeyDownEvent, WeakEntity, Window, div, prelude::*, px};
use serde_json::{Value, json};

use super::remote_host::{HostPty, host_tab_name};
use super::{WorkbenchView, c};
use crate::TerminalView;
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::palette::Palette;
use crate::room_term::{SharedTerm, Terms};
use crate::semantics::{Annotated, AxAction, Role, Semantics};

/// How long the host may take for a list or a change of the mode.
const LIMIT: Duration = Duration::from_secs(10);

/// The choices of the owner: mode, control, text.
// not-shown-from: the modes on the wire and their test ids; the buttons say `share_mode_word`
const MODES: [(&str, &str, &str); 3] = [
    ("off", "term-share-off", "Off"),
    ("read", "term-share-read", "Watch"),
    ("write", "term-share-write", "Watch and type"),
];
// not-shown-to-here

const BACK: &str = "term-strip-back";

/// What the window knows of the room's terminals.
#[derive(Default)]
pub(crate) struct TermStrip {
    terms: Terms,
    /// Another's terminals this window shows.
    joined: Vec<Joined>,
    keys: DialogKeys,
}

struct Joined {
    term: String,
    view: WeakEntity<TerminalView>,
    link: Weak<HostTerminal>,
}

/// The shell in front, as far as the room goes.
#[derive(Debug, PartialEq, Eq)]
enum Front {
    /// None, or another person's.
    None,
    /// It runs in the window, where nobody else can watch it.
    Alone,
    /// The host's, with its id once the host has said it.
    Own(Option<String>),
}

impl WorkbenchView {
    /// `room.term`: another member changed what others may do with their terminal.
    pub(super) fn room_term_event(&mut self, params: &Value, cx: &mut Context<Self>) {
        let own = self.room_view().map(|v| v.own().to_owned());
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        if own.is_none() {
            return;
        }
        if let Some(note) = r.room.terms.terms.news(params) {
            self.status = Some(note);
        }
        self.room_term_follow();
        cx.notify();
    }

    /// Asks what is shared, after the window learned the room's state or somebody left.
    pub(super) fn room_term_load(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.remote_project.as_ref().map(|r| r.live.clone()) else {
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { live.host_call("term.list", json!({}), LIMIT) });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = task.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if this.room_view().is_some()
                    && let Some(r) = this.remote_project.as_mut()
                {
                    r.room.terms.terms = Terms::from_list(&answer);
                    this.room_term_follow();
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The window is in no room any more.
    pub(super) fn room_term_end(&mut self) {
        if let Some(r) = self.remote_project.as_mut() {
            r.room.terms.terms = Terms::default();
        }
        self.room_term_follow();
    }

    /// The tabs of others' terminals take typing exactly while their owners allow it.
    fn room_term_follow(&mut self) {
        let Some(strip) = self.remote_project.as_mut().map(|r| &mut r.room.terms) else {
            return;
        };
        strip.joined.retain(|j| j.link.strong_count() > 0);
        for j in &strip.joined {
            if let Some(link) = j.link.upgrade() {
                link.set_typing(strip.terms.may_type(&j.term));
            }
        }
    }

    fn terminal_in_front(&self, cx: &gpui::App) -> Front {
        let Some(view) = self.terminal() else {
            return Front::None;
        };
        if view.read(cx).is_watched() {
            return Front::None;
        }
        self.own_terminal(&view).map_or(Front::Alone, Front::Own)
    }

    /// What others may do with the shell in front; `None` when it is not one to share (window
    /// tests).
    pub fn terminal_mode(&self, cx: &gpui::App) -> Option<&'static str> {
        let Front::Own(Some(id)) = self.terminal_in_front(cx) else {
            return None;
        };
        let terms = &self.remote_project.as_ref()?.room.terms.terms;
        Some(terms.own.get(&id).copied().unwrap_or("off"))
    }

    /// The rows of the terminals others share (window tests).
    pub fn shared_terminals(&self) -> Vec<String> {
        let may = self.may_run_in_room();
        self.shared_terms().iter().map(|t| t.label(may)).collect()
    }

    fn shared_terms(&self) -> &[SharedTerm] {
        match self.remote_project.as_ref() {
            Some(r) if r.room.view.is_some() => &r.room.terms.terms.others,
            _ => &[],
        }
    }

    /// Whether the Terminal tool window opens for others' terminals alone: this window has none and
    /// may not start one.
    pub(super) fn only_watches_terminals(&self) -> bool {
        self.terminals.is_empty()
            && !self.shared_terms().is_empty()
            && self
                .room_view()
                .and_then(|v| v.own_role())
                .is_some_and(|r| !matches!(r, "runner" | "admin"))
    }

    /// The strip's controls as they are seen; none outside a room.
    fn term_controls(&self, cx: &gpui::App) -> Vec<Control> {
        if self.room_view().is_none() {
            return Vec::new();
        }
        let front = self.terminal_in_front(cx);
        let own = MODES.iter().filter(|_| matches!(front, Front::Own(_)));
        let mut ids: Vec<String> = own.map(|(_, id, _)| (*id).to_owned()).collect();
        ids.extend((0..self.shared_terms().len()).map(|i| format!("term-open-shared-{i}")));
        if ids.is_empty() && front != Front::Alone {
            return Vec::new();
        }
        ids.push(BACK.to_owned());
        ids.into_iter().map(Control::button).collect()
    }

    /// The strip follows the focus before it is drawn; when the control that had it goes, the shell
    /// gets it.
    pub(super) fn sync_term_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let controls = self.term_controls(cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        if r.room.terms.keys.follow(&controls, window, cx) {
            self.leave_term_strip(window, cx);
        }
    }

    /// Back to the shell; without one, to the editor.
    fn leave_term_strip(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminals.is_empty() {
            self.focus_active(window, cx);
        } else {
            self.focus_terminal(window, cx);
        }
    }

    /// The focus goes to the strip's first control.
    pub(super) fn focus_term_strip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_term_keys(window, cx);
        let first = self.term_controls(cx).into_iter().next();
        if let (Some(first), Some(r)) = (first, self.remote_project.as_ref()) {
            r.room.terms.keys.focus(&first.id, window, cx);
        }
    }

    /// *Share Terminal in Room…*: the focus goes into the strip, since the shell takes Tab.
    pub(super) fn share_terminal_in_room(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.room_view().is_none() {
            self.status = Some(t!("d2-term-no-room"));
            cx.notify();
            return;
        }
        if self.terminals.is_empty() || !self.show_terminal {
            self.show_terminal = false;
            self.toggle_terminal(window, cx);
        }
        self.focus_term_strip(window, cx);
        cx.notify();
    }

    /// Tab, Shift+Tab, Space, Enter and Escape in the strip.
    fn on_term_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_term_keys(window, cx);
        let controls = self.term_controls(cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let keys = &mut r.room.terms.keys;
        if keys.focused().is_none() {
            return;
        }
        match keys.key(e, &controls, window, cx) {
            DialogKey::Pass => return,
            DialogKey::Taken | DialogKey::Refused(_) => {}
            DialogKey::Close => self.press_term(BACK, window, cx),
            DialogKey::Press(id) => self.press_term(&id, window, cx),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// What a click on the strip's control `id` and a key do.
    fn press_term(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if id == BACK {
            self.leave_term_strip(window, cx);
        } else if let Some((mode, ..)) = MODES.iter().find(|(_, m, _)| *m == id) {
            self.room_term_share(mode, cx);
        } else if let Some(shared) = id
            .strip_prefix("term-open-shared-")
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| self.shared_terms().get(i).cloned())
        {
            self.room_term_open(&shared, window, cx);
        }
    }

    /// The owner's choice for the shell in front.
    fn room_term_share(&mut self, mode: &'static str, cx: &mut Context<Self>) {
        let live = self.remote_project.as_ref().map(|r| r.live.clone());
        let (Some(live), Front::Own(term)) = (live, self.terminal_in_front(cx)) else {
            return;
        };
        let Some(term) = term else {
            self.status = Some(t!("d2-term-starting"));
            cx.notify();
            return;
        };
        let params = json!({ "term": term, "mode": mode });
        let task = cx
            .background_executor()
            .spawn(async move { live.host_call("term.share", params, LIMIT) });
        cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                match (answer, this.remote_project.as_mut()) {
                    (Ok(_), Some(r)) => {
                        r.room.terms.terms.own.insert(term, mode);
                    }
                    (Err(e), _) => {
                        this.status = Some(t!("d2-debug-cannot-share", why = e.message.as_str()))
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// *Open* beside another member's terminal: its tab, which there is once.
    fn room_term_open(&mut self, shared: &SharedTerm, window: &mut Window, cx: &mut Context<Self>) {
        // The person's saved tabs come back first; none of their shells starts before it is shown.
        self.restore_terminals(window, cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let open: Option<Entity<TerminalView>> = (r.room.terms.joined.iter())
            .filter(|j| j.term == shared.term)
            .filter(|j| {
                let link = j.link.upgrade();
                link.is_some_and(|l| l.phase() != TermPhase::Ended)
            })
            .find_map(|j| j.view.upgrade());
        if let Some((tab, _)) = open.and_then(|v| self.locate_terminal(&v)) {
            self.select_terminal_tab(tab, window, cx);
            return;
        }
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        // Held by the view alone: closing its tab stops watching.
        let link = Arc::new(HostTerminal::join(r.live.clone(), &shared.term));
        link.set_typing(shared.write);
        let weak = Arc::downgrade(&link);
        let look = Arc::clone(&link);
        let opener: crate::terminal_view::LinkOpener = Box::new(move |rows, cols| {
            link.resize(cols, rows);
            Arc::new(HostPty(link))
        });
        let note = Arc::new(move || match look.phase() {
            TermPhase::Ended if look.unshared() => Some(t!("d2-term-not-shared")),
            TermPhase::Ended => Some(t!("d2-term-ended")),
            TermPhase::Reconnecting => Some(t!("d2-term-reconnecting")),
            _ => None,
        });
        let root = r.stand_in.clone();
        let view = cx.new(|cx| TerminalView::watched(root, opener, note, cx));
        r.room.terms.joined.push(Joined {
            term: shared.term.clone(),
            view: view.downgrade(),
            link: weak,
        });
        let name = host_tab_name(
            &t!("d2-term-tab", name = shared.by.as_str()),
            &self.terminal_tabs(),
        );
        self.add_terminal_tab(Some(view), Some(name), window, cx);
        self.show_terminal = true;
        self.focus_terminal(window, cx);
        cx.notify();
    }

    /// The strip above the shell in front; nothing outside a room.
    pub(super) fn terminal_strip(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.term_controls(cx).is_empty() {
            return None;
        }
        let keys = &self.remote_project.as_ref()?.room.terms.keys;
        let p = Palette::current();
        let row = || {
            div()
                .h(px(30.))
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .px_3()
                .border_b_1()
                .border_color(c(p.separator))
        };
        let button = |id: &str, text: &str, name: &str, on: bool| {
            let pressed = id.to_owned();
            let element = gpui::SharedString::from(id.to_owned());
            let control = crate::metrics::button(element, text.to_owned(), on)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(name)
                        .test_id(id)
                        .focused(keys.focused() == Some(id))
                        .action(AxAction::Click),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.press_term(&pressed, window, cx);
                    // The press gave the button the focus; the person goes on typing in the shell.
                    if MODES.iter().any(|(_, m, _)| *m == pressed) {
                        this.leave_term_strip(window, cx);
                    }
                    cx.notify();
                }));
            keys.framed(id, control)
        };
        let text = if self.terminals.is_empty() {
            t!("d2-term-back-editor")
        } else {
            t!("d2-term-back-terminal")
        };
        let mut rows = Vec::new();
        match self.terminal_in_front(cx) {
            Front::None => {}
            Front::Alone => rows.push(
                row().child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_ellipsis()
                        .text_color(c(p.ui_muted))
                        .child(t!("d2-term-yours-alone")),
                ),
            ),
            Front::Own(_) => {
                let mode = self.terminal_mode(cx).unwrap_or("off");
                let title = div()
                    .text_color(c(p.ui_muted))
                    .child(protected!("d2-others-may").to_string());
                let choices = row().child(title).children(MODES.map(|(m, id, _)| {
                    let text = crate::room_term::share_mode_word(m);
                    button(id, &text, &text, m == mode).into_any_element()
                }));
                rows.push(choices.child(div().flex_1()));
            }
        }
        let may_run = self.may_run_in_room();
        for (i, s) in self.shared_terms().iter().enumerate() {
            let name = t!("d2-term-open-of", name = s.by.as_str());
            let id = format!("term-open-shared-{i}");
            rows.push(
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_ellipsis()
                            .child(s.label(may_run)),
                    )
                    .child(button(&id, &t!("d2-term-open"), &name, false)),
            );
        }
        // The last control, at the end of the last row.
        if let Some(row) = rows.pop() {
            rows.push(row.child(button(BACK, &text, &text, false)));
        }
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .on_key_down(cx.listener(Self::on_term_key))
                .children(rows)
                .into_any_element(),
        )
    }
}
