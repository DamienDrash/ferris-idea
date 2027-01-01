//! The one conversation component of the AI Chat window (`SPEC-0363` behaviours 1, 4, 22, 44,
//! 56–58): the transcript that follows the newest entry only while the person is at its bottom,
//! with Newest ↓ otherwise; the status line with the session's sentence, its age and the only
//! Stop (⌘F2, `FerrisIDEA.AiStop`); the composer of a hosted agent; the line "Type in Claude
//! Code's terminal" in place of a composer for Claude Code; and ⋯ (More) of the shown session.
//! Chats and agent sessions are drawn by the same frame; only the entries differ.

use super::menu_keys::MenuRow;
use ferris_idea_core::ai_sessions::{Kind, Session, Status};
use ferris_idea_i18n::{protected, t};
use gpui::{AnyElement, Context, Div, ScrollEvent, Window, div, prelude::*, px};

use super::sessions::CLAUDE_START;
use super::{AiChatEvent, AiChatView};
use crate::agents_view::{AgentsEvent, ContextKind, Needed};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The action of Stop (behaviour 56); ⌘F2 / Ctrl+F2 with the focus in the window.
pub const AI_STOP: &str = "FerrisIDEA.AiStop";

impl AiChatView {
    /// The shown session as last looked at.
    pub(super) fn shown_entry(&self) -> Option<&Session> {
        self.latest.iter().find(|s| s.id == self.shown)
    }

    /// Whether the shown session runs work Stop can end: a streaming answer, or an agent turn
    /// that works, has gone silent or waits for an approval (behaviour 56).
    pub fn can_stop(&self) -> bool {
        if self.shown == self.chat_id {
            return self.busy;
        }
        self.shown_entry().is_some_and(|s| {
            matches!(
                s.status,
                Status::Working | Status::NoSignOfLife | Status::NeedsApproval
            )
        })
    }

    /// Stop (behaviour 56): the streaming answer ends with what came so far, a hosted agent's
    /// turn is cancelled and its session stays, Claude Code gets Escape in its terminal. Whether
    /// anything was stopped.
    pub fn stop_shown(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_stop() {
            return false;
        }
        if self.shown == self.chat_id {
            self.stop(cx);
            // Nothing queued goes after a stop without the person's word (behaviour 52).
            let _ = self.sessions_registry.queue_pause(&self.chat_id);
            return true;
        }
        let id = self.shown.clone();
        if self
            .shown_entry()
            .is_some_and(|s| s.kind == Kind::ClaudeCode)
        {
            cx.emit(AiChatEvent::Agents(AgentsEvent::StopTerminal(id)));
        } else if let Err(e) = self.sessions_registry.stop_turn(&id) {
            self.info = Some(e);
        }
        self.look(cx);
        cx.notify();
        true
    }

    /// Follows the newest entry while the person is at the bottom (behaviour 44): new content
    /// scrolls only then; with no new content the person's scrolling decides. `size` changes
    /// with every new or growing entry.
    pub(super) fn follow_content(&mut self, size: (usize, usize), keys: Vec<u64>) {
        self.settle_place();
        let sig = (self.shown.clone(), size.0, size.1);
        let offset = self.scroll.offset();
        let max = self.scroll.max_offset();
        let at_bottom = max.y <= px(1.) || -offset.y >= max.y - px(4.);
        if sig != self.content {
            let switched = sig.0 != self.content.0;
            self.content = sig;
            if switched {
                self.follow = true;
            }
            if self.follow {
                self.scroll.scroll_to_bottom();
            } else if !switched {
                self.keep_place(&keys);
            }
        } else if self.wheel {
            self.follow = at_bottom;
        }
        self.wheel = false;
        self.keys = keys;
    }

