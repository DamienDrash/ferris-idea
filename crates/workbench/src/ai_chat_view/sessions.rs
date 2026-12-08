//! Sessions in the AI Chat window (`SPEC-0363` behaviours 2, 3, 5, 6, 13, 15): the header's session
//! switcher with its popup of groups, the needs-you count, the + menu that starts chats and
//! agents, the Find agents dialog, and the chats as sessions of their own. The registry in
//! `ferris_idea_core::ai_sessions` owns the sessions; the window shows one of them and keeps the
//! conversations of the chats it does not show.

use std::collections::HashMap;

use ferris_idea_ai::{Attachment, Message};
use ferris_idea_core::ai_sessions::{self as sessions, FocusRequest, Group, Kind, Say, Session};
use gpui::{AnyElement, Context, Div, FontWeight, KeyDownEvent, Window, div, prelude::*, px};

use super::{AiChatView, Asked};
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

/// The pseudo session shown while the Claude Code start card is open (behaviour 57).
pub(super) const CLAUDE_START: &str = "claude-code-start";

/// The popups of the window's header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Popup {
    /// The session switcher (behaviour 13).
    Switcher,
    /// The + menu (behaviour 3).
    New,
    /// The Find agents dialog (behaviour 3).
    Find,
    /// "Continue this Claude Code session?" for an earlier session (behaviour 15).
    Continue(String),
    /// ⋯ (More) of the shown session (behaviour 4).
    More,
}

impl Popup {
    fn name(&self) -> &'static str {
        match self {
            Popup::Switcher => "switcher",
            Popup::New => "new",
            Popup::Find => "find_agents",
            Popup::Continue(_) => "continue",
            Popup::More => "more",
        }
    }
}

/// The conversation of a chat that is not shown (behaviour 6).
#[derive(Default)]
pub(super) struct Conversation {
    messages: Vec<Message>,
    asked: HashMap<usize, Asked>,
    answers: Vec<String>,
    shown_answer: usize,
    attachments: Vec<Attachment>,
    error: Option<String>,
    info: Option<String>,
}

