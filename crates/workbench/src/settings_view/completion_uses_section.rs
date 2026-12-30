//! Settings › Tools › AI Assistant › Inline completion › Completion uses (`SPEC-0157` v4
//! behaviour 8): where inline completion asks, from the keys the settings already have. "Same as
//! chat" and "OpenAI-compatible API" leave `ai.completion_endpoint` empty; "Other endpoint…" shows
//! the Completion endpoint field, which writes it. Inline completion never uses the Claude plan
//! (`SPEC-0368` behaviour 6): on the plan "Same as chat" is disabled and says so.

use ferris_idea_ai::setup::ChatUses;
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::SettingsView;
use super::chat_uses_section::AiList;
use super::{AI_COMPLETION_ENDPOINT, AI_COMPLETION_USES_ROW, AI_ENDPOINT, AI_OPTION_ROWS};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// Where inline completion asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionUses {
    /// The chat's endpoint or program.
    SameAsChat,
    /// The OpenAI-compatible API of its section, while the chat is on the Claude plan.
    Api,
    /// An endpoint of its own (`ai.completion_endpoint`).
    Other,
}

/// The items of Completion uses, in the order of behaviour 8.
pub const COMPLETION_USES_ITEMS: [CompletionUses; 3] = [
    CompletionUses::SameAsChat,
    CompletionUses::Api,
    CompletionUses::Other,
];

/// The line on the plan (`SPEC-0368` behaviour 6).
pub const NEVER_THE_PLAN: &str =
    "Inline completion never uses your Claude plan. Choose an API to switch it on.";

impl CompletionUses {
    /// The item's name.
    pub fn label(self) -> &'static str {
        match self {
            CompletionUses::SameAsChat => "Same as chat",
            CompletionUses::Api => "OpenAI-compatible API",
            CompletionUses::Other => "Other endpoint…",
        }
    }

    fn id(self) -> &'static str {
        match self {
            CompletionUses::SameAsChat => "same",
            CompletionUses::Api => "api",
            CompletionUses::Other => "other",
        }
    }
}

impl SettingsView {
    /// Where inline completion asks now.
    pub fn completion_uses(&self) -> CompletionUses {
        if self.completion_other || !self.ide.ai.completion_endpoint.trim().is_empty() {
            CompletionUses::Other
        } else if self.chat_uses() == ChatUses::ClaudePlan {
            CompletionUses::Api
        } else {
            CompletionUses::SameAsChat
        }
    }

    /// Why `item` cannot be chosen now, if it cannot.
    pub fn completion_uses_blocked(&self, item: CompletionUses) -> Option<&'static str> {
        let plan = self.chat_uses() == ChatUses::ClaudePlan;
        // With Codex, Gemini or Claude Code behind the chat, completion asks that program.
        let program = !plan
            && !ferris_idea_ai::completion_settings(&self.ide.ai)
                .subscription
                .is_empty();
        match item {
            CompletionUses::SameAsChat if plan => Some(NEVER_THE_PLAN),
            CompletionUses::Api | CompletionUses::Other if program => {
                Some("Inline completion uses the chat's program")
            }
            CompletionUses::Api if !plan => Some("The chat's API is used: Same as chat"),
            _ => None,
        }
    }

    /// Chooses where inline completion asks; a blocked item changes nothing and says why.
    pub fn choose_completion_uses(&mut self, item: CompletionUses, cx: &mut Context<Self>) {
        self.ai_list = None;
        if let Some(reason) = self.completion_uses_blocked(item) {
            self.note = Some(reason.to_owned());
            cx.notify();
            return;
        }
        self.completion_other = item == CompletionUses::Other;
        match item {
            CompletionUses::Other => self.selected = AI_OPTION_ROWS + AI_COMPLETION_ENDPOINT,
            _ => {
                self.ai_fields[AI_COMPLETION_ENDPOINT].update(cx, |f, cx| f.set_text("", cx));
                self.change_ide(|s| s.ai.completion_endpoint.clear(), cx);
                if item == CompletionUses::Api {
                    self.selected = AI_OPTION_ROWS + AI_ENDPOINT;
                }
            }
        }
        cx.notify();
    }

    /// Whether the Completion endpoint field is shown.
    pub(super) fn completion_endpoint_shown(&self) -> bool {
        self.completion_uses() == CompletionUses::Other
    }

    /// The Completion uses row, its list and, on the plan, the line of behaviour 6.
    pub(super) fn completion_uses_row(&self, selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let now = self.completion_uses();
        let open = self.ai_list == Some(AiList::CompletionUses);
        let mut block = div().flex().flex_col().gap_1().child(
            div()
                .id(("settings-ai", AI_COMPLETION_USES_ROW))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .rounded(px(4.))
                .when(selected, |d| d.child(self.row_in_view()))
                .cursor_pointer()
                .relative()
                .semantics(
                    Semantics::new(Role::ComboBox)
                        .name("Completion uses")
                        .value(now.label())
                        .test_id(format!("settings-ai-{AI_COMPLETION_USES_ROW}"))
                        .expanded(open)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(
                    div()
                        .w(px(132.))
                        .flex_none()
                        .text_color(c(p.ui_muted))
                        .child(super::options::row_label(
                            "Completion uses",
                            "Completion uses",
                        )),
                )
                .child(
                    crate::metrics::button("settings-ai-completion-uses-value", now.label(), false)
                        .child(if open { " ▴" } else { " ▾" }),
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.toggle_ai_list(AiList::CompletionUses, cx)
                })),
        );
        if open {
            let mut list = div()
                .flex()
                .flex_col()
                .ml(px(140.))
                .p_1()
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(4.));
            for (i, item) in COMPLETION_USES_ITEMS.into_iter().enumerate() {
                let blocked = self.completion_uses_blocked(item);
                let id = format!("settings-ai-completion-uses-{}", item.id());
                let mut node = Semantics::new(Role::MenuItem)
                    .name(item.label())
                    .test_id(id.clone())
                    .checked(item == now)
                    .enabled(blocked.is_none())
                    .action(AxAction::Click)
                    .effects(&[Effect::None]);
                if let Some(reason) = blocked {
                    node = node.description(reason);
                }
                list = list.child(
                    div()
                        .id(gpui::ElementId::Name(id.into()))
                        .flex()
                        .gap_2()
                        .px_2()
                        .rounded(px(3.))
                        .when(i == self.ai_list_cursor, |d| {
                            d.bg(c(p.tree_selection_inactive))
                        })
                        .when(blocked.is_some(), |d| d.text_color(c(p.ui_dim)))
                        .when(blocked.is_none(), |d| d.cursor_pointer())
                        .relative()
                        .semantics(node)
                        .child(if item == now { "✓" } else { " " })
                        .child(item.label())
                        .when_some(blocked, |d, reason| {
                            d.child(div().text_xs().text_color(c(p.ui_muted)).child(reason))
                        })
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.choose_completion_uses(item, cx);
                        })),
                );
            }
            block = block.child(list);
        }
        if self.chat_uses() == ChatUses::ClaudePlan {
            block = block.child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(NEVER_THE_PLAN)
                            .test_id("settings-ai-completion-uses-note"),
                    )
                    .child(NEVER_THE_PLAN),
            );
        }
        self.measured_when_open(block, open).into_any_element()
    }
}
