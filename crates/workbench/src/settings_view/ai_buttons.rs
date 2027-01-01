//! The buttons of the AI Assistant page that start something: Sign in, Install, Connect, Details and
//! the others of the Claude block, Sign in under Chat uses, Find Agents and Edit Agent Configuration
//! (`SPEC-0388` behaviours 68 and 69, `SPEC-0138` v12 behaviour 1a). Each belongs to a row of the
//! page: ← and → go over the row's buttons, Enter and Space press the one with the keys. One list
//! says which buttons a row has now, for the mouse and for the keys. Their words are protected: some
//! of them are answers only the person gives.

use ferris_idea_ai::{claude_plan, setup::NextStep, subscription};
use ferris_idea_core::{ClaudeBackend, private_fs};
use ferris_idea_i18n::{Protected, protected};
use gpui::{Context, Div, SharedString, Stateful, Window, prelude::*, px};

use super::ai_sessions_section::SILENCE_ROW;
use super::{SettingsEvent, SettingsView, key_zones};
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::Page;

/// The row of Find Agents and Edit Agent Configuration, drawn before Sessions and agents.
pub(crate) const AGENTS_ROW: usize = SILENCE_ROW + 1;
const CHAT_ROW: usize = 1;
const CLAUDE_ROW: usize = 7;

/// A button of a row of the AI page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AiButton {
    /// Codex or Gemini CLI, under Chat uses.
    ChatSignIn,
    Install,
    Update,
    SignIn,
    SignInWithPlan,
    Connect,
    Check,
    ReplaceToken,
    RemoveToken,
    Details,
    SignOut,
    /// Types the command of an install way into a terminal.
    Way(usize),
    /// Connect… on the Claude Agent's line under Agents.
    AgentConnect,
    AgentReplaceToken,
    FindAgents,
    EditConfig,
    /// Writes the missing `agent-host.toml`, once Edit Agent Configuration said that it is missing.
    CreateConfig,
}

impl AiButton {
    fn row(self) -> usize {
        match self {
            AiButton::ChatSignIn => CHAT_ROW,
            AiButton::AgentConnect
            | AiButton::AgentReplaceToken
            | AiButton::FindAgents
            | AiButton::EditConfig
            | AiButton::CreateConfig => AGENTS_ROW,
            _ => CLAUDE_ROW,
        }
    }

    fn label(self) -> Protected {
        match self {
            AiButton::ChatSignIn | AiButton::SignIn => protected!("rights-ai-sign-in"),
            AiButton::SignInWithPlan => protected!("rights-ai-sign-in-plan"),
            AiButton::Install => protected!("rights-ai-install"),
            AiButton::Update => protected!("rights-ai-update"),
            AiButton::Connect | AiButton::AgentConnect => protected!("rights-ai-connect"),
            AiButton::Check => protected!("rights-ai-check"),
            AiButton::ReplaceToken | AiButton::AgentReplaceToken => {
                protected!("rights-ai-replace-token")
            }
            AiButton::RemoveToken => protected!("rights-ai-remove-token"),
            AiButton::Details => protected!("rights-ai-details"),
            AiButton::SignOut => protected!("rights-ai-sign-out"),
            AiButton::Way(_) => protected!("rights-ai-open-terminal"),
            AiButton::FindAgents => protected!("rights-ai-find-agents"),
            AiButton::EditConfig => protected!("rights-ai-edit-config"),
            AiButton::CreateConfig => protected!("rights-ai-create-config"),
        }
    }

    fn test_id(self) -> SharedString {
        match self {
            AiButton::ChatSignIn => "settings-ai-chat-sign-in",
            AiButton::Install => "settings-ai-claude-install",
            AiButton::Update => "settings-ai-claude-update",
            AiButton::SignIn | AiButton::SignInWithPlan => "settings-ai-claude-sign-in",
            AiButton::Connect => "settings-ai-claude-connect",
            AiButton::Check => "settings-ai-claude-check",
            AiButton::ReplaceToken => "settings-ai-claude-replace-token",
            AiButton::RemoveToken => "settings-ai-claude-remove-token",
            AiButton::Details => "settings-ai-claude-details",
            AiButton::SignOut => "settings-ai-claude-sign-out",
            AiButton::Way(i) => return format!("settings-ai-claude-install-{i}").into(),
            AiButton::AgentConnect | AiButton::AgentReplaceToken => {
                "settings-ai-agents-claude-connect"
            }
            AiButton::FindAgents => "settings-ai-agents-find",
            AiButton::EditConfig => "settings-ai-agents-edit-config",
            AiButton::CreateConfig => "settings-ai-agents-create-config",
        }
        .into()
    }

