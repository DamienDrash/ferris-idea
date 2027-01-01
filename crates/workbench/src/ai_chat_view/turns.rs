//! Turn cards of the AI Chat window (`SPEC-0363` behaviours 46–48): a turn that changed files
//! ends with a card "Turn 3 done · 10:52 · 2 files changed" listing each file with its kind and
//! `+added −removed`. The list comes from the host's comparison of the workspace at the turn's
//! start and end, so files a command of the agent changed are listed too, marked "changed by a
//! command". A file row opens its diff, **Review changes ⌘D** all files of the turn, in the IDE's
//! diff viewer, read-only with the banner "Changed by <name> in turn N". Every kept turn has its
//! card; the newest not undone one has Undo turn.

use ferris_idea_core::agent_turns::{ChangeKind, TurnChanges};
use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{AiChatEvent, AiChatView, button_semantics};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The words of a file's change kind.
pub fn kind_words(kind: ChangeKind) -> String {
    match kind {
        ChangeKind::Created => t!("ai-chat-turn-added"),
        ChangeKind::Modified => t!("ai-chat-turn-modified"),
        ChangeKind::Deleted => t!("ai-chat-turn-deleted"),
    }
}

impl AiChatView {
    /// The shown hosted agent's kept turns, oldest first.
    fn kept_turns(&self) -> Vec<TurnChanges> {
        self.sessions_registry
            .host()
            .changes(&self.shown)
            .unwrap_or_default()
    }

    /// Opens turn `turn` of the shown session in the diff viewer: file `path`, or all its files
    /// (behaviours 46, 48).
    pub(super) fn review_turn(&self, turn: u64, path: Option<String>, cx: &mut Context<Self>) {
        let name = self
            .shown_entry()
            .map_or_else(|| self.shown.clone(), |s| s.name.clone());
        cx.emit(AiChatEvent::ReviewTurn {
            id: self.shown.clone(),
            name,
            turn,
            path,
        });
    }

    /// ⌘D: the newest kept turn that changed files, in the diff viewer. Whether there was one.
    pub(super) fn review_newest_turn(&self, cx: &mut Context<Self>) -> bool {
        let newest = self
            .kept_turns()
            .into_iter()
            .rev()
            .find(|t| !t.files.is_empty());
        match newest {
            Some(t) => {
                self.review_turn(t.turn, None, cx);
                true
            }
            None => false,
        }
    }

    /// The card of turn `turn`, ended at `time`, or nothing when it changed no file or is no
    /// longer kept.
    pub(super) fn turn_card(
        &self,
        turn: u64,
        time: u64,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let kept = self.kept_turns();
        let t = kept
            .iter()
            .find(|t| t.turn == turn && !t.files.is_empty())?;
        let undoable = kept.iter().rev().find(|t| !t.undone).map(|t| t.turn) == Some(turn);
        let p = Palette::current();
        let local = (time as i64 + self.say().offset).rem_euclid(86_400);
        let at = format!("{:02}:{:02}", local / 3600, (local % 3600) / 60);
        let n = t.files.len();
        let heading = if t.undone {
            t!("ai-chat-turn-undone", turn = turn, n = n)
        } else {
            t!("ai-chat-turn-done", turn = turn, time = at, n = n)
        };
        let review = format!("ai-turn-{turn}-review");
        let undo = format!("ai-turn-{turn}-undo");
        let rows = t.files.iter().enumerate().map(|(i, f)| {
            let counts = if f.binary {
                "binary".to_owned()
            } else {
                format!("+{} −{}", f.added, f.removed)
            };
            let mut words = format!("{} · {} {counts}", f.path, kind_words(f.kind));
            if f.by_command {
                words.push_str(&format!(" · {}", t!("ai-chat-turn-by-command")));
            }
            let id = format!("ai-turn-{turn}-file-{i}");
            let path = f.path.clone();
            div()
                .id(gpui::SharedString::from(id.clone()))
                .flex()
                .gap_2()
                .text_xs()
                .cursor_pointer()
                .hover(|s| s.bg(c(p.tree_hover)))
                .relative()
                .semantics(
                    Semantics::new(Role::ListItem)
                        .name(words)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(div().flex_1().min_w_0().truncate().child(f.path.clone()))
                .when(f.by_command, |d| {
                    d.child(
                        div()
                            .text_color(c(p.ui_dim))
                            .child(t!("ai-chat-turn-by-command")),
                    )
                })
                .child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(format!("{} {counts}", kind_words(f.kind))),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.review_turn(turn, Some(path.clone()), cx)
                }))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .rounded(px(6.))
                .border_1()
                .border_color(c(p.separator))
                .relative()
                .semantics(
                    Semantics::new(Role::Group)
                        .name(heading.clone())
                        .test_id(format!("ai-turn-{turn}")),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(heading),
                )
                .children(rows)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            super::small_button(
                                gpui::SharedString::from(review.clone()),
                                format!("{} ⌘D", t!("ai-chat-turn-review")),
                            )
                            .relative()
                            .semantics(button_semantics(
                                &t!("ai-chat-turn-review"),
                                review,
                                Effect::None,
                            ))
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.review_turn(turn, None, cx)
                                },
                            )),
                        )
                        .when(undoable, |d| {
                            let label = t!("ai-chat-turn-undo", turn = turn);
                            d.child(
                                super::small_button(
                                    gpui::SharedString::from(undo.clone()),
                                    label.clone(),
                                )
                                .relative()
                                .semantics(button_semantics(&label, undo, Effect::Write))
                                .on_click(cx.listener(
                                    move |this, _: &gpui::ClickEvent, _, cx| {
                                        if let Some(a) = this.agents.clone() {
                                            a.update(cx, |a, cx| a.undo(turn, cx));
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
                .into_any_element(),
        )
    }
}
