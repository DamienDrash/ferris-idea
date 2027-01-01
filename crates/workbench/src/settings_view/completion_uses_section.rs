//! Settings › Tools › AI Assistant › Inline completion › Completion uses (`SPEC-0157` v4
//! behaviour 8): where inline completion asks, from the keys the settings already have. "Same as
//! chat" and "OpenAI-compatible API" leave `ai.completion_endpoint` empty; "Other endpoint…" shows
//! the Completion endpoint field, which writes it. Inline completion never uses the Claude plan
//! (`SPEC-0368` behaviour 6): on the plan "Same as chat" is disabled and says so.

use ferris_idea_ai::setup::ChatUses;
use ferris_idea_i18n::{protected, t};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::SettingsView;
use super::chat_uses_section::AiList;
use super::{AI_COMPLETION_ENDPOINT, AI_COMPLETION_USES_ROW, AI_ENDPOINT, AI_OPTION_ROWS};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::Page;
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

impl CompletionUses {
    /// The item's name in the language of the interface.
    pub fn label(self) -> String {
        match self {
            CompletionUses::SameAsChat => t!("settings-uses-same"),
            CompletionUses::Api => t!("settings-part-open-ai-compatible-api"),
            CompletionUses::Other => t!("settings-uses-other"),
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
    pub fn completion_uses_blocked(&self, item: CompletionUses) -> Option<String> {
        let plan = self.chat_uses() == ChatUses::ClaudePlan;
        // With Codex, Gemini or Claude Code behind the chat, completion asks that program.
        let program = !plan
            && !ferris_idea_ai::completion_settings(&self.ide.ai)
                .subscription
                .is_empty();
        match item {
            CompletionUses::SameAsChat if plan => {
                Some(protected!("settings-never-the-plan").to_string())
            }
            CompletionUses::Api | CompletionUses::Other if program => {
                Some(t!("settings-uses-program"))
            }
            CompletionUses::Api if !plan => Some(t!("settings-uses-chat-api")),
            _ => None,
        }
    }

    /// Chooses where inline completion asks; a blocked item changes nothing and says why.
    pub fn choose_completion_uses(&mut self, item: CompletionUses, cx: &mut Context<Self>) {
        self.ai_list = None;
        if let Some(reason) = self.completion_uses_blocked(item) {
            self.note = Some(reason);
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
        let uses = crate::settings_rows::label_at(Page::Ai, AI_COMPLETION_USES_ROW);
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
                        .name(uses.clone())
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
                            "Completion uses", // not-shown: its test id
                            &uses,
                            uses.clone(),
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
                if let Some(reason) = blocked.clone() {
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
                            .name(protected!("settings-never-the-plan"))
                            .test_id("settings-ai-completion-uses-note"),
                    )
                    .child(protected!("settings-never-the-plan").to_string()),
            );
        }
        self.measured_when_open(block, open).into_any_element()
    }
}