    /// What it does for the UI driver, and why it is the person's own, if it is.
    fn effect(self) -> (Effect, Option<Reserved>) {
        match self {
            // The program's own sign-in, by the person's click.
            AiButton::ChatSignIn
            | AiButton::SignIn
            | AiButton::SignInWithPlan
            | AiButton::SignOut => (Effect::Trust, None),
            // Only the person removes the Claude Agent's token.
            AiButton::RemoveToken => (Effect::Trust, Some(Reserved::Decision)),
            // The file says which agents may start and with which rights.
            AiButton::CreateConfig => (Effect::Trust, Some(Reserved::Settings)),
            _ => (Effect::None, None),
        }
    }
}

impl SettingsView {
    /// The buttons of the Claude block, in the order drawn.
    pub(super) fn claude_buttons(&self, cx: &gpui::App) -> Vec<AiButton> {
        let (state, needed, assigned) = self.claude_state_with(cx);
        let next = state.next.map(|n| match n {
            NextStep::Install => AiButton::Install,
            NextStep::Update => AiButton::Update,
            NextStep::SignIn => AiButton::SignIn,
            NextStep::SignInWithPlan => AiButton::SignInWithPlan,
            NextStep::Connect => AiButton::Connect,
            // The same button as with a token assigned.
            NextStep::ReplaceToken => AiButton::ReplaceToken,
            NextStep::CheckAgain => AiButton::Check,
        });
        let mut all = Vec::from_iter(next);
        // With a token assigned: Replace Token… and Remove Token.
        if self.claude_backend() == ClaudeBackend::Plan && needed && assigned {
            if !all.contains(&AiButton::ReplaceToken) {
                all.push(AiButton::ReplaceToken);
            }
            all.push(AiButton::RemoveToken);
        }
        all.push(AiButton::Details);
        if self.claude_details {
            let status = claude_plan::latest(&self.ide.ai.claude_program);
            if status.is_some_and(|s| s.check.reason().is_none()) {
                all.push(AiButton::SignOut);
            }
            if !all.contains(&AiButton::Check) {
                all.push(AiButton::Check);
            }
        }
        if self.claude_installing {
            all.extend((0..claude_plan::install_ways().len()).map(AiButton::Way));
        }
        all
    }

    /// The buttons under Agents: the Claude Agent's Connect… first, then the actions.
    pub(super) fn agents_buttons(&self, cx: &gpui::App) -> Vec<AiButton> {
        let mut all = Vec::new();
        let state = self.claude_state(cx);
        match state.next.filter(|_| state.agent.is_some()) {
            Some(NextStep::Connect) => all.push(AiButton::AgentConnect),
            Some(NextStep::ReplaceToken) => all.push(AiButton::AgentReplaceToken),
            _ => {}
        }
        // Without a project (the Welcome screen) there is no AI Chat window and no editor.
        if self.root.is_some() {
            all.push(AiButton::FindAgents);
            if self.agent_config_file().is_some() {
                all.push(AiButton::EditConfig);
            }
            if self.agent_config_missing {
                all.push(AiButton::CreateConfig);
            }
        }
        all
    }

    /// Whether Codex or Gemini CLI, chosen under Chat uses, offers its sign-in.
    pub(super) fn chat_sign_in_offered(&self) -> bool {
        use subscription::{Cli, Login};
        Cli::from_id(&self.ide.ai.subscription).is_some_and(|c| c != Cli::Claude)
            && matches!(self.ai_login, Some(Login::SignedOut | Login::Unknown))
    }

