//! Sessions in the AI Chat window (`SPEC-0363` behaviours 2, 3, 5, 6, 13, 15): the header's session
//! switcher with its popup of groups, the needs-you count, the + menu that starts chats and
//! agents, the Find agents dialog, and the chats as sessions of their own. The registry in
//! `ferris_idea_core::ai_sessions` owns the sessions; the window shows one of them and keeps the
//! conversations of the chats it does not show.

use super::menu_keys::{MenuRow, stop};
use crate::ai_words;
use ferris_idea_i18n::{protected, t};
use std::collections::{HashMap, HashSet};

use ferris_idea_ai::{Attachment, Message};
use ferris_idea_core::ai_sessions::{
    self as sessions, FocusRequest, Group, Kind, Say, Session, Status,
};
use gpui::{AnyElement, Context, Div, FontWeight, KeyDownEvent, Window, div, prelude::*, px};

use super::{AiChatEvent, AiChatView, Asked};
use crate::menu_button::MenuButton as _;
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, Effect, KeyDoes, Reserved, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

mod confined;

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
    /// "Run <agent> once" for a headless CLI (`SPEC-0348` v9.3 behaviour 59).
    Headless(String),
    /// "Start <agent> in a confined terminal" for a terminal agent (`SPEC-0357` v5.9 behaviour
    /// 35).
    Confined(String),
}

impl Popup {
    fn name(&self) -> &'static str {
        match self {
            Popup::Switcher => "switcher",
            Popup::New => "new",
            Popup::Find => "find_agents",
            Popup::Continue(_) => "continue",
            Popup::More => "more",
            Popup::Headless(_) => "headless",
            Popup::Confined(_) => "confined",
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

/// What the chat uses, for the row New Chat.
fn uses_words(uses: ferris_idea_ai::setup::ChatUses) -> String {
    use ferris_idea_ai::setup::ChatUses;
    match uses {
        ChatUses::ClaudePlan => t!("ai-sessions-uses-plan"),
        ChatUses::ClaudeApiKey => t!("ai-sessions-uses-key"),
        ChatUses::Codex => t!("ai-sessions-uses-codex"),
        ChatUses::Gemini => t!("ai-sessions-uses-gemini"),
        ChatUses::Endpoint => t!("ai-sessions-uses-endpoint"),
        ChatUses::NotSetUp => t!("ai-chat-model-none"),
    }
}

/// Why the Claude Agent cannot start, with what repairs it (`setup::agent_blocked`).
fn blocked_words(fix: ferris_idea_ai::setup::AgentFix) -> String {
    use ferris_idea_ai::setup::AgentFix;
    match fix {
        AgentFix::UseAiFeatures => t!("ai-sessions-off"),
        AgentFix::ClaudeSettings => t!("ai-sessions-needs-plan"),
        AgentFix::Install => t!("ai-sessions-not-installed"),
        AgentFix::SignIn => t!("ai-sessions-not-signed-in"),
        AgentFix::Connect => t!("ai-sessions-needs-token"),
    }
}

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
            .map(|s| ai_words::sentence(s, &say))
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
        let model = super::chat_model(cx).0.for_registry();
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
        // A turn that ends while the project window has no focus was not seen: its notice would be
        // withdrawn at the next look (`SPEC-0388` behaviour 39).
        if self.ide_focused() {
            self.sessions_registry.seen(&self.shown);
        }
        self.sessions_registry.set_view(sessions::ViewState {
            shown: Some(self.shown.clone()),
            popup: self.popup.as_ref().map(|p| p.name().to_owned()),
            needs_you: latest.iter().filter(|s| s.needs_you).count(),
        });
        let say = self.say();
        let drawn: Vec<(String, String, u64)> = latest
            .iter()
            .map(|s| (s.id.clone(), ai_words::sentence(s, &say), s.since / 10))
            .collect();
        self.latest = latest;
        self.speak(&say, cx);
        self.tell(&say, cx);
        if drawn != self.drawn {
            self.drawn = drawn;
            cx.notify();
        }
    }