    /// The agent keeps only its newest entries (`agent_host::OUTPUT_ENTRIES`): when old rows
    /// leave the top, the view moves up by their height so the reader's place stays.
    fn keep_place(&mut self, keys: &[u64]) {
        let Some(k) = self.keys.iter().position(|seq| keys.contains(seq)) else {
            return;
        };
        let (Some(first), Some(kept)) = (
            self.scroll.bounds_for_item(0),
            self.scroll.bounds_for_item(k),
        ) else {
            return;
        };
        let gone = kept.top() - first.top();
        if gone > px(0.) {
            let mut offset = self.scroll.offset();
            // The row at the top of the view is the reader's place.
            let top = self.scroll.bounds().top();
            self.anchor = (k..self.keys.len()).find_map(|ix| {
                let row = self.scroll.bounds_for_item(ix)?;
                (row.bottom() + offset.y > top).then(|| (self.keys[ix], row.top() + offset.y))
            });
            offset.y = (offset.y + gone).min(px(0.));
            self.scroll.set_offset(offset);
        }
    }

    /// Puts the row at the top of the view back where it stood before old rows left, measured in
    /// the layout made after they left. The rows are laid out on the device's pixel grid, so the
    /// height of the rows that left, read before, can differ from the shift the new layout needs
    /// by a part of a pixel.
    fn settle_place(&mut self) {
        let Some((seq, stood)) = self.anchor.take() else {
            return;
        };
        if self.follow || self.wheel {
            return;
        }
        let Some(row) = self
            .keys
            .iter()
            .position(|k| *k == seq)
            .and_then(|ix| self.scroll.bounds_for_item(ix))
        else {
            return;
        };
        let mut offset = self.scroll.offset();
        let off_by = row.top() + offset.y - stood;
        if off_by != px(0.) {
            offset.y = (offset.y - off_by).min(px(0.));
            self.scroll.set_offset(offset);
        }
    }

    /// Whether the reader's place waits for the next layout to be checked.
    pub(super) fn place_unsettled(&self) -> bool {
        self.anchor.is_some()
    }

    /// Whether the transcript follows the newest entry (tests).
    pub fn following(&self) -> bool {
        self.follow
    }