    /// The buttons of row `row`; none while the row asks or its list is open.
    fn buttons_of(&self, row: usize, cx: &gpui::App) -> Vec<AiButton> {
        match row {
            _ if self.page != Page::Ai || self.covered() || self.ai_list.is_some() => Vec::new(),
            CHAT_ROW if self.chat_sign_in_offered() => vec![AiButton::ChatSignIn],
            CLAUDE_ROW if !self.claude_confirming => self.claude_buttons(cx),
            AGENTS_ROW => self.agents_buttons(cx),
            _ => Vec::new(),
        }
    }

    /// Before the page is drawn: the buttons of the selected row, which may have become others.
    pub(super) fn follow_ai_buttons(&mut self, cx: &gpui::App) {
        self.ai_buttons = self.buttons_of(self.selected, cx);
        if self.page == Page::Ai {
            self.row_cell = self.row_cell.min(self.ai_buttons.len());
        }
    }

    /// The button of the selected row that has the keys; `None` while the row itself has them.
    /// The row of the agents' actions is its buttons, so one of them always has.
    pub(super) fn focused_ai_button(&self) -> Option<AiButton> {
        if self.page != Page::Ai {
            return None;
        }
        let first = usize::from(self.selected == AGENTS_ROW);
        let at = self.row_cell.max(first).checked_sub(1)?;
        self.ai_buttons.get(at).copied()
    }

    /// ← and → go over the row and its buttons, Enter and Space press the button with the keys.
    /// Whether it was such a key.
    pub(super) fn ai_button_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.follow_ai_buttons(cx);
        let count = self.ai_buttons.len();
        if count == 0 {
            return false;
        }
        let first = usize::from(self.selected == AGENTS_ROW);
        let at = self.row_cell.max(first);
        match (key, self.focused_ai_button()) {
            ("left", _) => self.row_cell = at.saturating_sub(1).max(first),
            ("right", _) => {
                self.row_cell = (at + 1).min(count);
                self.row_chosen = true;
            }
            ("enter" | "space", Some(b)) => {
                let (effect, reserved) = b.effect();
                let own = effect == Effect::Trust || reserved.is_some();
                if !(own && self.not_the_persons_key()) {
                    self.press_ai_button(b, window, cx);
                }
            }
            // The question about the missing file goes unanswered: nothing is written.
            ("escape", _) if self.agent_config_missing => self.keep_agent_config_missing(),
            // Another row starts on the row itself: its buttons are others.
            ("up" | "down", _) => {
                self.row_cell = 0;
                self.keep_agent_config_missing();
                return false;
            }
            _ => return false,
        }
        self.follow_ai_buttons(cx);
        true
    }

    pub(super) fn keep_agent_config_missing(&mut self) {
        if std::mem::take(&mut self.agent_config_missing) {
            self.clear_note();
        }
    }

    fn press_ai_button(&mut self, b: AiButton, _: &mut Window, cx: &mut Context<Self>) {
        match b {
            AiButton::ChatSignIn => self.sign_in(cx),
            AiButton::Install => self.claude_installing = !self.claude_installing,
            AiButton::Update => self.claude_update(cx),
            AiButton::SignIn | AiButton::SignInWithPlan => self.claude_sign_in(cx),
            AiButton::Connect
            | AiButton::ReplaceToken
            | AiButton::AgentConnect
            | AiButton::AgentReplaceToken => cx.emit(SettingsEvent::ConnectClaudeAgent),
            AiButton::Check => self.check_claude(cx),
            AiButton::RemoveToken => self.remove_claude_token(cx),
            AiButton::Details => self.claude_details = !self.claude_details,
            AiButton::SignOut => self.claude_sign_out(cx),
            AiButton::Way(i) => self.claude_install(i, cx),
            AiButton::FindAgents => cx.emit(SettingsEvent::FindAgents),
            AiButton::EditConfig => self.edit_agent_config(cx),
            AiButton::CreateConfig => self.create_agent_config(cx),
        }
        cx.notify();
    }

    /// Edit Agent Configuration: opens the file; a missing one is named here, with the offer to
    /// create it, and the dialog stays (`SPEC-0138` v12 behaviour 1a).
    fn edit_agent_config(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.agent_config_file() else {
            return;
        };
        if file.is_file() {
            cx.emit(SettingsEvent::EditAgentConfiguration(file));
            return;
        }
        self.agent_config_missing = true;
        let name = file.display().to_string();
        self.note = Some(protected!("rights-ai-config-missing", file = &name).to_string());
        // The keys are on the offer, the last button of the row.
        self.row_cell = self.agents_buttons(cx).len();
    }

    /// Writes the file with comments only, so nothing may start by it, for its owner alone, and
    /// opens it. What is there meanwhile is never written over.
    fn create_agent_config(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.agent_config_file() else {
            return;
        };
        let made = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| private_fs::create_new(&file))
            .and_then(|mut f| std::io::Write::write_all(&mut f, TEMPLATE.as_bytes()));
        self.keep_agent_config_missing();
        match made {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                let (name, why) = (file.display().to_string(), e.to_string());
                let said = protected!("rights-ai-config-failed", file = &name, reason = &why);
                self.tell(Err(said.to_string()));
            }
            _ => cx.emit(SettingsEvent::EditAgentConfiguration(file)),
        }
    }

    /// The button as drawn; its place in the page is the caller's.
    pub(super) fn ai_button(&self, b: AiButton, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.key_zone() == key_zones::KeyZone::Page && self.focused_ai_button() == Some(b);
        let id = b.test_id();
        let label = b.label().to_string();
        let (effect, reserved) = b.effect();
        let name = match b {
            AiButton::Way(i) => format!("{label}: {}", claude_plan::install_ways()[i].name),
            _ => label.clone(),
        };
        let mut node = Semantics::new(Role::Button)
            .name(name)
            .test_id(id.to_string())
            .focused(on)
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(why) = reserved {
            node = node.reserved(why);
        }
        let text = match b {
            AiButton::Details => {
                node = node.expanded(self.claude_details);
                format!("{label} {}", if self.claude_details { "▾" } else { "▸" })
            }
            _ => label,
        };
        crate::metrics::button(id, text, false)
            .flex_none()
            .whitespace_nowrap()
            .relative()
            .when(on, |d| {
                // The row may be far above: the button itself rolls into view.
                d.child(key_zones::row_in_view(
                    self.reveal_row.clone(),
                    self.page_scroll.clone(),
                    true,
                    px(0.),
                ))
            })
            .semantics(node)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                // Not also a click on the row.
                cx.stop_propagation();
                if b.row() != AGENTS_ROW || this.root.is_some() {
                    this.give_page_keys(b.row(), window, cx);
                }
                this.press_ai_button(b, window, cx);
            }))
    }
}

