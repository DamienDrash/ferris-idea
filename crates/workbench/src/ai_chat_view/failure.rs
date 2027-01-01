//! Errors in the AI Chat window (`SPEC-0363` behaviours 33, 45): the dock names the session and
//! what happened in one plain sentence, one line what to do, one primary fix and at most one
//! secondary action; **Details** puts the raw text — control codes out, JSON laid out, masked — in
//! place of the explanation, and **Hide details** brings it back. The failed prompt goes back into
//! the composer, unsent, and the transcript keeps one muted line. A crashed session's composer is
//! replaced by "This session has ended." with Restart session. Standard error goes only to the
//! agent log, opened as a read-only tab from the error and from ⋯.

use ferris_idea_core::agent_host::AgentSnapshot;
use ferris_idea_core::ai_sessions::errors::{self, Explained, Fix};
use ferris_idea_core::ai_sessions::{Problem, Status};
use ferris_idea_i18n::t;
use gpui::{AnyElement, ClipboardItem, Context, Div, div, prelude::*};

use super::{AiChatEvent, AiChatView, button_semantics};
use crate::agents_view::{full_text, readable};
use crate::palette::Palette;
use crate::semantics::{Annotated, Effect, Role, Semantics};
use crate::workbench_view::c;

/// Agent words as they may be drawn.
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(&crate::agents_view::clean(text)).0
}

/// Log lines shown behind Details of a crash.
const CRASH_LINES: usize = 20;

impl AiChatView {
    /// The agent's own settings file, for agents known to keep one (behaviour 33).
    fn own_settings(&self, s: &AgentSnapshot, cx: &gpui::App) -> Option<std::path::PathBuf> {
        let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
        self.agents
            .as_ref()?
            .read(cx)
            .command_of(&s.agent)
            .and_then(|c| errors::own_settings_file(&c, &home))
            .or_else(|| errors::own_settings_file(&s.agent, &home))
    }

    /// The shown session's error in words, and its raw text for Details, both masked.
    fn failure(&self, s: &AgentSnapshot, cx: &gpui::App) -> Option<(Explained, String)> {
        let session = self.shown_entry()?;
        let problem = session.problem.as_ref()?;
        let log = self.sessions_registry.host().log(&s.id).unwrap_or_default();
        let newest_error = log
            .iter()
            .rev()
            .map(|l| readable(&l.text).summary)
            .find(|l| l.starts_with("Error") || l.contains("ERROR"));
        let mut e = errors::explain(
            &session.name,
            problem,
            newest_error.as_deref(),
            !s.models.is_empty(),
        );
        crate::explain_words::word(&mut e, &session.name);
        // Without a settings file of its own, the agent's configuration is where to change it.
        if e.fix == Fix::OpenAgentSettings && self.own_settings(s, cx).is_none() {
            e.fix = Fix::EditAgentConfiguration;
        }
        e.sentence = masked(&e.sentence);
        e.todo = masked(&e.todo);
        e.line = masked(&e.line);
        let raw = match problem {
            Problem::Turn(t) | Problem::Protocol(t) => t.clone(),
            Problem::Exited(_) => {
                let from = log.len().saturating_sub(CRASH_LINES);
                let lines: Vec<&str> = log[from..].iter().map(|l| l.text.as_str()).collect();
                format!("{}\n{}", s.detail, lines.join("\n"))
            }
            Problem::Limit(_) | Problem::Refusal => s.detail.clone(),
        };
        Some((e, full_text(&masked(&raw))))
    }

    /// Notes a new error once: its muted transcript line, and the failed prompt back into an
    /// empty composer, unsent (behaviour 33).
    fn note_failure(&mut self, s: &AgentSnapshot, line: &str, cx: &mut Context<Self>) {
        let Some(since) = self.shown_entry().map(|e| e.since) else {
            return;
        };
        if !self.dock.noted_errors.insert((s.id.clone(), since)) {
            return;
        }
        self.dock
            .failed
            .entry(s.id.clone())
            .or_default()
            .push((s.output_seq, line.to_owned()));
        let prompt = self.agents.as_ref().and_then(|a| {
            a.read(cx)
                .entries_of(&s.id)
                .into_iter()
                .rev()
                .find(|e| e.kind == "prompt")
                .map(|e| e.text)
        });
        if let Some(p) = prompt.filter(|_| self.question(cx).trim().is_empty()) {
            self.input.update(cx, |f, cx| f.set_text(&p, cx));
        }
    }