    /// The transcript's scroll container with `content`, and Newest ↓ while it does not follow
    /// (behaviour 44).
    pub(super) fn transcript(&self, content: Vec<AnyElement>, cx: &mut Context<Self>) -> Div {
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("ai-chat-conversation"))
                    .test_id("ai-transcript"),
            )
            .child(
                div()
                    .id("ai-messages")
                    .track_scroll(&self.scroll)
                    .size_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .on_scroll(cx.listener(|this, _: &ScrollEvent, _, cx| {
                        this.wheel = true;
                        cx.notify();
                    }))
                    .children(content),
            )
            .when(!self.follow, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(6.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            crate::metrics::button("ai-newest", t!("ai-chat-newest"), false)
                                .text_xs()
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Button)
                                        .name(t!("ai-chat-newest"))
                                        .test_id("ai-newest")
                                        .action(AxAction::Click)
                                        .effects(&[Effect::None]),
                                )
                                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                    this.follow = true;
                                    this.scroll.scroll_to_bottom();
                                    cx.notify();
                                })),
                        ),
                )
            })
    }

    /// The status line above the composer (behaviour 22): for an agent session always, for a
    /// chat while an answer streams; Stop while the session runs.
    pub(super) fn status_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = Palette::current();
        let say = self.say();
        let (icon, text, open) = if self.shown == self.chat_id {
            if !self.busy {
                return None;
            }
            let secs = self.started.map(|s| s.elapsed().as_secs()).unwrap_or(0);
            (
                Status::Working.icon(),
                t!(
                    "ai-chat-answering",
                    name = super::chat_model(cx).0.service(),
                    secs = secs
                ),
                false,
            )
        } else {
            let s = self.shown_entry()?;
            let age = crate::ai_words::age(s.since, &say);
            // A mode without questions stands in the line in the warning style (behaviour 37).
            let open = self
                .agents
                .as_ref()
                .is_some_and(|a| a.read(cx).without_questions(&self.shown));
            let mut warn = Vec::new();
            if open {
                warn.push(String::from(protected!("ai-chat-asks-no-questions")));
            }
            // An agent the person gave the login keychain says so while shown (`SPEC-0348` v5.4
            // behaviour 42, `SPEC-0363` v1.4 behaviour 37).
            if self
                .sessions_registry
                .host()
                .snapshot(&self.shown)
                .ok()
                .and_then(|a| a.sandbox)
                .is_some_and(|b| b.keychain)
            {
                // The name stands before each warning, as before.
                if open {
                    warn.insert(0, s.name.clone());
                }
                warn.insert(0, protected!("ai-chat-asks-keychain").into());
            }
            let warned = !warn.is_empty();
            if warned {
                warn.insert(0, s.name.clone());
            }
            warn.extend([crate::ai_words::sentence(s, &say), age]);
            (s.status.icon(), warn.join(" · "), warned)
        };
        let key = crate::keymaps::label(AI_STOP);
        let stop = if key.is_empty() {
            t!("ai-chat-stop")
        } else {
            t!("ai-chat-stop-key", key = key.as_str())
        };
        Some(
            div()
                .flex_none()
                .w_full()
                .min_w_0()
                .px_3()
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .border_t_1()
                .border_color(c(p.separator))
                .text_xs()
                .text_color(c(p.ui_muted))
                .when(open, |d| {
                    d.text_color(c(p.status_text(crate::palette::Status::Warning)))
                })
                .child(crate::icon_images::icon(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(text.clone())
                                .busy(self.can_stop())
                                .test_id("ai-status-line"),
                        )
                        .child(text),
                )
                .when(self.can_stop(), |d| {
                    d.child(
                        crate::metrics::button("ai-stop", stop, false)
                            .text_xs()
                            .relative()
                            .semantics(
                                Semantics::new(Role::Button)
                                    .name(t!("ai-chat-stop"))
                                    .value(key)
                                    .test_id("ai-stop")
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.stop_shown(cx);
                            })),
                    )
                }),
        )
    }

    /// The transcript entries, the needs-you part and the composer of the shown agent session.
    pub(super) fn agent_parts(
        &mut self,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Option<AnyElement>, AnyElement) {
        if self.shown == CLAUDE_START {
            return (
                vec![self.claude_start_card(cx)],
                None,
                div().into_any_element(),
            );
        }
        let agents = self.ensure_agents(cx);
        let id = self.shown.clone();
        let entries = agents.read(cx).entries_of(&id);
        let terminal = self
            .shown_entry()
            .is_some_and(|s| s.kind == Kind::ClaudeCode);
        let name = self
            .shown_entry()
            .map_or_else(|| id.clone(), |s| s.name.clone());
        let last = entries.last().map_or(0, |e| e.text.len());
        let rows = self.agent_transcript(&entries, &name, cx);
        let (keys, mut items): (Vec<u64>, Vec<AnyElement>) =
            self.with_failed_lines(rows).into_iter().unzip();
        // A terminal agent's confined terminal, read-only (`SPEC-0357` v5.9 behaviour 35).
        let confined = self.confined_view(&id, cx);
        let read_only = confined.is_some();
        items.extend(confined);
        // A muted line of an error is new content too: followed like an entry (behaviours 33, 44).
        let failed = self.dock.failed.get(&id).map_or(0, Vec::len);
        self.follow_content((entries.len() + failed, last), keys);
        if self.place_unsettled() {
            // One more frame checks the kept place against the new layout.
            cx.notify();
        }
        let composer = if terminal {
            self.terminal_line(&id, cx)
        } else if read_only {
            Self::confined_line()
        } else if let Some(ended) = self.ended_line(cx) {
            ended
        } else {
            self.agent_composer(&agents, cx)
        };
        (items, Some(agents.into_any_element()), composer)
    }

    /// "Type in Claude Code's terminal" with Show terminal, in place of a composer (behaviour 58).
    fn terminal_line(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let id = id.to_owned();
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
                            .name(t!("ai-chat-terminal-line"))
                            .test_id("ai-terminal-line"),
                    )
                    .child(t!("ai-chat-terminal-line")),
            )
            .child(
                crate::metrics::button("ai-show-terminal", t!("ai-chat-show-terminal"), true)
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("ai-chat-show-terminal"))
                            .test_id("ai-show-terminal")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                        cx.emit(AiChatEvent::Agents(AgentsEvent::ShowTerminal(id.clone())))
                    })),
            )
            .into_any_element()
    }

    /// The composer of a hosted agent: its attachments, + File, + Selection, the message field
    /// (framed while the agent waits for an answer) and Send.
    fn agent_composer(
        &self,
        agents: &gpui::Entity<crate::AgentsView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let a = agents.read(cx);
        let labels = a.context_labels();
        // The agent asks: the frame takes the accent colour, the placeholder says whom to answer
        // (`SPEC-0363` behaviour 32).
        let answer = self
            .shown_entry()
            .is_some_and(|s| s.status == Status::NeedsInput);
        let name = self.shown_entry().map_or_else(String::new, |s| {
            ferris_idea_ai::context::mask_secrets(&crate::agents_view::clean(&s.name)).0
        });
        let can = self.shown_entry().is_some_and(|s| {
            matches!(
                s.status,
                Status::Ready | Status::NeedsInput | Status::Error | Status::Stopped
            )
        });
        let empty = self.question(cx).trim().is_empty();
        let queues = self.queues_now();
        let send = if queues {
            t!("ai-chat-queue")
        } else {
            t!("ai-chat-send")
        };
        let can = can || queues;
        let small = |id: &'static str, label: String, name: String| {
            super::small_button(id, label)
                .relative()
                .semantics(super::button_semantics(&name, id.into(), Effect::None))
        };
        div()
            .p_2()
            .flex_none()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded(px(8.))
                    .when(answer, |d| d.border_2().border_color(c(p.focus)))
                    .when(!answer, |d| d.border_1().border_color(c(p.separator)))
                    .bg(gpui::rgb(p.background))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                small(
                                    "agents-attach-file",
                                    t!("ai-chat-add-file"),
                                    t!("ai-chat-add-file-name"),
                                )
                                .on_click(cx.listener(
                                    |_, _: &gpui::ClickEvent, _, cx| {
                                        cx.emit(AiChatEvent::Agents(AgentsEvent::AttachContext(
                                            ContextKind::File,
                                        )))
                                    },
                                )),
                            )
                            .child(
                                small(
                                    "agents-attach-selection",
                                    t!("ai-chat-add-selection"),
                                    t!("ai-chat-add-selection-name"),
                                )
                                .on_click(cx.listener(
                                    |_, _: &gpui::ClickEvent, _, cx| {
                                        cx.emit(AiChatEvent::Agents(AgentsEvent::AttachContext(
                                            ContextKind::Selection,
                                        )))
                                    },
                                )),
                            )
                            .children(labels.into_iter().enumerate().map(|(i, label)| {
                                let agents = agents.clone();
                                super::small_button(("agents-context", i), format!("{label} ×"))
                                    .relative()
                                    .semantics(super::button_semantics(
                                        &t!("ai-chat-context-remove", label = label.as_str()),
                                        format!("agents-context-{i}"),
                                        Effect::None,
                                    ))
                                    .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                        agents.update(cx, |a, cx| a.remove_context(i, cx))
                                    }))
                            })),
                    )
                    .child(self.field(
                        &if answer {
                            t!("ai-chat-message-answer")
                        } else {
                            t!("ai-chat-message")
                        },
                        if answer {
                            t!("ai-chat-answer-hint", name = name)
                        } else {
                            t!("ai-chat-message-hint", name = name)
                        },
                        cx,
                    ))
                    .child(
                        div().w_full().flex().justify_end().child(
                            crate::metrics::button("ai-send", send.clone(), true)
                                .when(!can || empty, |d| d.opacity(0.5))
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Button)
                                        .name(send)
                                        .test_id("ai-send")
                                        .enabled(can && !empty)
                                        .action(AxAction::Click)
                                        .effects(&[Effect::Run]),
                                )
                                .on_click(
                                    cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.enter(cx)),
                                ),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// Sends the field's text to the shown hosted agent (`SPEC-0357` behaviour 7).
    pub(super) fn send_to_agent(&mut self, cx: &mut Context<Self>) {
        let text = self.question(cx);
        let Some(agents) = self.agents.clone() else {
            return;
        };
        let id = self.shown.clone();
        let sent = agents.update(cx, |a, cx| {
            a.select(&id, cx);
            a.send_text(&text, cx)
        });
        if sent {
            self.input.update(cx, |f, cx| f.set_text("", cx));
            self.follow = true;
            // The session works again: the previous turn's error leaves the dock now, not at the
            // next look (`SPEC-0363` behaviour 33).
            self.latest = self.sessions_registry.sessions();
        }
        cx.notify();
    }

    /// ⋯ (More) of the shown session (behaviour 4): Show terminal for Claude Code, Agent log
    /// (behaviour 45), Close session.
    /// Stop is not here: it has one place, the status line.
    pub(super) fn more_menu(&self, cx: &mut Context<Self>) -> Div {
        let terminal = self
            .shown_entry()
            .is_some_and(|s| s.kind == Kind::ClaudeCode);
        // A hosted agent whose program still runs can be ended; the chat and Claude Code stay.
        let closable = self.shown != self.chat_id
            && self
                .shown_entry()
                .is_some_and(|s| matches!(s.kind, Kind::Agent | Kind::ClaudePlan))
            && self
                .sessions_registry
                .host()
                .snapshot(&self.shown)
                .is_ok_and(|s| !s.exited);
        let hosted = self.shown != self.chat_id
            && self
                .shown_entry()
                .is_some_and(|s| matches!(s.kind, Kind::Agent | Kind::ClaudePlan));
        let claude_agent = self.shown != self.chat_id
            && self
                .shown_entry()
                .is_some_and(|s| s.kind == Kind::ClaudePlan);
        let token_needed = self
            .agents
            .as_ref()
            .is_some_and(|a| a.read(cx).claude_token_needed(cx));
        let item = |id: &'static str, name: String| MenuRow {
            view: self,
            id: id.into(),
            row: Self::popup_row(id.into(), name.clone(), Role::MenuItem, Effect::None, false)
                .child(name),
            person: false,
        };
        div()
            .flex()
            .flex_col()
            .when(terminal, |d| {
                let id = self.shown.clone();
                d.child(
                    item("ai-more-terminal", t!("ai-chat-show-terminal")).on_choose(
                        cx,
                        move |this, _, cx| {
                            this.close_popup(cx);
                            cx.emit(AiChatEvent::Agents(AgentsEvent::ShowTerminal(id.clone())))
                        },
                    ),
                )
            })
            .when(hosted, |d| {
                d.child(
                    item("ai-more-log", t!("ai-chat-menu-log")).on_choose(cx, |this, _, cx| {
                        this.close_popup(cx);
                        this.open_agent_log(cx);
                    }),
                )
            })
            .when(closable, |d| {
                let id = self.shown.clone();
                d.child(item("ai-more-close", t!("ai-chat-menu-close")).on_choose(
                    cx,
                    move |this, _, cx| {
                        this.close_popup(cx);
                        if let Some(a) = this.agents.clone() {
                            a.update(cx, |a, cx| a.stop(&id, cx));
                        }
                    },
                ))
            })
            // The Claude Agent's sign-in token for this project (`SPEC-0363` v1.6 behaviour 4).
            .when(claude_agent && token_needed, |d| {
                d.child(
                    item(
                        "ai-more-sign-in-token",
                        protected!("ai-chat-asks-token").into(),
                    )
                    .on_choose(cx, |this, _, cx| {
                        this.close_popup(cx);
                        let agents = this.ensure_agents(cx);
                        agents.update(cx, |a, cx| a.open_claude_token_card(cx));
                    }),
                )
            })
            // The agent inbox (behaviour 59) and why notifications do not reach the person.
            .child(
                item("ai-more-inbox", t!("ai-chat-menu-inbox"))
                    .on_choose(cx, |this, _, cx| this.open_inbox(cx)),
            )
            .children(self.notify_note())
    }

    /// Moves the focus to the composer when the shown agent waits for an answer (behaviour 21:
    /// only on the person's own click or key).
    pub(super) fn focus_answer(&self, window: &mut Window, cx: &mut Context<Self>) {
        let wants = self
            .agents
            .as_ref()
            .is_some_and(|a| a.read(cx).needed_of(&self.shown) == Some(Needed::Answer));
        if wants {
            let f = self.input.read(cx).focus();
            window.focus(&f, cx);
        }
    }
}
