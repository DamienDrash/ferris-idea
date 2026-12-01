//! The three parts of the Agents tab (`SPEC-0357` v4 behaviours 26–29, IMP-0589): the agent
//! list with one action per row, the Add or start an agent area, and the selected agent's card
//! with the needs-you block, the output in words and the task field.

use ferris_idea_core::agent_host::{AgentSnapshot, AgentState};
use ferris_idea_core::agent_turns::TurnChanges;
use ferris_idea_core::terminal_agents::{self as terms, SessionSnapshot};
use gpui::{
    AnyElement, Context, Div, FontWeight, KeyDownEvent, Stateful, Window, div, prelude::*, px,
};

use super::{
    AgentsEvent, AgentsView, ContextKind, Needed, button, button_node, claude_acp_label,
    is_claude_acp, masked, readable, state_words,
};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// Highest the agent list grows before it scrolls.
const LIST_HEIGHT: f32 = 150.;
/// Highest the Add or start an agent area grows before it scrolls.
const ADD_HEIGHT: f32 = 220.;
/// Highest the needs-you block grows before it scrolls (behaviour 27).
const NEEDED_HEIGHT: f32 = 240.;

/// One row of the agent list, whatever kind of agent it is.
struct Row {
    id: String,
    label: String,
    /// The accessible name, `<id> <title> <state>`.
    name: String,
    words: &'static str,
    state: AgentState,
    running: bool,
    needed: Option<Needed>,
}

impl AgentsView {
    fn hosted_row(&self, s: &AgentSnapshot) -> Row {
        let words = state_words(s.state);
        Row {
            id: s.id.clone(),
            label: match &s.title {
                Some(t) => format!("{} — {}", s.id, masked(t)),
                None => s.id.clone(),
            },
            name: match &s.title {
                Some(t) => format!("{} {} {words}", s.id, masked(t)),
                None => format!("{} {words}", s.id),
            },
            words,
            state: s.state,
            running: !s.exited,
            needed: self.needed_of(&s.id),
        }
    }

    fn terminal_row(&self, s: &SessionSnapshot) -> Row {
        let words = state_words(s.state);
        let title = masked(&s.title);
        Row {
            id: s.id.clone(),
            // Until the first prompt titles it, the title is the program's name.
            label: if title == terms::PROGRAM {
                title.clone()
            } else {
                format!("{} — {title}", terms::PROGRAM)
            },
            name: format!("{} {title} {words}", s.id),
            words,
            state: s.state,
            running: !s.ended,
            needed: s.needs_person().then_some(Needed::Terminal),
        }
    }