/// What a new `agent-host.toml` holds: comments, so no agent is configured by it.
// not-shown: the content of a file on disk
const TEMPLATE: &str = "\
# Agents that Ferris IDEA may start, one [[agent]] table for each. Only you change this file; a
# project cannot. Remove the # of the lines you want. Every key: docs, \"Agents\".
#
# [[agent]]
# id = \"my-agent\"
# name = \"My agent\"
# command = \"/usr/local/bin/my-agent\"
# args = [\"--acp\"]
";

#[cfg(test)]
mod tests {
    /// SPEC-0138 AK-21: the new file starts nothing, and its example is one that loads.
    #[test]
    fn the_template_configures_no_agent_and_its_example_loads() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-template-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("project")).unwrap();
        let file = dir.join("agent-host.toml");
        let load = |text: &str| {
            std::fs::write(&file, text).unwrap();
            ferris_idea_core::agent_host::load_host_config(&file, &dir.join("project"))
        };
        let empty = load(super::TEMPLATE);
        let example: String = (super::TEMPLATE.lines().skip(3))
            .map(|l| format!("{}\n", l.trim_start_matches("# ")))
            .collect();
        let one = load(&example);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((empty.problem, empty.config.agent.len()), (None, 0));
        assert_eq!((one.problem, one.config.agent.len()), (None, 1));
        assert_eq!(one.config.agent[0].id, "my-agent");
    }
}
