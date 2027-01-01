//! Settings › Tools › AI Assistant › Chat uses (`SPEC-0160` v4 behaviour 1): one combo box for
//! what the chat uses, replacing the Provider cycle and the Sign in row. A click opens the list;
//! nothing changes until an item is chosen. Codex and Gemini CLI show their sign-in on one line
//! under it; Claude's sign-in stays in the Claude section (`SPEC-0368` behaviour 3). Below it,
//! while the chat uses an OpenAI-compatible API, **Service** chooses its template (`SPEC-0143` v2
//! behaviour 1).

use ferris_idea_ai::setup::ChatUses;
use ferris_idea_ai::subscription::{Cli, Login};
use ferris_idea_core::ClaudeBackend;
use ferris_idea_i18n::{protected, t};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::ai_buttons::{AGENTS_ROW, AiButton};
use super::ai_sessions_section::{NEEDS_ME_ROW, SILENCE_ROW};
use super::completion_uses_section::{COMPLETION_USES_ITEMS, CompletionUses};
use super::{
    AI_COMPLETION_ENDPOINT, AI_COMPLETION_MODEL, AI_COMPLETION_USES_ROW, AI_ENDPOINT, AI_KEY,
    AI_MODEL, AI_OPTION_ROWS, AI_SERVICE_ROW, SettingsView,
};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::Page;
use crate::workbench_view::c;

/// The items of Chat uses, in the order of behaviour 1.
pub const CHAT_USES_ITEMS: [ChatUses; 5] = [
    ChatUses::ClaudePlan,
    ChatUses::ClaudeApiKey,
    ChatUses::Codex,
    ChatUses::Gemini,
    ChatUses::Endpoint,
];

/// The services of the OpenAI-compatible API: the templates without Anthropic, which is
/// "Claude — Anthropic API key" in Chat uses, then Other URL.
// not-shown: names compared; `service_shown` words them
pub const SERVICES: [&str; 4] = ["OpenAI", "Google", "Local (Ollama)", OTHER_URL];
const OTHER_URL: &str = "Other URL"; // not-shown: a name compared

/// A name of [`SettingsView::service`] in the language of the interface.
fn service_shown(name: &str) -> String {
    match name {
        // not-shown: names compared
        "Local (Ollama)" => t!("settings-service-local"),
        OTHER_URL => t!("settings-service-other"),
        // not-shown: names compared
        "Not set up" => t!("settings-uses-nothing"),
        name => name.to_owned(),
    }
}

/// Which list of the AI page is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiList {
    /// Chat uses.
    ChatUses,
    /// Service of the OpenAI-compatible API.
    Service,
    /// Completion uses (`SPEC-0157` v4 behaviour 8).
    CompletionUses,
}

/// In English; `settings-uses-switch-first` is drawn. Why "Claude — your plan" cannot be chosen while Claude connects with the API key.
// not-shown: `settings-uses-switch-first` is drawn
pub const SWITCH_CLAUDE_FIRST: &str = "Switch Claude to your plan first";

/// The item's name in the list: "OpenAI-compatible API…" opens its own section.
fn item_label(item: ChatUses) -> String {
    match item {
        ChatUses::Endpoint => t!("settings-uses-api-open"),
        other => uses_shown(other),
    }
}

/// What the chat uses (`ChatUses::label`) in the language of the interface.
fn uses_shown(uses: ChatUses) -> String {
    match uses {
        ChatUses::ClaudePlan => t!("settings-uses-claude-plan"),
        ChatUses::ClaudeApiKey => protected!("settings-uses-claude-key").into(),
        ChatUses::Codex => t!("settings-uses-codex"),
        ChatUses::Gemini => t!("settings-uses-gemini"),
        ChatUses::Endpoint => t!("settings-part-open-ai-compatible-api"),
        ChatUses::NotSetUp => t!("settings-uses-nothing"),
    }
}

impl SettingsView {
    /// What the chat uses now; an OpenAI-compatible API chosen with its endpoint still empty
    /// reads as that, not as "Not set up".
    pub fn chat_uses(&self) -> ChatUses {
        match ChatUses::of(&self.ide.ai) {
            ChatUses::NotSetUp if self.chat_uses_endpoint => ChatUses::Endpoint,
            other => other,
        }
    }