    /// The state badge; for an agent that needs the person a button that goes there
    /// (behaviour 28).
    fn badge(&self, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let pal = Palette::current();
        let Some(needed) = r.needed else {
            let colour = match r.state {
                AgentState::Failed | AgentState::Unknown => pal.status_text(Status::Warning),
                _ => pal.ui_dim,
            };
            return div()
                .flex_none()
                .text_xs()
                .text_color(c(colour))
                .child(r.words)
                .into_any_element();
        };
        let test_id = format!("agents-badge-{}", r.id);
        let id = r.id.clone();
        button(gpui::SharedString::from(test_id.clone()), r.words)
            .border_color(c(pal.status_text(Status::Warning)))
            .text_color(c(pal.status_text(Status::Warning)))
            .font_weight(FontWeight::SEMIBOLD)
            .relative()
            .semantics(button_node(
                &format!("{}: go to {} of {}", r.words, needed.target(), r.id),
                test_id,
                Effect::None,
            ))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                cx.stop_propagation();
                this.go_to_needed(&id, window, cx)
            }))
            .into_any_element()
    }

    /// A row of the agent list: name, badge, at most one action (behaviour 26).
    fn list_row(&self, r: Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let pal = Palette::current();
        let on = self.selected.as_deref() == Some(r.id.as_str());
        let id = r.id.clone();
        let stop_id = r.id.clone();
        let stop = r.running
            && r.needed.is_none()
            && matches!(
                r.state,
                AgentState::Working | AgentState::Idle | AgentState::Unknown
            );
        let badge = self.badge(&r, cx);
        div()
            .id(gpui::SharedString::from(format!("agents-row-{}", r.id)))
            .relative()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(r.name.clone())
                    .selected(on)
                    .test_id(format!("agents-row-{}", r.id))
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .flex()
            .items_center()
            .gap_2()
            .h(px(24.))
            .px_1()
            .rounded(px(4.))
            .when(on, |d| d.bg(c(pal.tree_selection)))
            .when(!on, |d| d.hover(|h| h.bg(c(pal.tree_hover))))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                this.select(&id, cx);
                window.focus(&this.list_focus);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(r.label),
            )
            .child(badge)
            .when(stop, |d| {
                let test_id = format!("agents-row-stop-{}", r.id);
                d.child(
                    button(gpui::SharedString::from(test_id.clone()), "Stop")
                        .relative()
                        .semantics(button_node(
                            &format!("Stop {}", r.id),
                            test_id,
                            Effect::None,
                        ))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.stop(&stop_id, cx)
                        })),
                )
            })
    }

    fn on_list_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "up" => self.move_selection(-1, cx),
            "down" => self.move_selection(1, cx),
            "enter" => {
                if let Some(id) = self.selected.clone() {
                    self.go_to_needed(&id, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The agent list (behaviour 26).
    pub(super) fn list_section(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let pal = Palette::current();
        let mut rows: Vec<Row> = self
            .host
            .list()
            .iter()
            .map(|s| self.hosted_row(s))
            .collect();
        rows.extend(self.terminals.list().iter().map(|s| self.terminal_row(s)));
        let earlier = if self.claude_found {
            self.resumable.clone()
        } else {
            Vec::new()
        };
        let empty = rows.is_empty() && earlier.is_empty();
        let needing = rows.iter().filter(|r| r.needed.is_some()).count();
        div()
            .id("agents-list")
            .track_focus(&self.list_focus)
            .on_key_down(cx.listener(Self::on_list_key))
            .relative()
            .semantics(
                Semantics::new(Role::List)
                    .name(if needing > 0 {
                        format!("Agents, {needing} need you")
                    } else {
                        "Agents".to_owned()
                    })
                    .test_id("agents-list")
                    .handles_keys(&["up", "down", "enter"]),
            )
            .flex_none()
            .max_h(px(LIST_HEIGHT))
            .overflow_y_scroll()
            .px_3()
            .pt_2()
            .pb_1()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(pal.ui_dim))
                    .child("Agents"),
            )
            .when(empty, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(pal.ui_muted))
                        .child("No agent yet. Start one under Add or start an agent."),
                )
            })
            .children(rows.into_iter().map(|r| self.list_row(r, cx)))
            .children(
                earlier
                    .iter()
                    .enumerate()
                    .map(|(i, (session, title))| self.resumable_row(i, session, title, cx)),
            )
    }

    /// The Add or start an agent area (behaviour 26).
    pub(super) fn add_section(&self, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let plan = crate::appearance::ide_settings(cx).ai.claude_plan_mode;
        let open = self.add_area_open();
        let configured: Vec<(String, String)> = self
            .config
            .config
            .agent
            .iter()
            .map(|a| {
                let name = a.name.clone().unwrap_or_else(|| a.id.clone());
                // The Claude ACP adapter and the Claude plan (v2 behaviour 23).
                let name = if is_claude_acp(&a.command) {
                    format!("{name} — {}", claude_acp_label(plan))
                } else {
                    name
                };
                (a.id.clone(), name)
            })
            .collect();
        let found: Vec<usize> = self
            .found
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.configured)
            .map(|(i, _)| i)
            .collect();
        let offered = configured.len() + usize::from(self.claude_found) + found.len();
        let header = format!(
            "{} Add or start an agent ({offered})",
            if open { "▾" } else { "▸" }
        );
        let mut area = div().flex_none().flex().flex_col().child(
            div()
                .id("agents-add-area")
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name("Add or start an agent")
                        .value(if open { "open" } else { "closed" })
                        .expanded(open)
                        .test_id("agents-add-area")
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .mx_3()
                .my_1()
                .px_1()
                .h(px(22.))
                .flex()
                .items_center()
                .rounded(px(4.))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(pal.ui_dim))
                .cursor_pointer()
                .hover(|s| s.bg(c(pal.tree_hover)))
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.toggle_add_area(cx)))
                .child(header),
        );
        if !open {
            return area;
        }
        let body = div()
            .id("agents-add-body")
            .max_h(px(ADD_HEIGHT))
            .overflow_y_scroll()
            .px_3()
            .pb_2()
            .flex()
            .flex_col()
            .gap_1()
            .when_some(self.config.problem.clone(), |d, prob| {
                d.child(
                    div()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(prob.clone())
                                .test_id("agents-config-problem"),
                        )
                        .text_xs()
                        .text_color(c(pal.status_text(Status::Error)))
                        .child(prob),
                )
            })
            .when(configured.is_empty() && self.config.problem.is_none(), |d| {
                d.child(div().text_xs().text_color(c(pal.ui_muted)).child(
                    "No agent is configured. Add one found on this computer, or write it into agent-host.toml in your settings folder.",
                ))
            })
            .children(configured.into_iter().map(|(id, name)| {
                let test_id = format!("agents-start-{id}");
                let agent = id.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(name.clone()))
                    .child(
                        button(gpui::SharedString::from(test_id.clone()), "Start")
                            .relative()
                            .semantics(button_node(&format!("Start {name}"), test_id, Effect::Run))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.start(&agent, cx)
                            })),
                    )
            }))
            .when(self.claude_found, |d| d.child(self.claude_code_row(cx)))
            .when(!found.is_empty(), |d| {
                d.child(
                    div()
                        .pt_1()
                        .text_xs()
                        .text_color(c(pal.ui_dim))
                        .child("Found on this computer"),
                )
            })
            .children(found.into_iter().map(|i| {
                let f = &self.found[i];
                let test_id = format!("agents-add-{}", f.id);
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(format!(
                                "{} — {} {}{}",
                                f.name,
                                f.command.display(),
                                f.args.join(" "),
                                if is_claude_acp(&f.command) {
                                    format!(" — {}", claude_acp_label(plan))
                                } else {
                                    String::new()
                                }
                            )),
                    )
                    .child(
                        button(gpui::SharedString::from(test_id.clone()), "Add")
                            .relative()
                            // Configuring a program is the person's decision (behaviour 3).
                            .semantics(button_node(&format!("Add {}", f.name), test_id, Effect::Trust))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.add(i, cx)
                            })),
                    )
            }));
        area = area.child(body);
        area
    }

    /// The sign-in choices of `s` (`SPEC-0348` v3 behaviour 34), only in the needs-you block.
    fn sign_in_buttons(&self, s: &AgentSnapshot, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(s.auth_methods.iter().enumerate().map(|(i, m)| {
                let method = m.id.clone();
                // After a failed attempt the methods are offered to try again (v3.1).
                let verb = if s.sign_in_retry {
                    "Try again"
                } else {
                    "Sign in"
                };
                let label = format!("{verb}: {}", masked(&m.name));
                let test_id = format!("agents-sign-in-{i}");
                button(gpui::SharedString::from(test_id.clone()), label.clone())
                    .relative()
                    // Signing in is the person's decision, with the pointer only (behaviour 28).
                    .semantics(button_node(&label, test_id, Effect::Trust))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.sign_in(&method, cx)
                    }))
            }))
    }

    fn on_needed_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => window.focus(&self.list_focus),
            "enter" => match self.selected.clone() {
                // Showing the terminal answers nothing; Allow and sign-in stay pointer-only.
                Some(id) if self.needed_of(&id) == Some(Needed::Terminal) => {
                    cx.emit(AgentsEvent::ShowTerminal(id))
                }
                _ => return,
            },
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Agent words for the block: the summary of `text` (behaviour 29).
    fn words_line(text: &str) -> Div {
        let pal = Palette::current();
        let r = readable(&masked(text));
        div()
            .relative()
            .semantics(
                Semantics::new(Role::Label)
                    .name(r.summary.clone())
                    .test_id("agents-needed-text"),
            )
            .text_sm()
            .text_color(c(pal.ui_text))
            .child(r.summary)
    }

    /// The needs-you block of the selected agent (behaviour 27).
    fn needed_block(
        &self,
        needed: Needed,
        hosted: Option<&AgentSnapshot>,
        session: Option<&SessionSnapshot>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let pal = Palette::current();
        let jumped = self.jumped.is_some() && self.jumped == self.selected;
        let mut block = div()
            .id("agents-needed")
            .track_focus(&self.needed_focus)
            .on_key_down(cx.listener(Self::on_needed_key))
            .relative()
            .semantics(
                Semantics::new(Role::Group)
                    .name(needed.heading())
                    .selected(jumped)
                    .test_id("agents-needed")
                    .handles_keys(&["enter", "escape"]),
            )
            .flex_none()
            .mx_3()
            .mt_1()
            .p_2()
            .max_h(px(NEEDED_HEIGHT))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(6.))
            .border_2()
            .border_color(c(pal.focus))
            .when(jumped, |d| d.bg(c(pal.tree_selection)))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(pal.status_text(Status::Warning)))
                    .child(needed.heading()),
            );
        match (needed, hosted, session) {
            (Needed::Approval, Some(s), _) => {
                block = block.children(s.pending_approvals.iter().map(|p| self.card(p, cx)));
            }
            (Needed::SignIn, Some(s), _) => {
                block =
                    block
                        .child(Self::words_line(&s.detail))
                        .child(div().text_xs().text_color(c(pal.ui_dim)).child(
                            "Choose how to sign in; the agent's own program does the sign-in.",
                        ))
                        .child(self.sign_in_buttons(s, cx));
            }
            (Needed::Answer, Some(s), _) => {
                block = block.child(Self::words_line(&s.detail)).child(
                    div()
                        .text_xs()
                        .text_color(c(pal.ui_dim))
                        .child("Type your answer in the task field below."),
                );
            }
            (Needed::Terminal, _, Some(s)) => {
                let id = s.id.clone();
                block = block.child(Self::words_line(&s.detail)).child(
                    div().flex().child(
                        button("agents-needed-show", "Show terminal")
                            .relative()
                            .semantics(button_node(
                                "Show Claude Code's terminal",
                                "agents-needed-show".into(),
                                Effect::None,
                            ))
                            .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(AgentsEvent::ShowTerminal(id.clone()))
                            })),
                    ),
                );
            }
            _ => {}
        }
        block
    }

    /// The selected agent's card: header, needs-you block, options, output, changes, task field
    /// (behaviours 26–29).
    pub(super) fn card_section(&self, changes: Option<TurnChanges>, cx: &mut Context<Self>) -> Div {
        let snapshot = self.selected_snapshot();
        let session = self
            .selected
            .as_ref()
            .and_then(|id| self.terminals.snapshot(id));
        let needed = self.needed();
        let entries = self.entries();
        let header = snapshot
            .as_ref()
            .map(|s| self.hosted_row(s))
            .or_else(|| session.as_ref().map(|s| self.terminal_row(s)));
        let can_prompt = snapshot.as_ref().is_some_and(|s| {
            matches!(s.state, AgentState::WaitingForInput | AgentState::Idle) && !s.exited
        });
        let why_not = match &snapshot {
            None if session.is_some() => "Type in Claude Code's terminal".to_owned(),
            None => "Start an agent, then describe the task here".to_owned(),
            Some(_) if can_prompt => {
                "Describe the task for the agent (Enter sends, Shift+Enter: new line)".to_owned()
            }
            Some(s) => format!(
                "The agent is {}: {}",
                state_words(s.state).to_lowercase(),
                readable(&masked(&s.detail)).summary
            ),
        };
        let answer = needed == Some(Needed::Answer);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when_some(header, |d, r| d.child(self.card_header(r, cx)))
            .when_some(needed, |d, n| {
                d.child(self.needed_block(n, snapshot.as_ref(), session.as_ref(), cx))
            })
            .when_some(snapshot.clone(), |d, s| {
                d.child(
                    div()
                        .flex_none()
                        .px_3()
                        .pt_1()
                        .child(self.options_row(&s, cx)),
                )
            })
            .child(
                div()
                    .id("agents-output")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_3()
                    .py_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        entries
                            .iter()
                            .filter(|e| e.kind != "state")
                            .map(|e| self.entry(e.seq, &e.kind, &e.text, cx)),
                    )
                    .when_some(changes, |d, t| d.child(self.changes_block(&t, cx))),
            )
            .child(self.prompt_area(can_prompt, answer, why_not, cx))
    }

    /// The card's header: name, state, Stop and Show terminal (behaviour 26).
    fn card_header(&self, r: Row, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let terminal = self.is_terminal(&r.id);
        let stop_id = r.id.clone();
        let show_id = r.id.clone();
        div()
            .flex_none()
            .px_3()
            .pt_2()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(r.label.clone()),
            )
            .child(
                div()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(r.words)
                            .test_id("agents-card-state"),
                    )
                    .text_xs()
                    .text_color(c(if r.needed.is_some() {
                        pal.status_text(Status::Warning)
                    } else {
                        pal.ui_dim
                    }))
                    .child(r.words),
            )
            .when(r.running, |d| {
                let stop = format!("agents-stop-{}", r.id);
                d.child(
                    button(gpui::SharedString::from(stop.clone()), "Stop")
                        .relative()
                        .semantics(button_node("Stop", stop, Effect::None))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            this.stop(&stop_id, cx)
                        })),
                )
            })
            .when(r.running && terminal, |d| {
                let show = format!("agents-show-{}", r.id);
                d.child(
                    button(gpui::SharedString::from(show.clone()), "Show terminal")
                        .relative()
                        .semantics(button_node("Show terminal", show, Effect::None))
                        .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                            cx.emit(AgentsEvent::ShowTerminal(show_id.clone()))
                        })),
                )
            })
    }

    /// One output entry in words, with Details for what the summary left out (behaviour 29).
    fn entry(&self, seq: u64, kind: &str, text: &str, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let dim = matches!(kind, "thought" | "stderr" | "host");
        let strong = kind == "prompt";
        let raw = masked(text);
        let r = readable(&raw);
        let open = self.details.contains(&seq);
        let toggle = format!("agents-details-{seq}");
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(pal.ui_dim))
                            .child(kind.to_owned()),
                    )
                    .when(r.shortened, |d| {
                        d.child(
                            button(
                                gpui::SharedString::from(toggle.clone()),
                                if open { "Hide details" } else { "Details" },
                            )
                            .relative()
                            .semantics(button_node("Details", toggle, Effect::None).expanded(open))
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, _, cx| {
                                    if !this.details.remove(&seq) {
                                        this.details.insert(seq);
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(r.summary.clone())
                            .test_id(format!("agents-entry-{seq}")),
                    )
                    .text_sm()
                    .when(dim, |d| d.text_color(c(pal.ui_muted)))
                    .when(strong, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(r.summary),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Label)
                                .name(raw.clone())
                                .test_id(format!("agents-raw-{seq}")),
                        )
                        .mt_1()
                        .p_1()
                        .rounded(px(4.))
                        .bg(c(pal.island))
                        .font_family(crate::fonts::editor_family())
                        .text_xs()
                        .text_color(c(pal.ui_muted))
                        .child(raw),
                )
            })
    }

    /// Attachments, the task field and its buttons (behaviours 7, 37); framed when the agent
    /// waits for an answer (behaviour 27).
    fn prompt_area(
        &self,
        can_prompt: bool,
        answer: bool,
        why_not: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let pal = Palette::current();
        div()
            .flex_none()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .when(!self.context.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap_1().children(
                    self.context.iter().enumerate().map(|(i, (label, body))| {
                        let test_id = format!("agents-context-{i}");
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_1()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(c(pal.separator))
                            .text_xs()
                            .child(format!("{label} ({} chars)", body.chars().count()))
                            .child(
                                button(gpui::SharedString::from(test_id.clone()), "×")
                                    .relative()
                                    .semantics(button_node(
                                        &format!("Remove {label}"),
                                        test_id,
                                        Effect::None,
                                    ))
                                    .on_click(cx.listener(
                                        move |this, _: &gpui::ClickEvent, _, cx| {
                                            this.remove_context(i, cx)
                                        },
                                    )),
                            )
                    }),
                ))
            })
            .child(div().text_xs().text_color(c(pal.ui_dim)).child(why_not))
            .child(
                div()
                    .id("agents-prompt")
                    .capture_key_down(cx.listener(Self::on_key))
                    .relative()
                    .semantics(
                        Semantics::new(Role::MultilineTextInput)
                            .name(if answer {
                                "Task for the agent: it waits for your answer"
                            } else {
                                "Task for the agent"
                            })
                            .test_id("agents-prompt")
                            // Typing changes nothing; Send carries the effect.
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .min_h(px(44.))
                    .p_1()
                    .rounded(px(6.))
                    .when(answer, |d| d.border_2().border_color(c(pal.focus)))
                    .when(!answer, |d| d.border_1().border_color(c(pal.separator)))
                    .child(self.input.clone()),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        button("agents-attach-file", "+ File")
                            .relative()
                            .semantics(button_node(
                                "Attach the open file",
                                "agents-attach-file".into(),
                                Effect::None,
                            ))
                            .on_click(cx.listener(|_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(AgentsEvent::AttachContext(ContextKind::File))
                            })),
                    )
                    .child(
                        button("agents-attach-selection", "+ Selection")
                            .relative()
                            .semantics(button_node(
                                "Attach the selection",
                                "agents-attach-selection".into(),
                                Effect::None,
                            ))
                            .on_click(cx.listener(|_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(AgentsEvent::AttachContext(ContextKind::Selection))
                            })),
                    )
                    .child(
                        button("agents-send", "Send")
                            .relative()
                            .semantics(button_node("Send", "agents-send".into(), Effect::Run))
                            .when(!can_prompt, |d| d.opacity(0.5))
                            .on_click(
                                cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.send(cx)),
                            ),
                    ),
            )
    }
}