/// Secrets masked in agent words.
fn mask(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

/// What the switcher holds while it is open: the rows' order and groups (behaviour 13).
pub(super) type Held = Vec<(String, Group)>;

impl AiChatView {
    pub(super) fn say(&self) -> Say<'static> {
        Say {
            now: sessions::unix_now(),
            offset: crate::git_log_model::local_offset_cached(),
            mask: &mask,
        }
    }

    /// The sessions as last looked at (tests, MCP state).
    pub fn sessions(&self) -> &[Session] {
        &self.latest
    }

    /// The id of the session shown (behaviour 1).
    pub fn shown_session(&self) -> &str {
        &self.shown
    }

    /// The status sentence of session `id` as drawn.
    pub fn sentence_of(&self, id: &str) -> Option<String> {
        let say = self.say();
        self.latest
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.sentence(&say))
    }

    /// The sessions that need the person, counted in the header (behaviour 16).
    pub fn needs_you(&self) -> usize {
        self.latest.iter().filter(|s| s.needs_you).count()
    }

    /// Whether the window has more than one session (behaviour 5: groups and the count only then).
    pub(super) fn several(&self) -> bool {
        self.latest
            .iter()
            .filter(|s| s.kind != Kind::ClaudeCodeEarlier)
            .count()
            > 1
    }

    /// One look at the sessions, four times a second whether the window is shown or not: Claude
    /// Code's events are read, the chat's state handed over, the view changes of MCP applied
    /// (behaviour 74) and the view published (behaviour 73).
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        let pending = ferris_idea_claude_link::state(&self.root).map_or(0, |s| s.pending_diffs);
        // "Show No sign of life after" (`SPEC-0363` behaviours 11, 72).
        if let Some(set) = cx.try_global::<crate::appearance::CurrentIdeSettings>() {
            self.sessions_registry
                .set_silence(set.0.ai.sessions.no_sign_of_life_secs);
        }
        // The poll also sends queued prompts that are due (`SPEC-0363` behaviour 52), the reason
        // for Don't allow first (behaviour 27); a chat's are the window's to send.
        self.sessions_registry.poll(pending);
        self.send_due_chats(cx);
        let model = super::chat_model(cx).0;
        let title = self
            .messages
            .iter()
            .find(|m| m.role == "user")
            .map(|_| self.asked.values().next().map(|a| a.question.clone()))
            .and_then(|q| q);
        self.sessions_registry
            .update_chat(&self.chat_id, &model, title.as_deref(), self.busy);
        if let Some(agents) = &self.agents {
            let names = agents.read(cx).names();
            self.sessions_registry.set_names(names);
        }
        let latest = self.sessions_registry.sessions();
        for r in self.sessions_registry.take_requests() {
            match r {
                FocusRequest::Show(id) => self.show_session(&id, None, cx),
                FocusRequest::NextNeedsYou | FocusRequest::PreviousNeedsYou => {
                    let forward = r == FocusRequest::NextNeedsYou;
                    if let Some(id) = sessions::next_needs_you(&latest, Some(&self.shown), forward)
                    {
                        self.show_session(&id, None, cx);
                    }
                }
                FocusRequest::OpenSwitcher => self.open_popup(Popup::Switcher, None, cx),
                FocusRequest::ClosePopup => self.close_popup(cx),
            }
        }
        // A session that ended and went (a closed chat, a dropped agent) leaves the chat shown.
        if self.shown != CLAUDE_START && !latest.iter().any(|s| s.id == self.shown) {
            self.shown = self.chat_id.clone();
        }
        self.sessions_registry.seen(&self.shown);
        self.sessions_registry.set_view(sessions::ViewState {
            shown: Some(self.shown.clone()),
            popup: self.popup.as_ref().map(|p| p.name().to_owned()),
            needs_you: latest.iter().filter(|s| s.needs_you).count(),
        });
        let say = self.say();
        let drawn: Vec<(String, String, u64)> = latest
            .iter()
            .map(|s| (s.id.clone(), s.sentence(&say), s.since / 10))
            .collect();
        self.latest = latest;
        self.tell(&say, cx);
        if drawn != self.drawn {
            self.drawn = drawn;
            cx.notify();
        }
    }

    /// Shows session `id` (behaviours 1, 13); with a window the focus goes to what the session
    /// needs from the person, without one (MCP) it stays where it is (behaviour 21).
    pub fn show_session(&mut self, id: &str, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let mut focus_window = None;
        self.popup = None;
        self.held = None;
        if let Some(session) = id.strip_prefix("earlier-") {
            self.popup = Some(Popup::Continue(session.to_owned()));
            cx.notify();
            return;
        }
        if self
            .latest
            .iter()
            .any(|s| s.id == id && s.kind == Kind::Chat)
            || id == self.chat_id
        {
            if id != self.chat_id && !self.switch_chat(id) {
                cx.notify();
                return;
            }
        } else if id != CLAUDE_START {
            let agents = self.ensure_agents(cx);
            let needs = self.latest.iter().any(|s| s.id == id && s.needs_you);
            agents.update(cx, |a, cx| a.select(id, cx));
            focus_window = window.filter(|_| needs);
        }
        // Each session keeps what was typed for it (`SPEC-0363` behaviour 1).
        if self.shown != id {
            let typed = self.question(cx);
            let back = self.drafts.remove(id).unwrap_or_default();
            self.drafts.insert(self.shown.clone(), typed);
            self.input.update(cx, |f, cx| f.set_text(&back, cx));
        }
        self.shown = id.to_owned();
        self.sessions_registry.seen(id);
        // A session that needs the person shows its dock with the focus on it, never on Allow;
        // a question puts it into the composer (`SPEC-0363` behaviours 18, 30, 32).
        if let Some(window) = focus_window {
            let answer = self.agents.as_ref().is_some_and(|a| {
                a.read(cx).needed_of(id) == Some(crate::agents_view::Needed::Answer)
            });
            if answer {
                self.focus_answer(window, cx);
            } else {
                self.focus_dock(window);
            }
        }
        cx.notify();
    }

    /// Puts the shown chat's conversation away and takes chat `id`'s; refused while an answer
    /// arrives, which streams into the shown conversation.
    fn switch_chat(&mut self, id: &str) -> bool {
        if self.busy {
            self.info = Some("Stop the answer or wait for it before showing another chat".into());
            return false;
        }
        let away = Conversation {
            messages: std::mem::take(&mut self.messages),
            asked: std::mem::take(&mut self.asked),
            answers: std::mem::take(&mut self.answers),
            shown_answer: self.shown_answer,
            attachments: std::mem::take(&mut self.attachments),
            error: self.error.take(),
            info: self.info.take(),
        };
        self.chats.insert(self.chat_id.clone(), away);
        let back = self.chats.remove(id).unwrap_or_default();
        self.messages = back.messages;
        self.asked = back.asked;
        self.answers = back.answers;
        self.shown_answer = back.shown_answer;
        self.attachments = back.attachments;
        self.error = back.error;
        self.info = back.info;
        self.preview = None;
        self.pending_link = None;
        self.copied = None;
        self.code_scroll.clear();
        self.chat_id = id.to_owned();
        true
    }

    /// New chat (⌘N, behaviours 3, 6): a new chat session; the earlier ones stay in the
    /// switcher. An empty chat is shown instead of making another.
    pub fn new_chat(&mut self, cx: &mut Context<Self>) {
        self.popup = None;
        if self.messages.is_empty() {
            self.shown = self.chat_id.clone();
            cx.notify();
            return;
        }
        if self.busy {
            self.info = Some("Stop the answer or wait for it before starting a new chat".into());
            cx.notify();
            return;
        }
        let id = self.sessions_registry.new_chat(&super::chat_model(cx).0);
        self.switch_chat(&id);
        self.shown = id;
        self.look(cx);
        cx.notify();
    }

    /// Opens popup `p`; the switcher holds its rows' order until it closes (behaviour 13).
    pub(super) fn open_popup(
        &mut self,
        p: Popup,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if p == Popup::New || p == Popup::Find {
            let agents = self.ensure_agents(cx);
            agents.update(cx, |a, _| a.reload());
        }
        if p == Popup::Switcher {
            // The rows the switcher holds are the ones of this moment, not of the last look.
            self.look(cx);
            self.read_inbox_count(cx);
        }
        self.held = (p == Popup::Switcher).then(|| {
            sessions::grouped(&self.latest)
                .into_iter()
                .flat_map(|(g, rows)| rows.into_iter().map(move |s| (s.id.clone(), g)))
                .collect()
        });
        self.filter.clear();
        self.cursor = 0;
        self.popup = Some(p);
        if let Some(window) = window {
            window.focus(&self.popup_focus);
        }
        cx.notify();
    }

    /// Closes the popup and asks the workbench for the agent inbox (behaviour 59).
    pub fn open_inbox(&mut self, cx: &mut Context<Self>) {
        self.close_popup(cx);
        cx.emit(super::AiChatEvent::OpenInbox);
    }

    /// Closes the open popup; the switcher's rows move to their groups again.
    pub(super) fn close_popup(&mut self, cx: &mut Context<Self>) {
        self.popup = None;
        self.held = None;
        cx.notify();
    }

    /// The switcher's rows in their groups: in the held order while open, new sessions at the end
    /// of their group, filtered by name and title (behaviour 13).
    fn switcher_rows(&self) -> Vec<(Group, Vec<Session>)> {
        let fresh = sessions::grouped(&self.latest);
        let mut order: Vec<(String, Group)> = self.held.clone().unwrap_or_default();
        for (g, rows) in &fresh {
            for s in rows {
                if !order.iter().any(|(id, _)| *id == s.id) {
                    order.push((s.id.clone(), *g));
                }
            }
        }
        let filter = self.filter.to_lowercase();
        let mut out: Vec<(Group, Vec<Session>)> = Vec::new();
        for g in [
            Group::NeedsYou,
            Group::Running,
            Group::ChatsAndIdle,
            Group::Earlier,
        ] {
            let rows: Vec<Session> = order
                .iter()
                .filter(|(_, og)| *og == g)
                .filter_map(|(id, _)| self.latest.iter().find(|s| s.id == *id).cloned())
                .filter(|s| {
                    filter.is_empty()
                        || s.name.to_lowercase().contains(&filter)
                        || s.title
                            .as_deref()
                            .is_some_and(|t| t.to_lowercase().contains(&filter))
                })
                .collect();
            if !rows.is_empty() {
                out.push((g, rows));
            }
        }
        out
    }

    /// The ids the switcher's keys move through, in drawn order, then its two items.
    fn switcher_targets(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .switcher_rows()
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|s| s.id))
            .collect();
        ids.push("new-chat".into());
        ids.push("new-session".into());
        ids.push("inbox".into());
        ids
    }

    /// Keys of the open popup (behaviour 13): ↑/↓, Enter, Escape, typing filters the switcher.
    pub(super) fn popup_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(popup) = self.popup.clone() else {
            return false;
        };
        let k = &event.keystroke;
        if k.key == "escape" {
            self.close_popup(cx);
            return true;
        }
        if popup != Popup::Switcher {
            return false;
        }
        let targets = self.switcher_targets();
        match k.key.as_str() {
            "down" => self.cursor = (self.cursor + 1).min(targets.len() - 1),
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "enter" => {
                let target = targets.get(self.cursor).cloned().unwrap_or_default();
                self.activate(&target, window, cx);
            }
            "backspace" => {
                self.filter.pop();
                self.cursor = 0;
            }
            _ => match k.key_char.as_deref() {
                Some(ch)
                    if !k.modifiers.platform
                        && !k.modifiers.control
                        && ch.chars().all(|c| !c.is_control()) =>
                {
                    self.filter.push_str(ch);
                    self.cursor = 0;
                }
                _ => return false,
            },
        }
        cx.notify();
        true
    }

    /// Enter or a click on a switcher row or item.
    fn activate(&mut self, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        match target {
            "new-chat" => self.new_chat(cx),
            "new-session" => self.open_popup(Popup::New, Some(window), cx),
            "inbox" => self.open_inbox(cx),
            id => self.show_session(id, Some(window), cx),
        }
    }

    /// The status icon of `s` (behaviour 7), with the terminal marker for Claude Code.
    fn status_icon(s: &Session) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(crate::icon_images::icon(s.status.icon()))
            .when(s.kind == Kind::ClaudeCode, |d| {
                d.child(div().text_xs().child("›_"))
            })
    }

    /// "Claude via: API key · My plan" beside a Claude chat's model (`SPEC-0368` behaviour 1):
    /// one click switches; the first switch to the plan asks in the settings (behaviour 3). Only
    /// the person switches (`Effect::Trust`).
    fn claude_via(cx: &mut Context<Self>) -> Option<AnyElement> {
        let ai = crate::appearance::ide_settings(cx).ai;
        if ferris_idea_ai::subscription::Cli::from_id(&ai.subscription)
            != Some(ferris_idea_ai::subscription::Cli::Claude)
        {
            return None;
        }
        let p = Palette::current();
        let plan = ai.claude_backend() == ferris_idea_core::ClaudeBackend::Plan;
        let label = if plan { "via My plan" } else { "via API key" };
        Some(
            div()
                .id("ai-claude-via")
                .flex_none()
                .px_1()
                .rounded(px(4.))
                .text_xs()
                .text_color(c(p.ui_dim))
                .hover(|s| s.bg(c(p.tree_hover)))
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name("Claude via: API key · My plan")
                        .value(if plan { "My plan" } else { "API key" })
                        .test_id("ai-claude-via")
                        .action(AxAction::Click)
                        .effects(&[Effect::Trust]),
                )
                .child(label)
                .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let mut s = crate::appearance::ide_settings(cx);
                    if plan {
                        s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::ApiKey);
                    } else if s.ai.claude_plan_confirmed {
                        s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
                    } else {
                        cx.emit(super::AiChatEvent::SwitchClaudeToPlan);
                        return;
                    }
                    let _ = crate::appearance::set_ide_settings(s, cx);
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// The header's switcher: the shown session's icon, name, title and status word; the title
    /// is shortened first (behaviour 2).
    pub(super) fn switcher_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let say = self.say();
        let shown = self.latest.iter().find(|s| s.id == self.shown).cloned();
        let (model, details) = super::chat_model(cx);
        let label = match &shown {
            _ if self.shown == CLAUDE_START => "Claude Code (Terminal) — new session".to_owned(),
            Some(s) => s.sentence(&say),
            None => format!("Chat · {model}"),
        };
        let chat =
            shown.as_ref().is_none_or(|s| s.kind == Kind::Chat) && self.shown != CLAUDE_START;
        let open = self.popup == Some(Popup::Switcher);
        div()
            .id("ai-session-switcher")
            .flex_1()
            .min_w_0()
            // Nothing of the switcher draws over the needs-you count (hand test 221 finding h).
            .overflow_hidden()
            .h(px(22.))
            .px_1()
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|s| s.bg(c(p.tree_hover)))
            .when(open, |d| d.bg(c(p.tree_selection_inactive)))
            .relative()
            .semantics(
                Semantics::new(Role::ComboBox)
                    .name(label)
                    .value(shown.as_ref().map_or("Ready", |s| s.status.word()))
                    .expanded(open)
                    .test_id("ai-session-switcher")
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .when_some(shown.clone(), |d, s| d.child(Self::status_icon(&s)))
            .when(chat, |d| {
                d.child(div().flex_none().child("Chat ·"))
                    .child(
                        div()
                            .id("ai-model")
                            .min_w_0()
                            .truncate()
                            .text_color(c(p.ui_muted))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(model.clone())
                                    .description(details.join("\n"))
                                    .test_id("ai-model"),
                            )
                            .child(model.clone())
                            .tip_text(
                                "ai-model-tip",
                                ferris_idea_ui::tooltip::Tip {
                                    title: model.clone(),
                                    shortcut: String::new(),
                                    details,
                                },
                            ),
                    )
                    .when_some(Self::claude_via(cx), |d, via| d.child(via))
            })
            .when(!chat, |d| {
                let text = match &shown {
                    Some(s) => say.words(&s.name),
                    None => "Claude Code (Terminal)".into(),
                };
                d.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text),
                )
            })
            .when_some(
                shown
                    .as_ref()
                    .and_then(|s| s.title.as_deref().map(|t| say.words(t))),
                |d, t| {
                    d.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(c(p.ui_muted))
                            .child(t),
                    )
                },
            )
            .child(div().flex_1())
            .when_some(shown.filter(|s| s.kind != Kind::Chat), |d, s| {
                d.child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(c(if s.needs_you {
                            p.status_text(Tone::Warning)
                        } else {
                            p.ui_dim
                        }))
                        .child(s.status.word()),
                )
            })
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child("▾"),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                if this.popup == Some(Popup::Switcher) {
                    this.close_popup(cx);
                } else {
                    this.open_popup(Popup::Switcher, Some(window), cx);
                }
            }))
            .into_any_element()
    }

    /// The needs-you count "(2)", which opens the switcher (behaviour 16; nothing at 0 or with one
    /// session, behaviour 5), and + (behaviour 3).
    pub(super) fn header_actions(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let count = self.needs_you();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .when(count > 0 && self.several(), |d| {
                let name = if count == 1 {
                    "1 session needs you".to_owned()
                } else {
                    format!("{count} sessions need you")
                };
                d.child(
                    div()
                        .id("ai-needs-count")
                        .px_1()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .text_color(c(p.status_text(Tone::Warning)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(|s| s.bg(c(p.tree_hover)))
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(name)
                                .test_id("ai-needs-count")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .child(format!("({count})"))
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                            this.open_popup(Popup::Switcher, Some(window), cx)
                        })),
                )
            })
            .child(
                crate::metrics::header_button("ai-new")
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name("New session")
                            .test_id("ai-new")
                            .expanded(self.popup == Some(Popup::New))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child("+")
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                        if this.popup == Some(Popup::New) {
                            this.close_popup(cx);
                        } else {
                            this.open_popup(Popup::New, Some(window), cx);
                        }
                    })),
            )
            // ⋯ of the shown session (behaviour 4).
            .child(
                crate::metrics::header_button("ai-more")
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name("More")
                            .test_id("ai-more")
                            .expanded(self.popup == Some(Popup::More))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(crate::icon_images::icon("ferris-idea/moreHorizontal"))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                        if this.popup == Some(Popup::More) {
                            this.close_popup(cx);
                        } else {
                            this.open_popup(Popup::More, Some(window), cx);
                        }
                    })),
            )
    }

    /// A row or item of a popup.
    pub(super) fn popup_row(
        id: String,
        name: String,
        role: Role,
        effect: Effect,
        selected: bool,
    ) -> gpui::Stateful<Div> {
        crate::metrics::menu_item(gpui::SharedString::from(id.clone()), selected)
            .gap_2()
            .cursor_pointer()
            .relative()
            .semantics(
                Semantics::new(role)
                    .name(name)
                    .test_id(id)
                    .selected(selected)
                    .action(AxAction::Click)
                    .effects(&[effect]),
            )
    }

    fn heading(text: impl Into<gpui::SharedString>, id: String) -> Div {
        let p = Palette::current();
        let text = text.into();
        div()
            .px_3()
            .pt_1()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c(p.ui_dim))
            .relative()
            .semantics(
                Semantics::new(Role::Heading)
                    .name(text.to_string())
                    .test_id(id),
            )
            .child(text)
    }

    /// The switcher's popup (behaviour 13).
    fn switcher_popup(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let say = self.say();
        let groups = self.switcher_rows();
        let several = self.several();
        let mut frame = div().flex().flex_col();
        if !self.filter.is_empty() {
            frame = frame.child(
                div()
                    .px_3()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::SearchInput)
                            .name("Filter")
                            .value(self.filter.clone())
                            .test_id("ai-switcher-filter"),
                    )
                    .child(format!("Filter: {}", self.filter)),
            );
        }
        let mut ix = 0;
        for (gi, (g, rows)) in groups.iter().enumerate() {
            if several || *g == Group::Earlier {
                frame = frame.child(Self::heading(g.title(), format!("ai-switcher-group-{gi}")));
            }
            for s in rows {
                let selected = ix == self.cursor;
                ix += 1;
                let sentence = s.sentence(&say);
                let id = s.id.clone();
                let error = s.status == sessions::Status::Error && s.needs_you;
                let dismiss_id = s.id.clone();
                let row = Self::popup_row(
                    format!("ai-session-{}", s.id),
                    sentence.clone(),
                    Role::ListItem,
                    if s.kind == Kind::ClaudeCodeEarlier {
                        Effect::Run
                    } else {
                        Effect::None
                    },
                    selected,
                )
                .child(Self::status_icon(s))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(match s.title.as_deref() {
                            Some(t) => format!("{} — {}", say.words(&s.name), say.words(t)),
                            None => say.words(&s.name),
                        }),
                )
                .when(s.unseen, |d| {
                    d.child(div().size(px(6.)).rounded(px(3.)).bg(c(p.focus)))
                })
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(c(if s.needs_you {
                            p.status_text(Tone::Warning)
                        } else {
                            p.ui_dim
                        }))
                        .child(if s.kind == Kind::ClaudeCodeEarlier {
                            "finished earlier".to_owned()
                        } else {
                            format!(
                                "{} · {}",
                                s.status.word(),
                                sessions::age(s.since, say.now, say.offset)
                            )
                        }),
                )
                .when(error, |d| {
                    // Dismissing an error is the person's (behaviour 12).
                    let test_id = format!("ai-session-dismiss-{}", s.id);
                    d.child(
                        crate::metrics::button(
                            gpui::SharedString::from(test_id.clone()),
                            "Dismiss",
                            false,
                        )
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name("Dismiss error")
                                .test_id(test_id)
                                .action(AxAction::Click)
                                .effects(&[Effect::Trust]),
                        )
                        .on_click(cx.listener(
                            move |this, _: &gpui::ClickEvent, _, cx| {
                                cx.stop_propagation();
                                let _ = this.sessions_registry.dismiss(&dismiss_id);
                                this.look(cx);
                            },
                        )),
                    )
                })
                .tip_text(
                    format!("ai-session-tip-{}", s.id),
                    ferris_idea_ui::tooltip::Tip {
                        title: sentence,
                        shortcut: String::new(),
                        details: Vec::new(),
                    },
                )
                .on_click(cx.listener(
                    move |this, _: &gpui::ClickEvent, window, cx| {
                        this.show_session(&id, Some(window), cx)
                    },
                ));
                frame = frame.child(row);
            }
        }
        let item = |id: &str, name: &str, at: usize| {
            Self::popup_row(
                id.into(),
                name.into(),
                Role::MenuItem,
                Effect::None,
                at == self.cursor,
            )
            .child(name.to_owned())
        };
        frame
            .child(div().h(px(1.)).my_1().bg(c(p.separator)))
            .child(
                item("ai-switcher-new-chat", "New chat ⌘N", ix)
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.new_chat(cx))),
            )
            .child(
                item("ai-switcher-new-session", "New agent session ▸", ix + 1).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                        this.open_popup(Popup::New, Some(window), cx)
                    }),
                ),
            )
            // The agent inbox, last (behaviour 59).
            .child({
                let name = match self.inbox_open() {
                    Some(n) => format!("Open inbox ({n})"),
                    None => "Open inbox".to_owned(),
                };
                item("ai-switcher-inbox", &name, ix + 2)
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.open_inbox(cx)))
            })
    }

    /// The + menu (behaviour 3): the chat, the configured agents, Claude Code, Find agents.
    fn new_menu(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let (model, _) = super::chat_model(cx);
        let ai = crate::appearance::ide_settings(cx).ai;
        let Some(agents) = self.agents.clone() else {
            return div();
        };
        let a = agents.read(cx);
        let configured = a.configured(ai.claude_plan_mode);
        let problem = a.config_problem();
        let claude = a.claude_found();
        let found = a.found_new();
        let chat_label = if !ai.enabled {
            "Switch on chat in Settings…".to_owned()
        } else if ai.endpoint.trim().is_empty() || ai.model.trim().is_empty() {
            "Set up chat…".to_owned()
        } else {
            format!("Chat with {model}")
        };
        let chat_only = !self
            .latest
            .iter()
            .any(|s| s.kind != Kind::Chat && s.kind != Kind::ClaudeCodeEarlier);
        let item = |id: String, name: String, effect: Effect| {
            Self::popup_row(id, name.clone(), Role::MenuItem, effect, false).child(name)
        };
        div()
            .flex()
            .flex_col()
            .child(
                item("ai-new-chat".into(), chat_label, Effect::None)
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.new_chat(cx))),
            )
            .child(div().h(px(1.)).my_1().bg(c(p.separator)))
            .when(!chat_only || !configured.is_empty(), |d| {
                d.child(Self::heading("Agents", "ai-new-agents".into()))
            })
            .when_some(problem, |d, prob| {
                d.child(
                    div()
                        .px_3()
                        .text_xs()
                        .text_color(c(p.status_text(Tone::Warning)))
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(prob.clone())
                                .test_id("ai-new-problem"),
                        )
                        .child(prob),
                )
            })
            .children(configured.into_iter().map(|(id, name)| {
                let agent = id.clone();
                // Starting runs a program (`SPEC-0357` behaviour 2).
                item(format!("ai-new-agent-{id}"), name, Effect::Run).on_click(cx.listener(
                    move |this, _: &gpui::ClickEvent, _, cx| {
                        this.popup = None;
                        if let Some(agents) = this.agents.clone() {
                            agents.update(cx, |a, cx| a.start(&agent, cx));
                        }
                    },
                ))
            }))
            // SPEC-0368 behaviour 5: only with the plan chosen.
            .when(ferris_idea_ai::claude_on_plan(&ai), |d| {
                d.child(
                    item(
                        "ai-new-claude-plan".into(),
                        "Claude Agent (your plan)".into(),
                        Effect::Run,
                    )
                    .on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.popup = None;
                            if let Some(agents) = this.agents.clone() {
                                agents.update(cx, |a, cx| a.start_claude_plan(false, cx));
                            }
                        },
                    )),
                )
            })
            .when(claude, |d| {
                d.child(
                    item(
                        "ai-new-claude-code".into(),
                        "Claude Code (Terminal)…".into(),
                        Effect::None,
                    )
                    .on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.popup = None;
                            this.shown = CLAUDE_START.into();
                            this.ensure_agents(cx);
                            cx.notify();
                        },
                    )),
                )
            })
            .child(
                item(
                    "ai-new-find".into(),
                    format!("Find agents on this computer… ({found})"),
                    Effect::None,
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                    this.open_popup(Popup::Find, Some(window), cx)
                })),
            )
    }

    /// The Find agents dialog (behaviour 3): each program found with its path and Add.
    fn find_dialog(&self, cx: &mut Context<Self>) -> Div {
        let rows = self
            .agents
            .clone()
            .map(|a| a.update(cx, |a, cx| a.find_rows(cx)));
        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name("Find agents on this computer")
                    .test_id("ai-find-agents"),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Agents found on this computer"),
            )
            .children(rows)
            .child(
                div().flex().justify_end().child(
                    crate::metrics::button("ai-find-close", "Close", false)
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name("Close")
                                .test_id("ai-find-close")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .on_click(
                            cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.close_popup(cx)),
                        ),
                ),
            )
    }

    /// "Continue this Claude Code session in a new terminal tab?" (behaviour 15).
    fn continue_question(&self, session: &str, cx: &mut Context<Self>) -> Div {
        let title = self
            .latest
            .iter()
            .find(|s| s.id == format!("earlier-{session}"))
            .and_then(|s| s.title.as_deref().map(mask))
            .unwrap_or_default();
        let go = session.to_owned();
        let button = |id: &'static str, label: &'static str, effect: Effect, primary: bool| {
            crate::metrics::button(id, label, primary)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[effect]),
                )
        };
        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .max_w(px(360.))
            .relative()
            .semantics(
                Semantics::new(Role::AlertDialog)
                    .name("Continue this Claude Code session in a new terminal tab?")
                    .description(title.clone())
                    .test_id("ai-continue"),
            )
            .child("Continue this Claude Code session in a new terminal tab?")
            .child(div().text_xs().child(title))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        button("ai-continue-cancel", "Cancel", Effect::None, false).on_click(
                            cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.close_popup(cx)),
                        ),
                    )
                    // It starts Claude Code in a terminal (`SPEC-0357` behaviour 25).
                    .child(
                        button("ai-continue-confirm", "Continue", Effect::Run, true).on_click(
                            cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.close_popup(cx);
                                cx.emit(super::AiChatEvent::Agents(
                                    crate::agents_view::AgentsEvent::ResumeClaudeCode(go.clone()),
                                ));
                            }),
                        ),
                    ),
            )
    }

    /// The open popup under the header, above everything else.
    pub(super) fn popup_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = Palette::current();
        let popup = self.popup.clone()?;
        let body = match &popup {
            Popup::Switcher => self.switcher_popup(cx),
            Popup::New => self.new_menu(cx),
            Popup::Find => self.find_dialog(cx),
            Popup::Continue(s) => self.continue_question(s, cx),
            Popup::More => self.more_menu(cx),
        };
        let frame = crate::metrics::menu_frame()
            .id("ai-popup")
            .track_focus(&self.popup_focus)
            .bg(c(p.island))
            .min_w(px(280.))
            .max_w(px(520.))
            .max_h(px(480.))
            .overflow_y_scroll()
            .relative()
            .semantics(
                Semantics::new(match popup {
                    Popup::Switcher => Role::List,
                    _ => Role::Menu,
                })
                .name(match popup {
                    Popup::Switcher => "Sessions",
                    Popup::New => "New session",
                    Popup::Find => "Find agents",
                    Popup::Continue(_) => "Continue",
                    Popup::More => "More",
                })
                .test_id("ai-popup")
                .handles_keys(&["up", "down", "enter", "escape"]),
            )
            .child(body)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_popup(cx)));
        Some(
            div()
                .h(px(0.))
                .w_full()
                .px_2()
                .child(
                    gpui::deferred(
                        gpui::anchored()
                            .snap_to_window_with_margin(px(4.))
                            .child(frame),
                    )
                    .with_priority(2),
                )
                .into_any_element(),
        )
    }

    /// The Claude Code start card (behaviour 57): Mode, Model and Start of `SPEC-0357`
    /// behaviour 14.
    pub(super) fn claude_start_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = self
            .agents
            .clone()
            .map(|a| a.update(cx, |a, cx| a.claude_code_row(cx)));
        div()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .child("Claude Code runs in a terminal tab of this project with your own Claude Code sign-in."),
            )
            .children(row)
            .into_any_element()
    }
}