    /// Why `item` cannot be chosen now, if it cannot.
    pub fn chat_uses_blocked(&self, item: ChatUses) -> Option<&'static str> {
        (item == ChatUses::ClaudePlan && self.ide.ai.claude_backend() != ClaudeBackend::Plan)
            .then_some(SWITCH_CLAUDE_FIRST)
    }

    /// Opens `list`, or closes it when it is open.
    pub fn toggle_ai_list(&mut self, list: AiList, cx: &mut Context<Self>) {
        let (row, at) = match list {
            AiList::ChatUses => (
                1,
                CHAT_USES_ITEMS.iter().position(|i| *i == self.chat_uses()),
            ),
            AiList::Service => {
                let now = self.service(cx);
                (AI_SERVICE_ROW, SERVICES.iter().position(|s| *s == now))
            }
            AiList::CompletionUses => (
                AI_COMPLETION_USES_ROW,
                COMPLETION_USES_ITEMS
                    .iter()
                    .position(|i| *i == self.completion_uses()),
            ),
        };
        self.selected = row;
        self.ai_list = (self.ai_list != Some(list)).then_some(list);
        self.ai_list_cursor = at.unwrap_or(0);
        cx.notify();
    }

    /// Moves the open list's cursor by `step`, stopping at the ends.
    pub(super) fn step_ai_list(&mut self, step: isize, cx: &mut Context<Self>) {
        let len = match self.ai_list {
            Some(AiList::ChatUses) => CHAT_USES_ITEMS.len(),
            Some(AiList::Service) => SERVICES.len(),
            Some(AiList::CompletionUses) => COMPLETION_USES_ITEMS.len(),
            None => return,
        };
        self.ai_list_cursor =
            (self.ai_list_cursor as isize + step).clamp(0, len as isize - 1) as usize;
        cx.notify();
    }

    /// Chooses the item under the open list's cursor.
    pub(super) fn choose_at_ai_list_cursor(&mut self, cx: &mut Context<Self>) {
        match self.ai_list {
            Some(AiList::ChatUses) => {
                if let Some(item) = CHAT_USES_ITEMS.get(self.ai_list_cursor).copied() {
                    if item == ChatUses::ClaudeApiKey && self.not_the_persons_key() {
                        return;
                    }
                    self.choose_chat_uses(item, cx);
                }
            }
            Some(AiList::Service) => {
                if let Some(name) = SERVICES.get(self.ai_list_cursor).copied() {
                    self.choose_service(name, cx);
                }
            }
            Some(AiList::CompletionUses) => {
                if let Some(item) = COMPLETION_USES_ITEMS.get(self.ai_list_cursor).copied() {
                    self.choose_completion_uses(item, cx);
                }
            }
            None => {}
        }
    }

    /// The row of an open list, measured each frame so the page can roll it into view.
    pub(super) fn measured_when_open(&self, block: gpui::Div, open: bool) -> gpui::Div {
        if !open {
            return block;
        }
        let store = self.ai_list_bounds.clone();
        block.relative().child(
            gpui::canvas(move |b, _, _| store.set(Some(b)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
    }

    /// Rolls the page so an open list is in view: its bottom when it ends below the page area,
    /// never past its top (`SPEC-0160` v4 behaviour 1).
    pub(super) fn reveal_ai_list(&mut self, cx: &mut Context<Self>) {
        let Some(list) = self.ai_list_bounds.take() else {
            return;
        };
        if self.ai_list.is_none() {
            return;
        }
        let view = self.page_scroll.bounds();
        let below = list.bottom() - view.bottom();
        let room = list.top() - view.top();
        let by = if below < room { below } else { room };
        if by > gpui::px(1.) {
            let mut offset = self.page_scroll.offset();
            offset.y -= by;
            self.page_scroll.set_offset(offset);
            cx.notify();
        }
    }

    /// Whether the section OpenAI-compatible API is shown: while the chat asks an API (the
    /// Anthropic one included) or inline completion asks the API of that section.
    pub fn api_fields_shown(&self) -> bool {
        matches!(
            self.chat_uses(),
            ChatUses::Endpoint | ChatUses::ClaudeApiKey
        ) || self.completion_uses() == CompletionUses::Api
    }

    /// Whether Service, of the OpenAI-compatible API, is shown.
    pub fn api_section_shown(&self) -> bool {
        self.chat_uses() == ChatUses::Endpoint
    }

    /// The row ↑ or ↓ selects from the selected one, in the order the sections draw them
    /// (`SPEC-0138` v9 behaviour 1); Service is skipped while hidden.
    pub(super) fn next_ai_row(&self, step: isize, n: usize) -> usize {
        let order = self.ai_row_order(n);
        let at = order.iter().position(|r| *r == self.selected).unwrap_or(0) as isize;
        order[(at + step).clamp(0, order.len() as isize - 1) as usize]
    }

    /// The rows of the AI page that are drawn, in their order.
    pub(super) fn ai_row_order(&self, n: usize) -> Vec<usize> {
        let field = |i: usize| AI_OPTION_ROWS + i;
        let mut order: Vec<usize> = vec![0, 7, 1, field(AI_MODEL)];
        if self.api_section_shown() {
            order.push(AI_SERVICE_ROW);
        }
        if self.api_fields_shown() {
            order.extend([field(AI_ENDPOINT), field(AI_KEY)]);
        }
        order.extend([2, 8, AI_COMPLETION_USES_ROW, field(AI_COMPLETION_MODEL)]);
        if self.completion_endpoint_shown() {
            order.push(field(AI_COMPLETION_ENDPOINT));
        }
        // Only with a project: the Welcome window has none of its buttons.
        if self.root.is_some() {
            order.push(AGENTS_ROW);
        }
        order.extend(NEEDS_ME_ROW..=SILENCE_ROW);
        order.push(5);
        order.retain(|r| *r < n);
        order
    }

    /// The service the Endpoint field names: a template, Other URL, or "Not set up" when empty.
    pub fn service(&self, cx: &gpui::App) -> &'static str {
        let endpoint = self.ai_fields[AI_ENDPOINT].read(cx).state.buffer.text();
        match ferris_idea_ai::provider_of(&endpoint) {
            Some(name) if name != "Anthropic" => name,
            _ if endpoint.trim().is_empty() => "Not set up", // not-shown: a name compared
            _ => OTHER_URL,
        }
    }

    /// Chooses a service (`SPEC-0143` v2 behaviour 1): a template fills the Endpoint field,
    /// Other URL empties a template's endpoint for the person's own; model and key stay, and
    /// nothing is applied or sent until Enter in a field.
    pub fn choose_service(&mut self, name: &str, cx: &mut Context<Self>) {
        self.ai_list = None;
        self.chat_uses_endpoint = true;
        if let Some((name, url)) = ferris_idea_ai::PROVIDERS
            .iter()
            .copied()
            .find(|(n, _)| *n == name)
        {
            self.ai_fields[AI_ENDPOINT].update(cx, |f, cx| f.set_text(url, cx));
            self.note = Some(t!(
                "settings-service-filled",
                name = service_shown(name),
                url = url
            ));
        } else {
            if self.service(cx) != OTHER_URL {
                self.ai_fields[AI_ENDPOINT].update(cx, |f, cx| f.set_text("", cx));
            }
            self.selected = AI_OPTION_ROWS + AI_ENDPOINT;
            self.note = Some(t!("settings-service-enter"));
        }
        cx.notify();
    }

    /// Chooses what the chat uses and writes exactly the keys of `SPEC-0160` v4 behaviour 1;
    /// a blocked item changes nothing and says why.
    pub fn choose_chat_uses(&mut self, item: ChatUses, cx: &mut Context<Self>) {
        self.ai_list = None;
        if self.chat_uses_blocked(item).is_some() {
            self.note = Some(t!("settings-uses-switch-where"));
            cx.notify();
            return;
        }
        self.chat_uses_endpoint = false;
        match item {
            ChatUses::ClaudePlan => self.change_ide(|s| s.ai.subscription = "claude".into(), cx),
            ChatUses::ClaudeApiKey => {
                let url = ferris_idea_ai::PROVIDERS
                    .iter()
                    .find(|(n, _)| *n == "Anthropic") // not-shown: a name compared
                    .map(|(_, u)| *u)
                    .unwrap_or_default();
                // Model and key already stored stay (they belong to the endpoint).
                self.change_ide(
                    |s| {
                        s.ai.subscription = "claude".into();
                        s.ai.claude_backend = Some(ClaudeBackend::ApiKey);
                        s.ai.endpoint = url.to_owned();
                    },
                    cx,
                );
                self.ai_fields[AI_ENDPOINT].update(cx, |f, cx| f.set_text(url, cx));
            }
            ChatUses::Codex | ChatUses::Gemini => {
                let cli = if item == ChatUses::Codex {
                    Cli::Codex
                } else {
                    Cli::Gemini
                };
                self.change_ide(|s| s.ai.subscription = cli.id().to_owned(), cx);
            }
            ChatUses::Endpoint | ChatUses::NotSetUp => {
                // The Anthropic template is "Claude — Anthropic API key": an API of your choice
                // starts from an empty endpoint.
                let provider = ferris_idea_ai::provider_of(&self.ide.ai.endpoint);
                let anthropic = provider == Some("Anthropic"); // not-shown: a name compared
                self.change_ide(
                    |s| {
                        s.ai.subscription.clear();
                        if anthropic {
                            s.ai.endpoint.clear();
                        }
                    },
                    cx,
                );
                if anthropic {
                    self.ai_fields[AI_ENDPOINT].update(cx, |f, cx| f.set_text("", cx));
                }
                self.chat_uses_endpoint = item == ChatUses::Endpoint;
                self.selected = AI_SERVICE_ROW;
            }
        }
        self.clear_note();
        self.check_login(cx);
        cx.notify();
    }

    /// Row 1: Chat uses, its list while open, and the line under it.
    pub(super) fn chat_uses_row(&self, selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let now = self.chat_uses();
        let open = self.ai_list == Some(AiList::ChatUses);
        let mut block = div().flex().flex_col().gap_1().child(
            div()
                .id(("settings-ai", 1usize))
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
                        .name(crate::settings_rows::label_at(Page::Ai, 1))
                        .value(uses_shown(now))
                        .test_id("settings-ai-1")
                        .expanded(open)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(
                    div()
                        .w(px(80.))
                        .text_color(c(p.ui_muted))
                        .child(super::setting_label("ai.subscription", "", p)),
                )
                .child(
                    crate::metrics::button("settings-ai-chat-uses-value", uses_shown(now), false)
                        .child(if open { " ▴" } else { " ▾" }),
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.toggle_ai_list(AiList::ChatUses, cx)
                })),
        );
        if open {
            let mut list = div()
                .flex()
                .flex_col()
                .ml(px(88.))
                .p_1()
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(4.));
            for (i, item) in CHAT_USES_ITEMS.into_iter().enumerate() {
                let id = format!("settings-ai-chat-uses-{}", item.id());
                let blocked = self.chat_uses_blocked(item);
                let mut node = Semantics::new(Role::MenuItem)
                    .name(item_label(item))
                    .test_id(id.clone())
                    .checked(item == now)
                    .announced(i == self.ai_list_cursor)
                    .enabled(blocked.is_none())
                    .action(AxAction::Click)
                    // The Anthropic API key item switches how Claude connects: the person's call.
                    .effects(&[if item == ChatUses::ClaudeApiKey {
                        Effect::Trust
                    } else {
                        Effect::None
                    }]);
                if let Some(reason) = blocked {
                    node = node.description(reason);
                }
                list = list.child(
                    div()
                        .id(gpui::ElementId::Name(id.clone().into()))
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
                        .child(item_label(item))
                        .when(blocked.is_some(), |d| {
                            let why = t!("settings-uses-switch-first");
                            d.child(div().text_xs().text_color(c(p.ui_muted)).child(why))
                        })
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.choose_chat_uses(item, cx);
                        })),
                );
            }
            block = block.child(list);
        }
        // "Claude — your plan" waits for Connect with: a link to the Claude section.
        if self.chat_uses_blocked(ChatUses::ClaudePlan).is_some() && open {
            block = block.child(
                div()
                    .id("settings-ai-chat-uses-claude-link")
                    .ml(px(88.))
                    .text_xs()
                    .text_color(c(p.accent))
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Link)
                            .name(t!("settings-uses-switch-link"))
                            .test_id("settings-ai-chat-uses-claude-link")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(t!("settings-uses-switch-link"))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.ai_list = None;
                        this.selected = 7;
                        this.row_chosen = true;
                        cx.notify();
                    })),
            );
        }
        let dim = |id: &'static str, text: String| {
            div()
                .ml(px(88.))
                .text_xs()
                .text_color(c(p.ui_muted))
                .relative()
                .semantics(Semantics::new(Role::Label).name(text.clone()).test_id(id))
                .child(text)
        };
        // Codex and Gemini CLI sign in on one line under Chat uses.
        if let Some(cli) = Cli::from_id(&self.ide.ai.subscription).filter(|c| *c != Cli::Claude) {
            let text = match self.ai_login {
                None => t!("settings-login-checking"),
                Some(Login::SignedIn) => t!("settings-login-in"),
                Some(Login::SignedOut) => t!("settings-login-out"),
                Some(Login::Unknown) => t!("settings-login-unknown"),
                Some(Login::NotInstalled) => {
                    t!(
                        "settings-login-missing",
                        program = cli.program(),
                        hint = cli.install_hint()
                    )
                }
            };
            block = block.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(dim("settings-ai-chat-sign-in-state", text))
                    .when(self.chat_sign_in_offered(), |d| {
                        d.child(self.ai_button(AiButton::ChatSignIn, cx))
                    }),
            );
        }
        if matches!(
            now,
            ChatUses::ClaudePlan | ChatUses::Codex | ChatUses::Gemini
        ) {
            block = block.child(dim(
                "settings-ai-chat-uses-note",
                t!("settings-uses-fields-unused"),
            ));
        }
        self.measured_when_open(block, open).into_any_element()
    }

    /// Row 3 while the chat uses an OpenAI-compatible API: Service and its list.
    pub(super) fn service_row(&self, selected: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.api_section_shown() {
            return None;
        }
        let p = Palette::current();
        let now = self.service(cx);
        let open = self.ai_list == Some(AiList::Service);
        let service = crate::settings_rows::label_at(Page::Ai, AI_SERVICE_ROW);
        let mut block = div().flex().flex_col().gap_1().child(
            div()
                .id(("settings-ai", AI_SERVICE_ROW))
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
                        .name(service.clone())
                        .value(service_shown(now))
                        .test_id("settings-ai-3")
                        .expanded(open)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(div().w(px(80.)).text_color(c(p.ui_muted)).child(
                    // not-shown: its test id
                    super::options::row_label("Service", &service, service.clone()),
                ))
                .child(
                    crate::metrics::button("settings-ai-service-value", service_shown(now), false)
                        .child(if open { " ▴" } else { " ▾" }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(t!("settings-part-open-ai-compatible-api")),
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.toggle_ai_list(AiList::Service, cx)
                })),
        );
        if open {
            let mut list = div()
                .flex()
                .flex_col()
                .ml(px(88.))
                .p_1()
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(4.));
            for (i, name) in SERVICES.into_iter().enumerate() {
                let id = format!("settings-ai-service-{i}");
                list = list.child(
                    div()
                        .id(gpui::ElementId::Name(id.clone().into()))
                        .flex()
                        .gap_2()
                        .px_2()
                        .rounded(px(3.))
                        .cursor_pointer()
                        .when(i == self.ai_list_cursor, |d| {
                            d.bg(c(p.tree_selection_inactive))
                        })
                        .relative()
                        .semantics(
                            Semantics::new(Role::MenuItem)
                                .name(service_shown(name))
                                .test_id(id)
                                .checked(name == now)
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .child(if name == now { "✓" } else { " " })
                        .child(service_shown(name))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.choose_service(name, cx);
                        })),
                );
            }
            block = block.child(list);
        }
        Some(self.measured_when_open(block, open).into_any_element())
    }
}