    /// Tells the window's announcer what changed since the last look (behaviour 68).
    fn speak(&mut self, say: &Say, cx: &mut Context<Self>) {
        let agents = self.agents.as_ref().map(|a| a.read(cx));
        let host = self.sessions_registry.host();
        let mut said = self.speaking.changes(
            &self.latest,
            &self.shown,
            |id| agents.is_some_and(|a| a.without_questions(id)),
            |id, turn| {
                let turns = host.changes(id).unwrap_or_default();
                let ended = turns.iter().find(|t| t.turn == turn);
                ended.map(|t| t.files.len())
            },
            say,
        );
        said.extend(self.speaking.active(self.dock.allowable()));
        for (sentence, hear) in said {
            cx.emit(AiChatEvent::Say(sentence, hear));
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
                self.focus_dock(window, cx);
            }
        }
        cx.notify();
    }

    /// Puts the shown chat's conversation away and takes chat `id`'s; refused while an answer
    /// arrives, which streams into the shown conversation.
    fn switch_chat(&mut self, id: &str) -> bool {
        if self.busy {
            self.info = Some(t!("ai-sessions-stop-to-show"));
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
            self.info = Some(t!("ai-sessions-stop-to-start"));
            cx.notify();
            return;
        }
        let id = self
            .sessions_registry
            .new_chat(&super::chat_model(cx).0.for_registry());
        self.switch_chat(&id);
        self.shown = id;
        self.look(cx);
        cx.notify();
    }

    /// Opens popup `p`; the switcher holds its rows' order until it closes (behaviour 13).
    /// Opens the Find agents dialog, as the + menu's item does (`SPEC-0138` v9: the Agents
    /// section of the AI settings).
    pub fn open_find_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_popup(Popup::Find, Some(window), cx);
    }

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
        if p == Popup::New {
            self.check_claude_once(cx);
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
        self.adding = false;
        self.commits = None;
        if let Some(window) = window {
            window.focus(&self.popup_focus, cx);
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

    /// Puts the switcher's cursor on the first plan session.
    pub(super) fn choose_plan_session(&mut self) {
        let plan = |id: &String| {
            let mut all = self.latest.iter();
            all.any(|s| s.id == *id && s.kind == Kind::ClaudePlan)
        };
        self.cursor = self.switcher_targets().iter().position(plan).unwrap_or(0);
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
            // Back where the keys can go on: what was opened from + leads to +.
            if matches!(popup, Popup::Headless(_) | Popup::Confined(_)) {
                window.focus(&self.menu.new, cx);
            } else if self.popup_focus.is_focused(window) {
                window.focus(&self.menu.switcher, cx);
            }
            return true;
        }
        // Enter in the prompt of a headless CLI never sends the chat; Run is the person's click.
        if matches!(popup, Popup::Headless(_) | Popup::Confined(_)) {
            return k.key == "enter" && !k.modifiers.shift;
        }
        if popup != Popup::Switcher {
            return false;
        }
        let targets = self.switcher_targets();
        match k.key.as_str() {
            "up" | "tab" if k.key == "up" || k.modifiers.shift => {
                self.cursor = self.cursor.saturating_sub(1)
            }
            "down" | "tab" => self.cursor = (self.cursor + 1).min(targets.len() - 1),
            // The Return that opened the list, still held down.
            "enter" if event.is_held => {}
            "enter" => {
                let target = targets.get(self.cursor).cloned().unwrap_or_default();
                self.activate(&target, true, window, cx);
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

    /// Enter or a click on a switcher row or item; the keys go on in what it opened or needs, else
    /// in the message field.
    fn activate(
        &mut self,
        target: &str,
        by_key: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            "new-chat" => self.new_chat(cx),
            "new-session" => self.open_popup(Popup::New, Some(window), cx),
            "inbox" => self.open_inbox(cx),
            id => self.show_session(id, Some(window), cx),
        }
        match self.popup {
            Some(Popup::New) => self.menu.first = by_key,
            None if self.popup_focus.is_focused(window) => window.focus(&self.home(cx), cx),
            _ => {}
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

    /// The header's switcher: the shown session's icon, name, title and status word; the title
    /// is shortened first (behaviour 2).
    pub(super) fn switcher_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let say = self.say();
        let shown = self.latest.iter().find(|s| s.id == self.shown).cloned();
        let (model, details) = super::chat_model(cx);
        let model = model.label();
        let label = match &shown {
            _ if self.shown == CLAUDE_START => t!("ai-sessions-new-claude"),
            Some(s) => ai_words::sentence(s, &say),
            None => t!("ai-sessions-chat", model = model.as_str()),
        };
        let chat =
            shown.as_ref().is_none_or(|s| s.kind == Kind::Chat) && self.shown != CLAUDE_START;
        let open = self.popup == Some(Popup::Switcher);
        stop(div().id("ai-session-switcher"), &self.menu.switcher)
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
                    .value(ai_words::status_word(
                        shown.as_ref().map_or(Status::Ready, |s| s.status),
                    ))
                    .expanded(open)
                    .test_id("ai-session-switcher")
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .when_some(shown.clone(), |d, s| d.child(Self::status_icon(&s)))
            .when(chat, |d| {
                d.child(div().flex_none().child(t!("ai-sessions-chat-head")))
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
            })
            .when(!chat, |d| {
                let text = match &shown {
                    Some(s) => say.words(&s.name),
                    None => t!("ai-sessions-claude"),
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
                        .child(ai_words::status_word(s.status)),
                )
            })
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child("▾"),
            )
            .on_menu_click(
                open,
                cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                    if this.popup == Some(Popup::Switcher) {
                        this.close_popup(cx);
                    } else {
                        this.open_popup(Popup::Switcher, Some(window), cx);
                    }
                }),
            )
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
                let name = super::needs_you_words(count);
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
                        .on_menu_click(
                            self.popup == Some(Popup::Switcher),
                            cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.open_popup(Popup::Switcher, Some(window), cx)
                            }),
                        ),
                )
            })
            .child(
                stop(crate::metrics::header_button("ai-new"), &self.menu.new)
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("ai-sessions-new"))
                            .test_id("ai-new")
                            .expanded(self.popup == Some(Popup::New))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child("+")
                    .on_menu_click(
                        self.popup == Some(Popup::New),
                        cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                            if this.popup == Some(Popup::New) {
                                this.close_popup(cx);
                            } else {
                                this.open_popup(Popup::New, Some(window), cx);
                            }
                        }),
                    ),
            )
            // ⋯ of the shown session (behaviour 4).
            .child(
                stop(crate::metrics::header_button("ai-more"), &self.menu.more)
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("names-more"))
                            .test_id("ai-more")
                            .expanded(self.popup == Some(Popup::More))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(crate::icon_images::icon("ferris-idea/moreHorizontal"))
                    .on_menu_click(
                        self.popup == Some(Popup::More),
                        cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                            if this.popup == Some(Popup::More) {
                                this.close_popup(cx);
                            } else {
                                this.open_popup(Popup::More, Some(window), cx);
                            }
                        }),
                    ),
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
        Self::popup_row_reserved(id, name, role, effect, selected, None)
    }

    /// [`Self::popup_row`] whose action is reserved for the person for the reason `reserved`.
    pub(super) fn popup_row_reserved(
        id: String,
        name: String,
        role: Role,
        effect: Effect,
        selected: bool,
        reserved: Option<crate::semantics::Reserved>,
    ) -> gpui::Stateful<Div> {
        let mut sem = Semantics::new(role)
            .name(name)
            .test_id(id.clone())
            .selected(selected)
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(reserved) = reserved {
            sem = sem.reserved(reserved);
        }
        crate::metrics::menu_item(gpui::SharedString::from(id), selected)
            .gap_2()
            .cursor_pointer()
            .relative()
            .semantics(sem)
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
                            .name(t!("ai-sessions-filter"))
                            .value(self.filter.clone())
                            .test_id("ai-switcher-filter"),
                    )
                    .child(t!("ai-sessions-filter-is", text = self.filter.as_str())),
            );
        }
        let mut ix = 0;
        for (gi, (g, rows)) in groups.iter().enumerate() {
            if several || *g == Group::Earlier {
                frame = frame.child(Self::heading(
                    ai_words::group_title(*g),
                    format!("ai-switcher-group-{gi}"),
                ));
            }
            for s in rows {
                let selected = ix == self.cursor;
                ix += 1;
                let sentence = ai_words::sentence(s, &say);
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
                            t!("ai-sessions-earlier")
                        } else {
                            format!(
                                "{} · {}",
                                ai_words::status_word(s.status),
                                ai_words::age(s.since, &say)
                            )
                        }),
                )
                .when(error, |d| {
                    // Dismissing an error is the person's (behaviour 12).
                    let test_id = format!("ai-session-dismiss-{}", s.id);
                    d.child(
                        crate::metrics::button(
                            gpui::SharedString::from(test_id.clone()),
                            protected!("ai-sessions-dismiss").to_string(),
                            false,
                        )
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(protected!("ai-sessions-dismiss-name"))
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
                        this.activate(&id, false, window, cx)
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
                item("ai-switcher-new-chat", &t!("ai-sessions-new-chat-key"), ix).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                        this.activate("new-chat", false, window, cx)
                    }),
                ),
            )
            .child(
                item(
                    "ai-switcher-new-session",
                    &t!("ai-sessions-new-agent"),
                    ix + 1,
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                    this.open_popup(Popup::New, Some(window), cx)
                })),
            )
            // The agent inbox, last (behaviour 59).
            .child({
                let name = match self.inbox_open() {
                    Some(n) => t!("ai-sessions-inbox-count", n = n),
                    None => t!("ai-sessions-inbox"),
                };
                item("ai-switcher-inbox", &name, ix + 2)
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.open_inbox(cx)))
            })
    }

    /// Whether the chat can answer now: on, and with a service chosen (`SPEC-0363` v1.6
    /// behaviour 2); the row of the settings that fixes it otherwise.
    pub(super) fn chat_blocked(ai: &ferris_idea_core::AiSettings) -> Option<crate::AiRow> {
        use ferris_idea_ai::setup::ChatUses;
        if !ai.enabled {
            return Some(crate::AiRow::UseAiFeatures);
        }
        let endpoint_ready = !ai.endpoint.trim().is_empty() && !ai.model.trim().is_empty();
        match ChatUses::of(ai) {
            ChatUses::NotSetUp => Some(crate::AiRow::ChatUses),
            ChatUses::Endpoint | ChatUses::ClaudeApiKey if !endpoint_ready => {
                Some(crate::AiRow::ChatUses)
            }
            _ => None,
        }
    }

    /// The Claude block's state as the + menu and the header see it (`SPEC-0368` v2.5 behaviour
    /// 3), from the latest check of Claude Code.
    pub(super) fn claude_setup(&self, cx: &Context<Self>) -> ferris_idea_ai::setup::Setup {
        use ferris_idea_ai::setup::{self, TokenState};
        let ai = crate::appearance::ide_settings(cx).ai;
        let latest = ferris_idea_ai::claude_plan::latest(&ai.claude_program);
        let (token, needed) = match self.agents.as_ref().map(|a| a.read(cx)) {
            Some(a) => (
                if a.claude_token_assigned().is_some() {
                    TokenState::Assigned
                } else {
                    TokenState::Missing
                },
                a.claude_token_needed(cx),
            ),
            None => (TokenState::Missing, setup::TOKEN_REQUIRED),
        };
        setup::state(&ai, latest.as_ref().map(|s| &s.check), token, needed, false)
    }

    /// Checks Claude Code in the background when the + menu opens and no check ran yet
    /// (`SPEC-0368` behaviour 8), so the Claude Agent's row says why it cannot start.
    pub(super) fn check_claude_once(&mut self, cx: &mut Context<Self>) {
        let ai = crate::appearance::ide_settings(cx).ai;
        let found = self
            .agents
            .as_ref()
            .is_some_and(|a| a.read(cx).claude_found());
        if !found || ferris_idea_ai::claude_plan::latest(&ai.claude_program).is_some() {
            return;
        }
        let configured = ai.claude_program.clone();
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_ai::claude_plan::check_now(&configured) });
        cx.spawn(async move |this, cx| {
            task.await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// A row of the + menu with its second line, dim, saying where it runs or why it cannot be
    /// used now (`SPEC-0363` v1.6 behaviour 3). A row with a reason keeps its place and its
    /// action opens the fix; its reason is its accessible value.
    fn menu_row(
        &self,
        id: String,
        name: String,
        second: Option<String>,
        blocked: bool,
        effect: Effect,
        reserved: Option<crate::semantics::Reserved>,
    ) -> MenuRow<'_> {
        let p = Palette::current();
        let person = effect != Effect::None || reserved.is_some();
        let mut sem = Semantics::new(Role::MenuItem)
            .name(name.clone())
            .test_id(id.clone())
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(s) = &second {
            sem = sem.value(s.clone());
        }
        if let Some(r) = reserved {
            sem = sem.reserved(r);
        }
        if person {
            // The list itself refuses these keys of a program (`MenuRow::person`).
            let none = KeyDoes::Effects(vec![Effect::None]);
            sem = sem
                .takes(&["up", "down", "tab", "shift-tab", "escape"], none)
                .takes(&["enter", "space"], KeyDoes::Reserved(Reserved::Decision));
        }
        let row = crate::metrics::menu_item(gpui::SharedString::from(id.clone()), false)
            .gap_3()
            .justify_between()
            .cursor_pointer()
            .relative()
            .semantics(sem)
            .child(
                div()
                    .when(blocked, |d| d.text_color(c(p.ui_muted)))
                    .child(name),
            )
            .when_some(second, |d, s| {
                d.child(div().text_xs().text_color(c(p.ui_dim)).child(s))
            });
        MenuRow {
            view: self,
            id,
            row,
            person,
        }
    }

    /// A headless CLI's row of + (`SPEC-0348` v9.3 behaviour 59): it asks for the one prompt.
    fn headless_row(
        &self,
        id: String,
        name: String,
        off: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        self.menu_row(
            format!("ai-new-agent-{id}"),
            name,
            Some(if off {
                t!("ai-sessions-off")
            } else {
                protected!("ai-sessions-asks-one-prompt").into()
            }),
            off,
            Effect::None,
            None,
        )
        .on_choose(cx, move |this, window, cx| {
            if off {
                this.popup = None;
                cx.emit(super::AiChatEvent::OpenAiSettings(
                    crate::AiRow::UseAiFeatures,
                ));
            } else {
                this.popup = Some(Popup::Headless(id.clone()));
                this.headless_field.update(cx, |f, cx| f.set_text("", cx));
                let f = this.headless_field.read(cx).focus();
                window.focus(&f, cx);
            }
            cx.notify();
        })
    }

    /// "Run <agent> once" (`SPEC-0348` v9.3 behaviour 59): its record and limits, the prompt
    /// field, Cancel and Run. A headless CLI cannot ask before it acts, so only the person runs it
    /// (ADR-0013 rule 4).
    fn headless_dialog(&self, agent: &str, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let (name, words) = self
            .agents
            .as_ref()
            .and_then(|a| a.read(cx).described(agent))
            .unwrap_or_else(|| (agent.to_owned(), String::new()));
        let title = String::from(protected!("ai-sessions-asks-once", name = name));
        let typed = !self
            .headless_field
            .read(cx)
            .state
            .buffer
            .text()
            .trim()
            .is_empty();
        let go = agent.to_owned();
        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(360.))
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(title.clone())
                    .description(words.clone())
                    .test_id("ai-headless"),
            )
            .child(title)
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(String::from(protected!(
                        "ai-sessions-asks-once-how",
                        words = words
                    ))),
            )
            .child(
                div()
                    .h(px(crate::fonts::editor_line_height() * 3. + 6.))
                    .px_1()
                    .border_1()
                    .border_color(c(p.focus))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .relative()
                    .semantics(
                        Semantics::new(Role::TextInput)
                            .name(String::from(protected!("ai-sessions-asks-prompt")))
                            .test_id("ai-headless-prompt")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(self.headless_field.clone()),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        self.dialog_button(
                            "ai-headless-cancel",
                            protected!("ai-sessions-asks-cancel"),
                            false,
                            true,
                        )
                        .on_choose(cx, |this, _, cx| this.close_popup(cx)),
                    )
                    .child(
                        self.dialog_button(
                            "ai-headless-run",
                            protected!("ai-sessions-asks-run"),
                            true,
                            typed,
                        )
                        .on_choose(cx, move |this, window, cx| {
                            let text = this.headless_field.read(cx).state.buffer.text();
                            // Nothing typed: the prompt field keeps the focus (the popup's
                            // frame took it on the press).
                            if text.trim().is_empty() {
                                let f = this.headless_field.read(cx).focus();
                                window.focus(&f, cx);
                                return;
                            }
                            let Some(agents) = this.agents.clone() else {
                                return;
                            };
                            if agents.update(cx, |a, cx| a.start_headless(&go, &text, cx)) {
                                this.headless_field.update(cx, |f, cx| f.set_text("", cx));
                                this.close_popup(cx);
                            }
                        }),
                    ),
            )
    }

    /// The + menu (`SPEC-0363` v1.6 behaviour 3): New Chat; the Claude Agent and Claude Code in
    /// Terminal; the configured agents, Find and Edit; AI Settings. An item that cannot be used
    /// now says why and opens its fix.
    fn new_menu(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let ai = crate::appearance::ide_settings(cx).ai;
        let Some(agents) = self.agents.clone() else {
            return div();
        };
        let a = agents.read(cx);
        let configured = a.configured(ai.claude_plan_mode);
        let headless: HashSet<String> = configured
            .iter()
            .filter(|(id, _)| a.is_headless(id))
            .map(|(id, _)| id.clone())
            .collect();
        let confined: HashSet<String> = configured
            .iter()
            .filter(|(id, _)| a.is_terminal_agent(id))
            .map(|(id, _)| id.clone())
            .collect();
        let problem = a.config_problem();
        let claude = a.claude_found();
        let found = a.found_new();
        let token_assigned = a.claude_token_assigned().is_some();
        let setup = self.claude_setup(cx);
        let separator = || div().h(px(1.)).my_1().bg(c(p.separator));
        let off = !ai.enabled;

        // New Chat: what the chat uses, or why it cannot answer (fixed in Settings).
        let chat_blocked = Self::chat_blocked(&ai);
        let chat_second = match chat_blocked {
            Some(crate::AiRow::UseAiFeatures) => t!("ai-sessions-off"),
            Some(_) => t!("ai-sessions-choose"),
            None => uses_words(ferris_idea_ai::setup::ChatUses::of(&ai)),
        };
        let chat = self
            .menu_row(
                "ai-new-chat".into(),
                t!("ai-sessions-new-chat"),
                Some(chat_second),
                chat_blocked.is_some(),
                Effect::None,
                None,
            )
            .on_choose(cx, move |this, _, cx| match chat_blocked {
                Some(row) => {
                    this.popup = None;
                    cx.emit(super::AiChatEvent::OpenAiSettings(row));
                    cx.notify();
                }
                None => this.new_chat(cx),
            });

        // The Claude Agent: listed whenever Claude Code is found, and when the plan is chosen
        // without it (SPEC-0368 v2.5 behaviour 5).
        let plan_chosen = ferris_idea_ai::claude_agent_on_plan(&ai);
        let agent_row = (claude || plan_chosen).then(|| {
            use ferris_idea_ai::setup::AgentFix;
            let blocked = if !claude {
                Some(AgentFix::Install)
            } else if off || setup.headline.is_some() {
                ferris_idea_ai::setup::agent_blocked(&ai, &setup).map(|(_, fix)| fix)
            } else if !plan_chosen {
                // Not checked yet: only what the settings say.
                Some(AgentFix::ClaudeSettings)
            } else {
                None
            };
            let second = blocked
                .map(blocked_words)
                .unwrap_or_else(|| protected!("ai-sessions-in-window").to_string());
            // Once a sign-in token is assigned, a start uses it, so only the person starts
            // (v2.4 behaviour 39a); a fix only opens a page or a sheet.
            let (effect, reserved) = match blocked {
                Some(_) => (Effect::None, None),
                None => (
                    Effect::Run,
                    token_assigned.then_some(crate::semantics::Reserved::Decision),
                ),
            };
            self.menu_row(
                "ai-new-claude-plan".into(),
                // not-shown: the name of an agent
                "Claude Agent".into(),
                Some(second),
                blocked.is_some(),
                effect,
                reserved,
            )
            .on_choose(cx, move |this, _, cx| {
                this.popup = None;
                match blocked {
                    None => {
                        if let Some(agents) = this.agents.clone() {
                            agents.update(cx, |a, cx| a.start_claude_plan(false, cx));
                        }
                    }
                    Some(AgentFix::UseAiFeatures) => cx.emit(super::AiChatEvent::OpenAiSettings(
                        crate::AiRow::UseAiFeatures,
                    )),
                    Some(AgentFix::ClaudeSettings) => {
                        cx.emit(super::AiChatEvent::OpenAiSettings(crate::AiRow::Claude))
                    }
                    Some(AgentFix::Install) | Some(AgentFix::SignIn) => {
                        cx.emit(super::AiChatEvent::ClaudeSignIn)
                    }
                    Some(AgentFix::Connect) => {
                        let agents = this.ensure_agents(cx);
                        agents.update(cx, |a, cx| a.open_claude_token_card(cx));
                    }
                }
                cx.notify();
            })
        });

        // Claude Code in Terminal: the person's own program, independent of every switch
        // (SPEC-0368 behaviour 7).
        let terminal_row = claude.then(|| {
            self.menu_row(
                "ai-new-claude-code".into(),
                t!("ai-sessions-in-terminal"),
                Some(t!("ai-sessions-in-terminal-what")),
                false,
                Effect::None,
                None,
            )
            .on_choose(cx, |this, _, cx| {
                this.popup = None;
                this.shown = CLAUDE_START.into();
                this.ensure_agents(cx);
                cx.notify();
            })
        });

        div()
            .flex()
            .flex_col()
            .min_w(px(320.))
            .child(chat)
            .when(agent_row.is_some() || terminal_row.is_some(), |d| {
                d.child(separator())
            })
            .children(agent_row)
            // Its sign-in token from the vault (SPEC-0368 v2.4 behaviour 39a), until the Connect
            // sheet and the Claude section take it over (v2.5).
            .children(terminal_row)
            .child(separator())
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
                if headless.contains(&id) {
                    return self.headless_row(id, name, off, cx);
                }
                if confined.contains(&id) {
                    return self.confined_row(id, name, off, cx);
                }
                // Starting runs a program (`SPEC-0357` behaviour 2); not while AI features are
                // off (v5.4 behaviour 2a).
                self.menu_row(
                    format!("ai-new-agent-{id}"),
                    name,
                    off.then(|| t!("ai-sessions-off")),
                    off,
                    if off { Effect::None } else { Effect::Run },
                    None,
                )
                .on_choose(cx, move |this, _, cx| {
                    this.popup = None;
                    if off {
                        cx.emit(super::AiChatEvent::OpenAiSettings(
                            crate::AiRow::UseAiFeatures,
                        ));
                    } else if let Some(agents) = this.agents.clone() {
                        agents.update(cx, |a, cx| a.start(&agent, cx));
                    }
                    cx.notify();
                })
            }))
            .child(
                self.menu_row(
                    "ai-new-find".into(),
                    t!("ai-sessions-find", n = found),
                    None,
                    false,
                    Effect::None,
                    None,
                )
                .on_choose(cx, |this, window, cx| {
                    this.open_popup(Popup::Find, Some(window), cx)
                }),
            )
            .when_some(agents.read(cx).config_file(), |d, file| {
                d.child(
                    self.menu_row(
                        "ai-new-edit-config".into(),
                        protected!("rights-ai-edit-config").into(),
                        None,
                        false,
                        Effect::None,
                        None,
                    )
                    .on_choose(cx, move |this, _, cx| {
                        this.popup = None;
                        cx.emit(super::AiChatEvent::OpenSettingsFile(file.clone()));
                        cx.notify();
                    }),
                )
            })
            .child(separator())
            .child(
                self.menu_row(
                    "ai-new-settings".into(),
                    t!("ai-sessions-settings"),
                    None,
                    false,
                    Effect::None,
                    None,
                )
                .on_choose(cx, |this, _, cx| {
                    this.popup = None;
                    cx.emit(super::AiChatEvent::OpenAiSettings(
                        crate::AiRow::UseAiFeatures,
                    ));
                    cx.notify();
                }),
            )
    }

    /// The Find agents dialog (behaviour 3): each program found with its path and Add.
    fn find_dialog(&self, cx: &mut Context<Self>) -> Div {
        let rows = self.agents.clone().map(|agents| {
            let adds = agents.read(cx).find_adds();
            let adds = adds
                .into_iter()
                .map(|(i, id, row)| {
                    let agents = agents.clone();
                    // Configuring a program is the person's decision (behaviour 29).
                    let row = MenuRow {
                        view: self,
                        id,
                        row,
                        person: true,
                    };
                    let row =
                        row.on_choose(cx, move |_, _, cx| agents.update(cx, |a, cx| a.add(i, cx)));
                    (i, row)
                })
                .collect();
            agents.read(cx).find_rows(adds, cx)
        });
        let close = self.dialog_button(
            "ai-find-close",
            protected!("ai-sessions-asks-close"),
            false,
            true,
        );
        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(t!("ai-sessions-find-name"))
                    .test_id("ai-find-agents"),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("ai-sessions-find-title")),
            )
            .children(rows)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .child(close.on_choose(cx, |this, _, cx| this.close_popup(cx))),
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
        div()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .max_w(px(360.))
            .relative()
            .semantics(
                Semantics::new(Role::AlertDialog)
                    .name(String::from(protected!("ai-sessions-asks-continue")))
                    .description(title.clone())
                    .test_id("ai-continue"),
            )
            .child(String::from(protected!("ai-sessions-asks-continue")))
            .child(div().text_xs().child(title))
            .children(crate::language::own_words())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        self.dialog_button(
                            "ai-continue-cancel",
                            protected!("ai-sessions-asks-cancel"),
                            false,
                            true,
                        )
                        .on_choose(cx, |this, _, cx| this.close_popup(cx)),
                    )
                    // It starts Claude Code in a terminal (`SPEC-0357` behaviour 25), outside the
                    // sandbox: only the person does that (ADR-0013 rule 4).
                    .child(
                        self.dialog_button(
                            "ai-continue-confirm",
                            protected!("ai-sessions-asks-continue-yes"),
                            true,
                            true,
                        )
                        .on_choose(cx, move |this, _, cx| {
                            this.close_popup(cx);
                            cx.emit(super::AiChatEvent::Agents(
                                crate::agents_view::AgentsEvent::ResumeClaudeCode(go.clone()),
                            ));
                        }),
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
            Popup::Headless(a) => self.headless_dialog(a, cx),
            Popup::Confined(a) => self.confined_dialog(a, cx),
        };
        let frame = crate::metrics::menu_frame()
            .id("ai-popup")
            // It may lie over the side bar: a click on it is not one on the button below it.
            .occlude()
            .track_focus(&self.popup_focus)
            .bg(c(p.island))
            .min_w(px(280.))
            .max_w(px(520.))
            .max_h(px(480.))
            .overflow_y_scroll()
            .track_scroll(&self.menu.scroll)
            .relative()
            .semantics(
                Semantics::new(match popup {
                    Popup::Switcher => Role::List,
                    _ => Role::Menu,
                })
                .name(match popup {
                    Popup::Switcher => t!("ai-sessions-title"),
                    Popup::New => t!("ai-sessions-new"),
                    Popup::Find => t!("ai-sessions-popup-find"),
                    Popup::Continue(_) => protected!("ai-sessions-asks-continue-yes").into(),
                    Popup::More => t!("names-more"),
                    Popup::Headless(_) => t!("ai-sessions-popup-once"),
                    Popup::Confined(_) => protected!("ai-sessions-asks-confined-popup").into(),
                })
                .test_id("ai-popup")
                .handles_keys(&["up", "down", "enter", "space", "tab", "escape"]),
            )
            .child(body)
            .children(self.led_line(true))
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
                    .child(String::from(protected!("ai-sessions-asks-claude"))),
            )
            .children(row)
            .into_any_element()
    }
}
