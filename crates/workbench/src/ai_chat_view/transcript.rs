//! An agent's transcript in the one conversation component (`SPEC-0363` behaviours 40–43): the
//! host's output entries as the person's prompts, the agent's messages under its name, thoughts
//! collapsed to "Thought for 6 s", tool rows in our words by ACP kind with their running time, a
//! check or "failed", the newest plan of a turn as a checklist, and one muted line for mode,
//! decision and host lines. The agent's standard error is never drawn here. All agent text is
//! cleaned: control codes taken out, secrets masked, long text summarised with Show full text; a
//! message is drawn with its Markdown (`agent_markdown`), any other text plain; a Markdown link is
//! its label, and only one to a file of the project opens (v1.5 behaviour 43).

use ferris_idea_core::agent_host::{OutputEntry, ToolCall};
use ferris_idea_core::ai_sessions::tool_rows;
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, Div, FontWeight, KeyDownEvent, Window, div, prelude::*, px};

use super::AiChatView;
use crate::agents_view::{full_text, readable};
use crate::ai_markdown as md;
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// One entry of an agent's transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Item {
    /// The person's prompt.
    You(String),
    /// The agent's message.
    Says(String),
    /// A thought and how long it took.
    Thought { text: String, secs: u64 },
    /// A tool call as its newest update says, and how long it ran (so far).
    Tool { call: ToolCall, secs: u64 },
    /// The plan's items: done, and the item's words.
    Plan(Vec<(bool, String)>),
    /// Mode, model, sign-in, decision and host lines.
    Line(String),
    /// How the agent was started, a line each (v1.9 behaviour 40).
    Start(Vec<String>),
    /// The end of a turn that changed files: its card (behaviour 46), by number and time.
    Turn { turn: u64, time: u64 },
}

/// The items of `entries` with the seq of their first entry; `now` counts a running call's
/// time (behaviours 40–42). Updates of a call change its row; a newer plan of the same turn
/// replaces the older one. The entries numbered in `start` say how the agent was started and are
/// one row.
pub(crate) fn items(entries: &[OutputEntry], start: &[u64], now: u64) -> Vec<(u64, Item)> {
    let mut out: Vec<(u64, Item)> = Vec::new();
    // Where each call's row is, and when its first entry came.
    let mut calls: Vec<(String, usize, u64)> = Vec::new();
    let mut plan: Option<usize> = None;
    let mut started: Option<usize> = None;
    let mut before = entries.first().map_or(now, |e| e.time);
    for e in entries {
        let item = match e.kind.as_str() {
            "prompt" => {
                plan = None;
                Item::You(e.text.clone())
            }
            "message" => Item::Says(e.text.clone()),
            "thought" => Item::Thought {
                text: e.text.clone(),
                secs: e.time.saturating_sub(before).max(1),
            },
            "tool_call" => {
                let call = e.tool.clone().unwrap_or_else(|| {
                    let (title, status) = e.text.rsplit_once(" [").unwrap_or((&e.text, ""));
                    ToolCall {
                        target: title.to_owned(),
                        status: status.trim_end_matches(']').to_owned(),
                        ..ToolCall::default()
                    }
                });
                let known = calls
                    .iter()
                    .find(|(id, _, _)| !call.id.is_empty() && *id == call.id)
                    .map(|(_, at, since)| (*at, *since));
                let (at, since) = match known {
                    Some(k) => k,
                    None => {
                        calls.push((call.id.clone(), out.len(), e.time));
                        out.push((e.seq, Item::Line(String::new())));
                        (out.len() - 1, e.time)
                    }
                };
                let end = if tool_rows::running(&call) {
                    now
                } else {
                    e.time
                };
                out[at].1 = Item::Tool {
                    secs: end.saturating_sub(since),
                    call,
                };
                before = e.time;
                continue;
            }
            "plan" => {
                let list = e
                    .text
                    .lines()
                    .filter_map(|l| l.strip_prefix("- ["))
                    .filter_map(|l| l.split_once("] "))
                    .map(|(status, words)| (status == "completed", words.to_owned()))
                    .collect();
                before = e.time;
                if let Some(at) = plan {
                    out[at].1 = Item::Plan(list);
                    continue;
                }
                plan = Some(out.len());
                Item::Plan(list)
            }
            // The agent's standard error goes to its log, the state to the status line
            // (behaviours 22, 45).
            "stderr" | "state" => continue,
            // A waiting request stands in the dock; its decision is the line (behaviour 34).
            "permission" => continue,
            // A turn's changes are its card; one without changes has none (behaviour 46).
            "changes" if !e.text.contains(" undone: ") => {
                let n = e
                    .text
                    .strip_prefix("turn ")
                    .and_then(|r| r.split(' ').next());
                match n.and_then(|n| n.parse().ok()) {
                    Some(turn) if !e.text.contains("changed no file") => {
                        Item::Turn { turn, time: e.time }
                    }
                    _ => continue,
                }
            }
            _ if start.contains(&e.seq) => {
                before = e.time;
                if let Some((_, Item::Start(lines))) = started.and_then(|at| out.get_mut(at)) {
                    lines.push(e.text.clone());
                    continue;
                }
                started = Some(out.len());
                Item::Start(vec![e.text.clone()])
            }
            _ => Item::Line(e.text.clone()),
        };
        before = e.time;
        out.push((e.seq, item));
    }
    out
}