    /// The dock's heading, body and buttons for the shown session's error (behaviour 33).
    pub(super) fn error_parts(
        &mut self,
        s: &AgentSnapshot,
        cx: &mut Context<Self>,
    ) -> Option<(String, bool, Div, Div)> {
        let (e, raw) = self.failure(s, cx)?;
        self.note_failure(s, &e.line, cx);
        let p = Palette::current();
        let open = self.dock.details;
        // Details replaces the explanation in place (not below it).
        let body = if open {
            div()
                .min_w_0()
                .p_1()
                .bg(gpui::rgb(p.background))
                .font_family(crate::fonts::editor_family())
                .text_xs()
                .relative()
                .semantics(
                    Semantics::new(Role::Label)
                        .name(raw.clone())
                        .test_id("ai-dock-error-raw"),
                )
                .child(raw.clone())
        } else {
            div()
                .min_w_0()
                .relative()
                .semantics(
                    Semantics::new(Role::Label)
                        .name(e.todo.clone())
                        .test_id("ai-dock-error-text"),
                )
                .child(e.todo.clone())
        };
        let name = self
            .shown_entry()
            .map_or_else(String::new, |x| masked(&x.name));
        let footer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.fix_button(e.fix, true, &name, s, cx))
            .children(e.secondary.map(|f| self.fix_button(f, false, &name, s, cx)))
            .child(self.details_toggle(cx))
            .when(open, |d| {
                d.child(
                    super::small_button("ai-dock-copy", t!("common-copy"))
                        .relative()
                        .semantics(button_semantics(
                            &t!("common-copy"),
                            "ai-dock-copy".into(),
                            Effect::None,
                        ))
                        .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(raw.clone()))
                        })),
                )
            });
        Some((e.sentence, false, body, footer))
    }

    fn fix_button(
        &self,
        fix: Fix,
        primary: bool,
        name: &str,
        s: &AgentSnapshot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = crate::explain_words::fix_label(fix, name);
        let id = format!("ai-fix-{}", fix.id());
        // A sign-in grants the agent access: the person's own act (rule 12).
        let effect = match fix {
            Fix::SignIn => Effect::Trust,
            Fix::TryAgain | Fix::RestartSession => Effect::Run,
            _ => Effect::None,
        };
        let s = s.clone();
        crate::metrics::button(gpui::SharedString::from(id.clone()), label.clone(), primary)
            .relative()
            .semantics(button_semantics(&label, id, effect))
            .on_click(
                cx.listener(move |this, _: &gpui::ClickEvent, _, cx| this.run_fix(fix, &s, cx)),
            )
            .into_any_element()
    }

    /// Does what `fix` says for the agent of `s`.
    fn run_fix(&mut self, fix: Fix, s: &AgentSnapshot, cx: &mut Context<Self>) {
        let Some(agents) = self.agents.clone() else {
            return;
        };
        match fix {
            Fix::TryAgain => self.send_to_agent(cx),
            Fix::RestartSession => self.restart_session(cx),
            Fix::SignIn => match s.auth_methods.first() {
                Some(m) if !s.exited => self.sign_in(m.id.clone(), cx),
                _ => self.restart_session(cx),
            },
            Fix::ConnectClaude => {
                agents.update(cx, |a, cx| a.open_claude_token_card(cx));
                cx.notify();
            }
            Fix::ShowAgentLog => self.open_agent_log(cx),
            Fix::ChooseModel => {
                self.dock.note = Some(t!("ai-chat-choose-model"));
                cx.notify();
            }
            Fix::OpenAgentSettings | Fix::EditAgentConfiguration => {
                let own = (fix == Fix::OpenAgentSettings)
                    .then(|| self.own_settings(s, cx))
                    .flatten();
                if let Some(file) = own.or_else(|| agents.read(cx).config_file()) {
                    cx.emit(AiChatEvent::OpenSettingsFile(file));
                }
            }
        }
    }

    /// Starts the shown session's configured agent again as a new session in its safest mode;
    /// the old one stays readable (behaviour 33).
    pub(super) fn restart_session(&mut self, cx: &mut Context<Self>) {
        let Ok(s) = self.sessions_registry.host().snapshot(&self.shown) else {
            return;
        };
        if let Some(agents) = self.agents.clone() {
            agents.update(cx, |a, cx| a.restart(&s.id, &s.agent, cx));
        }
        self.look(cx);
        cx.notify();
    }

    /// Opens the shown session's agent log as a read-only tab (behaviour 45).
    pub(super) fn open_agent_log(&mut self, cx: &mut Context<Self>) {
        let name = self
            .shown_entry()
            .map_or_else(|| self.shown.clone(), |s| s.name.clone());
        cx.emit(AiChatEvent::OpenAgentLog {
            id: self.shown.clone(),
            name,
        });
    }

    /// The muted lines of the shown session's errors, each after its entry (behaviour 33).
    pub(super) fn with_failed_lines(&self, rows: Vec<(u64, AnyElement)>) -> Vec<(u64, AnyElement)> {
        let Some(lines) = self.dock.failed.get(&self.shown) else {
            return rows;
        };
        let p = Palette::current();
        let line = |i: usize, text: &str| {
            div()
                .text_xs()
                .text_color(c(p.ui_muted))
                .relative()
                .semantics(
                    Semantics::new(Role::Label)
                        .name(text.to_owned())
                        .test_id(format!("ai-failed-line-{i}")),
                )
                .child(text.to_owned())
                .into_any_element()
        };
        let mut out = Vec::with_capacity(rows.len() + lines.len());
        let mut pending = lines.iter().enumerate().peekable();
        for (seq, row) in rows {
            while let Some((i, (after, text))) = pending.next_if(|(_, (a, _))| *a < seq) {
                out.push((*after, line(i, text)));
            }
            out.push((seq, row));
        }
        out.extend(pending.map(|(i, (after, text))| (*after, line(i, text))));
        out
    }

    /// Whether the shown session's program is gone, so it takes no message.
    pub(super) fn ended(&self) -> bool {
        self.shown_entry().is_some_and(|s| {
            s.status == Status::Error && matches!(s.problem, Some(Problem::Exited(_)))
        })
    }

    /// In place of the composer of a crashed session: "This session has ended." with Restart
    /// session (behaviour 33).
    pub(super) fn ended_line(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.ended() {
            return None;
        }
        let p = Palette::current();
        let text = t!("ai-chat-ended");
        Some(
            div()
                .flex_none()
                .p_2()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .text_color(c(p.ui_muted))
                        .relative()
                        .semantics(
                            Semantics::new(Role::Label)
                                .name(text.clone())
                                .test_id("ai-ended"),
                        )
                        .child(text),
                )
                .child(
                    crate::metrics::button("ai-ended-restart", t!("ai-chat-restart"), true)
                        .relative()
                        .semantics(button_semantics(
                            &t!("ai-chat-restart"),
                            "ai-ended-restart".into(),
                            Effect::Run,
                        ))
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.restart_session(cx)
                        })),
                )
                .into_any_element(),
        )
    }
}