/// Agent words as they may be drawn (behaviour 43).
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(&crate::agents_view::clean(text)).0
}

/// How a text entry is drawn: the words of the button that opens or closes the whole text, if it
/// has one; whether it is open, is laid-out data in the editors' font, is a muted line.
struct EntryLook {
    label: Option<String>,
    open: bool,
    data: bool,
    muted: bool,
}

/// The button that opens and closes a row; `keys` when the keyboard is on it.
fn toggle(
    id: String,
    label: String,
    open: bool,
    keys: Option<&gpui::FocusHandle>,
) -> gpui::Stateful<Div> {
    let p = Palette::current();
    div()
        .id(gpui::SharedString::from(id.clone()))
        .flex_none()
        .px_1()
        .rounded(px(4.))
        .border_1()
        .border_color(gpui::transparent_black())
        .when_some(keys, |d, h| {
            d.track_focus(h).focus(|d| d.border_color(c(p.ui_text)))
        })
        .text_xs()
        .text_color(c(p.ui_muted))
        .cursor_pointer()
        .hover(|s| s.bg(c(p.tree_hover)))
        .relative()
        .semantics(
            Semantics::new(Role::Button)
                .name(label.clone())
                .test_id(id)
                .expanded(open)
                .action(AxAction::Click)
                .effects(&[Effect::None]),
        )
        .child(label)
}

impl AiChatView {
    /// Opens or closes entry `seq` of the shown session; an opened text pauses following
    /// (behaviour 44).
    /// Opens or closes the full text or thought of `seq`. Opening stops following; a full text
    /// opened comes to the top of the view and closed stays in view (`SPEC-0357` behaviour 29).
    fn flip(&mut self, seq: u64, full: bool, cx: &mut Context<Self>) {
        let key = (self.shown.clone(), seq);
        let ix = self.keys.iter().position(|k| *k == seq);
        if self.opened.remove(&key) {
            if let Some(ix) = ix.filter(|_| full) {
                self.scroll.scroll_to_item(ix);
            }
        } else {
            self.opened.insert(key);
            self.follow = false;
            if let Some(ix) = ix.filter(|_| full) {
                self.scroll.scroll_to_top_of_item(ix);
            }
        }
        cx.notify();
    }

    /// The focus of the row `seq` when the keys are on it.
    fn keys_on(&self, seq: u64) -> Option<&gpui::FocusHandle> {
        (self.row_at == Some(seq)).then_some(&self.rows_focus)
    }

    /// Puts the keys on row `seq` and brings it into view.
    fn go_to_row(&mut self, seq: u64, cx: &mut Context<Self>) {
        self.row_at = Some(seq);
        self.follow = false;
        if let Some(ix) = self.keys.iter().position(|k| *k == seq) {
            self.scroll.scroll_to_item(ix);
        }
        cx.notify();
    }

    /// ⇧Tab from the composer: the newest row that opens gets the keys. Whether there is one.
    pub(super) fn enter_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(seq) = self.rows.last().map(|(seq, _)| *seq) else {
            return false;
        };
        self.go_to_row(seq, cx);
        window.focus(&self.rows_focus, cx);
        true
    }

    /// The keys on the transcript's rows that open (`SPEC-0363` v1.9 behaviour 69). Whether the
    /// key was taken.
    pub(super) fn rows_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let m = &k.modifiers;
        if !self.rows_focus.is_focused(window) || m.alt || m.control || m.platform {
            return false;
        }
        let at = self
            .rows
            .iter()
            .position(|(seq, _)| Some(*seq) == self.row_at);
        let last = self.rows.len().saturating_sub(1);
        let to = match k.key.as_str() {
            "up" => at.map_or(last, |i| i.saturating_sub(1)),
            "down" => at.map_or(last, |i| (i + 1).min(last)),
            "home" => 0,
            "end" => last,
            "enter" | "space" => {
                if let Some((seq, full)) = at.map(|i| self.rows[i]) {
                    self.flip(seq, full, cx);
                }
                return true;
            }
            "tab" => {
                // Tab: the field; ⇧Tab: the header's last button.
                let stops = self.tab_stops(cx);
                window.focus(&stops[if m.shift { stops.len() - 1 } else { 0 }], cx);
                self.row_at = None;
                // Nothing is open to read: the transcript follows the newest entry again.
                self.follow = !self.opened.iter().any(|(id, _)| *id == self.shown);
                cx.notify();
                return true;
            }
            _ => return false,
        };
        if let Some((seq, _)) = self.rows.get(to) {
            self.go_to_row(*seq, cx);
        }
        true
    }

    fn is_open(&self, seq: u64) -> bool {
        self.opened.contains(&(self.shown.clone(), seq))
    }

    /// The drawn transcript of the shown agent session: `name` speaks its messages.
    pub(super) fn agent_transcript(
        &mut self,
        entries: &[OutputEntry],
        name: &str,
        cx: &mut Context<Self>,
    ) -> Vec<(u64, AnyElement)> {
        let p = Palette::current();
        let now = ferris_idea_core::ai_sessions::unix_now();
        let mut out = Vec::new();
        let mut speaker = true;
        let mut counts = super::Counts::default();
        let start = self.sessions_registry.host().snapshot(&self.shown);
        let start = start.map(|s| s.start_entries).unwrap_or_default();
        self.rows.clear();
        for (seq, item) in items(entries, &start, now) {
            // The speaker line goes with the item it introduces, so every drawn row has the seq
            // of its entry (the transcript keeps the reader's place by it).
            let says = !matches!(
                item,
                Item::You(_) | Item::Line(_) | Item::Start(_) | Item::Turn { .. }
            ) && speaker;
            if says {
                speaker = false;
            }
            let element = match item {
                Item::You(text) => {
                    speaker = true;
                    Self::you(seq, &masked(&text))
                }
                Item::Says(text) => self.text_entry(seq, &text, false, &mut counts, cx),
                Item::Line(text) => self.text_entry(seq, &text, true, &mut counts, cx),
                Item::Thought { text, secs } => {
                    let text = readable(&masked(&text)).full;
                    self.folded(
                        seq,
                        "ai-thought",
                        t!("ai-chat-thought", secs = secs),
                        text,
                        cx,
                    )
                }
                Item::Start(lines) => {
                    let text = masked(&lines.join("\n"));
                    self.folded(seq, "ai-start", t!("ai-chat-start"), text, cx)
                }
                Item::Tool { call, secs } => Self::tool_row(seq, &call, secs),
                Item::Turn { turn, time } => match self.turn_card(turn, time, cx) {
                    Some(card) => card,
                    None => continue,
                },
                Item::Plan(list) => {
                    let done = list.iter().filter(|(d, _)| *d).count();
                    let head = t!("ai-chat-plan", done = done, all = list.len());
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .text_sm()
                        .relative()
                        .semantics(
                            Semantics::new(Role::List)
                                .name(head.clone())
                                .test_id(format!("ai-plan-{seq}")),
                        )
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(head))
                        .children(list.into_iter().map(|(done, words)| {
                            div()
                                .flex()
                                .gap_2()
                                .when(done, |d| d.text_color(c(p.ui_muted)))
                                .child(if done { "☑" } else { "☐" })
                                .child(masked(&words))
                        }))
                        .into_any_element()
                }
            };
            let element = if says {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_xs().text_color(c(p.ui_dim)).child(masked(name)))
                    .child(element)
                    .into_any_element()
            } else {
                element
            };
            out.push((seq, element));
        }
        out
    }

    /// A row that is closed at first: `label`, and below it `text` dimmed while it is open.
    fn folded(
        &mut self,
        seq: u64,
        id: &str,
        label: String,
        text: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let open = self.is_open(seq);
        self.rows.push((seq, false));
        let label = format!("{} {label}", if open { "▾" } else { "▸" });
        let button = toggle(format!("{id}-{seq}"), label, open, self.keys_on(seq)).on_click(
            cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                // Keys are judged when they go down (`rows_key`).
                if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                    this.flip(seq, false, cx)
                }
            }),
        );
        div()
            .flex()
            .flex_col()
            .child(div().flex().child(button))
            .when(open, |d| {
                d.child(
                    div()
                        .pl_3()
                        .text_sm()
                        .text_color(c(p.ui_muted))
                        .min_w_0()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Label)
                                .name(text.clone())
                                .test_id(format!("{id}-text-{seq}")),
                        )
                        .child(text),
                )
            })
            .into_any_element()
    }

    /// The person's prompt: the same bubble as a chat question (behaviour 40).
    fn you(seq: u64, text: &str) -> AnyElement {
        let p = Palette::current();
        div()
            .w_full()
            .flex()
            .justify_end()
            .child(
                div()
                    .max_w(gpui::relative(0.88))
                    .min_w_0()
                    .px_3()
                    .py_2()
                    .rounded(px(10.))
                    .bg(c(p.tree_selection_inactive))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Article)
                            .name(t!("ai-chat-you"))
                            .value(text.to_owned())
                            .test_id(format!("agents-entry-{seq}")),
                    )
                    .child(text.to_owned()),
            )
            .into_any_element()
    }

    /// A message or a muted line in words; Show full text puts the whole text in the summary's
    /// place (`SPEC-0357` behaviour 29). A Markdown link is its label: one to a file of the
    /// project opens it, any other is plain text with its address (behaviour 43, hand test 221
    /// finding d).
    fn text_entry(
        &mut self,
        seq: u64,
        text: &str,
        muted: bool,
        counts: &mut super::Counts,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let r = readable(&masked(text));
        let open = r.shortened && self.is_open(seq);
        let label = if open {
            t!("ai-chat-less")
        } else {
            match r.more_lines {
                0 => t!("ai-chat-full"),
                n => t!("ai-chat-full-lines", n = n),
            }
        };
        // Data laid out on lines of its own is shown as it is; any other message with its
        // Markdown, whole or shortened (v1.10 behaviour 43).
        let whole = masked(text).trim().to_owned();
        let prose = md::outside_fences(&whole);
        let formatted = !muted && (!open || full_text(&prose) == prose.trim());
        let shown = match (open, formatted) {
            (true, true) => whole,
            (true, false) => r.full,
            (false, _) => r.summary,
        };
        if formatted {
            let blocks = md::agent_blocks(&shown, &self.root, masked);
            let words = super::agent_markdown::plain(&blocks);
            let body = self.agent_blocks(&blocks, counts, cx).into_any_element();
            let look = EntryLook {
                label: r.shortened.then_some(label),
                open,
                data: false,
                muted,
            };
            return self.entry_box(seq, words, body, look, cx);
        }
        let lines: Vec<Vec<md::Run>> = shown
            .lines()
            .map(|l| md::agent_runs(l, &self.root))
            .collect();
        let linked = lines.iter().flatten().any(|r| r.link.is_some());
        let shown = lines
            .iter()
            .map(|l| md::plain(l))
            .collect::<Vec<_>>()
            .join("\n");
        let body: AnyElement = if linked {
            div()
                .flex()
                .flex_col()
                .children(lines.iter().map(|l| {
                    if l.iter().any(|r| r.link.is_some()) {
                        self.flow(l, counts, cx).into_any_element()
                    } else {
                        let line = md::plain(l);
                        div()
                            .child(if line.is_empty() {
                                " ".to_owned()
                            } else {
                                line
                            })
                            .into_any_element()
                    }
                }))
                .into_any_element()
        } else {
            shown.clone().into_any_element()
        };
        let look = EntryLook {
            label: r.shortened.then_some(label),
            open,
            data: open,
            muted,
        };
        self.entry_box(seq, shown, body, look, cx)
    }

    /// The drawn text of entry `seq` with the button that opens or closes the whole of it.
    fn entry_box(
        &mut self,
        seq: u64,
        words: String,
        body: AnyElement,
        look: EntryLook,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let EntryLook {
            label,
            open,
            data,
            muted,
        } = look;
        // Show less stands above an open text, which comes to the top of the view, so it stays
        // reachable however long the text is; Show full text stands below the summary.
        if label.is_some() {
            self.rows.push((seq, true));
        }
        let switch = label.map(|label| {
            let id = format!("agents-details-{seq}");
            div().flex().child(
                toggle(id, label, open, self.keys_on(seq)).on_click(cx.listener(
                    move |this, e: &gpui::ClickEvent, _, cx| {
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.flip(seq, true, cx)
                        }
                    },
                )),
            )
        });
        let (above, below) = if open { (switch, None) } else { (None, switch) };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .children(above)
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(words)
                            .value(if open {
                                t!("ai-chat-text-full")
                            } else {
                                t!("ai-chat-text-summary")
                            })
                            .test_id(format!("agents-entry-{seq}")),
                    )
                    .when(muted, |d| d.text_xs().text_color(c(p.ui_muted)))
                    .when(!muted, |d| d.text_sm())
                    .when(data, |d| {
                        d.p_1()
                            .rounded(px(4.))
                            .bg(c(p.island))
                            .font_family(crate::fonts::editor_family())
                            .text_xs()
                    })
                    .child(body),
            )
            .children(below)
            .into_any_element()
    }

    /// A tool row: the kind's icon, the label in our words, and the running time, a check or
    /// "failed" (behaviour 41).
    fn tool_row(seq: u64, call: &ToolCall, secs: u64) -> AnyElement {
        let p = Palette::current();
        let label = masked(&crate::ai_words::tool_label(call));
        let (state, end): (String, AnyElement) = match call.status.as_str() {
            "completed" => (
                t!("ai-chat-tool-done"),
                crate::icon_images::icon("run/testPassed"),
            ),
            "failed" => (
                t!("ai-chat-tool-failed"),
                div()
                    .flex()
                    .gap_1()
                    .text_color(c(p.status_text(Tone::Warning)))
                    .child(crate::icon_images::icon("status/warning"))
                    .child(t!("ai-chat-tool-failed"))
                    .into_any_element(),
            ),
            _ => (
                t!("ai-chat-tool-running"),
                div()
                    .text_color(c(p.ui_dim))
                    .child(t!("ai-chat-seconds", secs = secs))
                    .into_any_element(),
            ),
        };
        div()
            .w_full()
            .min_w_0()
            .h(px(22.))
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .relative()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(label.clone())
                    .value(state)
                    .test_id(format!("ai-tool-{seq}")),
            )
            .child(crate::icon_images::icon(tool_rows::icon(&call.kind)))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(div().flex_none().text_xs().child(end))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(seq: u64, time: u64, kind: &str, text: &str) -> OutputEntry {
        OutputEntry {
            seq,
            time,
            kind: kind.into(),
            text: text.into(),
            tool: None,
        }
    }

    fn call(seq: u64, time: u64, status: &str) -> OutputEntry {
        OutputEntry {
            tool: Some(ToolCall {
                id: "t1".into(),
                kind: "read".into(),
                status: status.into(),
                target: "src/a.rs".into(),
                lines: None,
            }),
            ..entry(seq, time, "tool_call", &format!("Read [{status}]"))
        }
    }

    /// `SPEC-0363` behaviours 40–42, 45: one row per call, thoughts with their time, the newest
    /// plan of a turn, no standard error and no state lines.
    #[test]
    fn entries_become_rows() {
        let entries = vec![
            entry(1, 100, "prompt", "go"),
            entry(2, 106, "thought", "hmm"),
            call(3, 107, "pending"),
            entry(4, 108, "stderr", "\u{1b}[31mWARN\u{1b}[0m noise"),
            entry(5, 108, "plan", "- [pending] a\n- [pending] b"),
            call(6, 110, "completed"),
            entry(7, 111, "plan", "- [completed] a\n- [pending] b"),
            entry(8, 111, "state", "idle"),
            entry(9, 112, "message", "done"),
        ];
        let got = items(&entries, &[], 200);
        let seqs: Vec<u64> = got.iter().map(|(s, _)| *s).collect();
        assert_eq!(seqs, vec![1, 2, 3, 5, 9]);
        assert_eq!(
            got[1].1,
            Item::Thought {
                text: "hmm".into(),
                secs: 6
            }
        );
        match &got[2].1 {
            Item::Tool { call, secs } => {
                assert_eq!((call.status.as_str(), *secs), ("completed", 3));
                assert_eq!(tool_rows::label(call), "Read src/a.rs");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            got[3].1,
            Item::Plan(vec![(true, "a".into()), (false, "b".into())])
        );
        // A running call counts on.
        let running = items(&entries[..3], &[], 130);
        assert!(matches!(running[2].1, Item::Tool { secs: 23, .. }));
    }

    /// `SPEC-0363` AK-45: the lines of the start are one row, also when another entry came between
    /// them; a refusal at the start and every later line stay lines.
    #[test]
    fn the_start_is_one_row_and_a_refusal_is_not() {
        let entries = vec![
            entry(1, 100, "host", "started `claude`"),
            entry(2, 100, "host", "further prompts are refused: budget"),
            entry(3, 101, "host", "session open"),
            entry(4, 102, "prompt", "go"),
            entry(5, 103, "host", "The mode was not changed"),
        ];
        let got = items(&entries, &[1, 3], 200);
        let start = vec!["started `claude`".to_owned(), "session open".to_owned()];
        assert_eq!(
            got.into_iter().map(|(_, i)| i).collect::<Vec<_>>(),
            [
                Item::Start(start),
                Item::Line("further prompts are refused: budget".into()),
                Item::You("go".into()),
                Item::Line("The mode was not changed".into()),
            ]
        );
    }
}
