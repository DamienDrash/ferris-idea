//! What each AI feature needs and the one next step, in one place (`SPEC-0368` v2.5 behaviours 3
//! and 5, `SPEC-0160` v4 behaviour 1): the settings page, the + menu of the AI Chat window, the
//! chat header and MCP all read [`state`], so they never say different things.

use crate::claude_plan::{Check, Reason, SignInState};
use crate::subscription::Cli;
use ferris_idea_core::AiSettings;
use ferris_idea_core::ClaudeBackend;

/// What the chat uses (`SPEC-0160` v4 behaviour 1, the items of **Chat uses**).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatUses {
    /// Claude through Claude Code on the person's own plan.
    ClaudePlan,
    /// Claude through the Anthropic API key (one state, also a saved Anthropic template alone).
    ClaudeApiKey,
    /// ChatGPT through Codex.
    Codex,
    /// Gemini through Gemini CLI.
    Gemini,
    /// An OpenAI-compatible endpoint.
    Endpoint,
    /// Nothing chosen yet.
    NotSetUp,
}

impl ChatUses {
    /// The settings' value: `ai.subscription`, `ai.claude_backend` and the endpoint read together.
    pub fn of(settings: &AiSettings) -> ChatUses {
        let anthropic = crate::provider_of(&settings.endpoint) == Some("Anthropic");
        match Cli::from_id(&settings.subscription) {
            Some(Cli::Claude) if settings.claude_backend() == ClaudeBackend::Plan => {
                ChatUses::ClaudePlan
            }
            Some(Cli::Claude) => ChatUses::ClaudeApiKey,
            Some(Cli::Codex) => ChatUses::Codex,
            Some(Cli::Gemini) => ChatUses::Gemini,
            None if anthropic => ChatUses::ClaudeApiKey,
            None if settings.endpoint.trim().is_empty() => ChatUses::NotSetUp,
            None => ChatUses::Endpoint,
        }
    }

    /// The id answered over MCP (`SPEC-0160` v4 behaviour 5).
    pub fn id(self) -> &'static str {
        match self {
            ChatUses::ClaudePlan => "claude_plan",
            ChatUses::ClaudeApiKey => "claude_api_key",
            ChatUses::Codex => "codex",
            ChatUses::Gemini => "gemini",
            ChatUses::Endpoint => "endpoint",
            ChatUses::NotSetUp => "not_set_up",
        }
    }

    /// The item's name in **Chat uses**.
    pub fn label(self) -> &'static str {
        match self {
            ChatUses::ClaudePlan => "Claude — your plan",
            ChatUses::ClaudeApiKey => "Claude — Anthropic API key",
            ChatUses::Codex => "ChatGPT — your plan (Codex)",
            ChatUses::Gemini => "Gemini — your Google account",
            ChatUses::Endpoint => "OpenAI-compatible API",
            ChatUses::NotSetUp => "Not set up",
        }
    }
}

/// Whether the Claude Agent has its sign-in token for this project (`SPEC-0368` behaviour 39a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenState {
    /// An entry is assigned.
    Assigned,
    /// No entry is assigned.
    Missing,
    /// The assigned entry was refused, has expired or is gone.
    Refused,
}

/// How a feature stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineState {
    /// It works now.
    Ready,
    /// It needs a step first.
    Needs,
    /// The feature does not use this service.
    NotUsed,
}

impl LineState {
    /// The id answered over MCP.
    pub fn id(self) -> &'static str {
        match self {
            LineState::Ready => "ready",
            LineState::Needs => "needs",
            LineState::NotUsed => "not_used",
        }
    }
}

/// One line of the status block: a sentence about the feature, ending with a period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// How the feature stands.
    pub state: LineState,
    /// The sentence shown.
    pub text: String,
}

fn line(state: LineState, text: impl Into<String>) -> Line {
    Line {
        state,
        text: text.into(),
    }
}

/// The status block's one primary button (`SPEC-0368` v2.5 behaviour 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStep {
    /// Install Claude Code… (behaviour 10).
    Install,
    /// Update in Terminal.
    Update,
    /// Sign in… (behaviour 12).
    SignIn,
    /// Sign in with your plan… (a Console or another provider is signed in).
    SignInWithPlan,
    /// Connect… (the Connect the Claude Agent sheet, behaviour 39a).
    Connect,
    /// Replace Token… (the assigned token no longer works).
    ReplaceToken,
    /// Check again (the version or the sign-in could not be read).
    CheckAgain,
}

impl NextStep {
    /// The button's label.
    pub fn label(self) -> &'static str {
        match self {
            NextStep::Install => "Install Claude Code…",
            NextStep::Update => "Update in Terminal",
            NextStep::SignIn => "Sign in…",
            NextStep::SignInWithPlan => "Sign in with your plan…",
            NextStep::Connect => "Connect…",
            NextStep::ReplaceToken => "Replace Token…",
            NextStep::CheckAgain => "Check again",
        }
    }

    /// The id answered over MCP (`claude_plan.next_step`, behaviour 35).
    pub fn id(self) -> &'static str {
        match self {
            NextStep::Install => "install",
            NextStep::Update => "update",
            NextStep::SignIn => "sign_in",
            NextStep::SignInWithPlan => "sign_in",
            NextStep::Connect => "connect",
            NextStep::ReplaceToken => "replace_token",
            NextStep::CheckAgain => "check_again",
        }
    }
}

/// The Claude Agent's sign-in token as MCP answers it (`claude_plan.agent_sign_in`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentSignIn {
    /// A token is assigned for this project.
    Assigned,
    /// A token is needed and none is assigned.
    Missing,
    /// This system needs none (Claude Code's own sign-in reaches the sandbox).
    NotNeeded,
    /// The assigned token was refused.
    Refused,
}

impl AgentSignIn {
    /// The id answered over MCP.
    pub fn id(self) -> &'static str {
        match self {
            AgentSignIn::Assigned => "assigned",
            AgentSignIn::Missing => "missing",
            AgentSignIn::NotNeeded => "not_needed",
            AgentSignIn::Refused => "refused",
        }
    }
}

/// The Claude block of the AI settings, and what every other surface says about Claude.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    /// What the chat uses.
    pub chat_uses: ChatUses,
    /// The headline about Claude Code; `None` until the first check.
    pub headline: Option<String>,
    /// The Chat line; `None` where the table has none.
    pub chat: Option<Line>,
    /// The Claude Agent line; `None` where the table has none.
    pub agent: Option<Line>,
    /// The one primary button, if any.
    pub next: Option<NextStep>,
    /// The Claude Agent's sign-in token.
    pub agent_sign_in: AgentSignIn,
}

impl Setup {
    /// Whether the Claude Agent can start now (AI features on included).
    pub fn agent_ready(&self) -> bool {
        self.agent
            .as_ref()
            .is_some_and(|l| l.state == LineState::Ready)
    }
}

/// The file beside the settings file that names the Claude Agent's assigned vault entry by its
/// handle (`SPEC-0368` v2.4 behaviour 39a); never the token.
pub const ASSIGNMENT_FILE: &str = "claude-agent-token.toml";

/// Whether `handle` has the form of a vault handle (`vlt_` and letters or digits).
pub fn is_handle(handle: &str) -> bool {
    handle
        .strip_prefix("vlt_")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The handle assigned in `file`, if the file names a valid one (`handle = "vlt_…"`).
pub fn assigned(file: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let handle = value.trim().strip_prefix('"')?.strip_suffix('"')?;
        (key.trim() == "handle" && is_handle(handle)).then(|| handle.to_owned())
    })
}

/// The token state of the settings folder `dir` (the folder of the settings file).
pub fn token_state(dir: Option<&std::path::Path>) -> TokenState {
    match dir.and_then(|d| assigned(&d.join(ASSIGNMENT_FILE))) {
        Some(_) => TokenState::Assigned,
        None => TokenState::Missing,
    }
}

/// What the system needs for the Claude Agent's sign-in: on macOS its own token (`SPEC-0368`
/// behaviour 39).
pub const TOKEN_REQUIRED: bool = ferris_idea_core::agent_host::claude_adapter::TOKEN_REQUIRED;

const SIGN_IN_FIRST: &str = "Sign in first.";
const NEEDS_PLAN: &str = "Needs your Claude plan.";

/// The status of Claude and its features (`SPEC-0368` v2.5 behaviour 3's table):
/// `check` is the latest check of Claude Code (`None` before the first), `token` the Claude
/// Agent's assignment for this project, `token_required` whether this system needs it, and
/// `api_key_stored` whether a key is stored for the Anthropic template.
pub fn state(
    settings: &AiSettings,
    check: Option<&Check>,
    token: TokenState,
    token_required: bool,
    api_key_stored: bool,
) -> Setup {
    let chat_uses = ChatUses::of(settings);
    let agent_sign_in = match (token_required, token) {
        (false, TokenState::Missing) => AgentSignIn::NotNeeded,
        (_, TokenState::Assigned) => AgentSignIn::Assigned,
        (_, TokenState::Refused) => AgentSignIn::Refused,
        (true, TokenState::Missing) => AgentSignIn::Missing,
    };
    let mut s = Setup {
        chat_uses,
        headline: None,
        chat: None,
        agent: None,
        next: None,
        agent_sign_in,
    };
    let Some(check) = check else {
        return s;
    };
    let plan_chosen = settings.claude_backend() == ClaudeBackend::Plan;
    // Claude Code itself: not installed, unsafe, too old, unreadable.
    match (&check.program, &check.version) {
        (Err(r), _) | (Ok(_), Some(Err(r))) => {
            let (headline, next) = match r {
                Reason::NotInstalled => (
                    "Claude Code is not installed.".to_owned(),
                    NextStep::Install,
                ),
                Reason::VersionTooOld(v) => (
                    format!(
                        "Claude Code {v} is too old. Version {} or newer is needed.",
                        crate::claude_plan::TESTED_VERSION
                    ),
                    NextStep::Update,
                ),
                Reason::UnsafeProgram { .. } => (
                    "The Claude Code found is not used: it failed a safety check.".to_owned(),
                    NextStep::CheckAgain,
                ),
                _ => (
                    "Claude Code's version could not be read.".to_owned(),
                    NextStep::CheckAgain,
                ),
            };
            s.headline = Some(headline);
            s.next = Some(next);
            s.chat = api_key_chat(settings, chat_uses, api_key_stored);
            return s;
        }
        (Ok(_), Some(Ok(_))) => {}
        (Ok(_), None) => return s,
    }
    let sign_in = check.sign_in.as_ref().map(|s| &s.state);
    match sign_in {
        Some(SignInState::Plan(name)) => {
            s.headline = Some(match name {
                Some(n) => format!("Signed in with your Claude plan ({n})."),
                None => "Signed in with your Claude plan.".to_owned(),
            });
            s.chat = Some(line(LineState::Ready, "Ready."));
            if !plan_chosen {
                s.agent = Some(line(LineState::Needs, NEEDS_PLAN));
            } else {
                match agent_sign_in {
                    AgentSignIn::Missing => {
                        s.agent = Some(line(LineState::Needs, "Needs its own sign-in token."));
                        s.next = Some(NextStep::Connect);
                    }
                    AgentSignIn::Refused => {
                        s.agent =
                            Some(line(LineState::Needs, "Its sign-in token no longer works."));
                        s.next = Some(NextStep::ReplaceToken);
                    }
                    AgentSignIn::Assigned if token_required => {
                        s.agent = Some(line(
                            LineState::Ready,
                            "Ready, with a sign-in token for this project.",
                        ))
                    }
                    _ => s.agent = Some(line(LineState::Ready, "Ready.")),
                }
            }
        }
        Some(SignInState::Console) | Some(SignInState::OtherProvider(_)) => {
            let sentence = check
                .sign_in
                .as_ref()
                .map(|s| s.sentence())
                .unwrap_or_default();
            s.headline = Some(format!("{sentence}."));
            s.chat = Some(line(LineState::Needs, "Uses the Console account."));
            s.agent = Some(line(LineState::Needs, NEEDS_PLAN));
            s.next = Some(NextStep::SignInWithPlan);
        }
        Some(SignInState::StoredNotUsed) => {
            s.headline = Some("A plan sign-in is stored but Claude Code did not find it.".into());
            s.chat = Some(line(LineState::Needs, SIGN_IN_FIRST));
            s.agent = Some(line(LineState::Needs, SIGN_IN_FIRST));
            s.next = Some(NextStep::CheckAgain);
        }
        Some(SignInState::NotSignedIn) | None => {
            s.headline = Some("Claude Code is installed but not signed in.".into());
            s.chat = Some(line(LineState::Needs, SIGN_IN_FIRST));
            s.agent = Some(line(LineState::Needs, SIGN_IN_FIRST));
            s.next = Some(NextStep::SignIn);
        }
    }
    // The chat line follows what the chat uses: the plan only with Connect with = My Claude plan.
    if let Some(l) = api_key_chat(settings, chat_uses, api_key_stored) {
        s.chat = Some(l);
    }
    if !plan_chosen && s.next == Some(NextStep::Connect) {
        s.next = None;
    }
    s
}

/// The chat line when the chat does not run on the plan: the API key's state, or "Not used".
fn api_key_chat(settings: &AiSettings, chat_uses: ChatUses, api_key_stored: bool) -> Option<Line> {
    match chat_uses {
        ChatUses::ClaudePlan => None,
        ChatUses::ClaudeApiKey if api_key_stored && !settings.model.trim().is_empty() => {
            Some(line(LineState::Ready, "Ready."))
        }
        ChatUses::ClaudeApiKey => Some(line(LineState::Needs, "Needs an Anthropic API key.")),
        other => Some(line(
            LineState::NotUsed,
            format!("Not used: chat uses {}.", other.label()),
        )),
    }
}

/// Whether the Claude Agent is offered at all: whenever Claude Code is found, enabled or with its
/// reason (`SPEC-0368` v2.5 behaviour 5). It does not depend on what the chat uses.
pub fn claude_agent_offered(check: Option<&Check>) -> bool {
    check.is_some_and(|c| c.program.is_ok())
}

/// The + item's second line and fix for the Claude Agent when it cannot start now
/// (`SPEC-0363` v1.6 behaviour 3); `None` when it can.
pub fn agent_blocked(settings: &AiSettings, setup: &Setup) -> Option<(&'static str, AgentFix)> {
    if !settings.enabled {
        return Some(("AI features are off", AgentFix::UseAiFeatures));
    }
    if setup.agent_ready() {
        return None;
    }
    Some(match setup.next {
        Some(NextStep::Install) => ("Claude Code is not installed — Install…", AgentFix::Install),
        Some(NextStep::SignIn) => ("Not signed in — Sign in…", AgentFix::SignIn),
        Some(NextStep::Connect) | Some(NextStep::ReplaceToken) => {
            ("Needs a sign-in token — Connect…", AgentFix::Connect)
        }
        _ => ("Needs your Claude plan — Set up…", AgentFix::ClaudeSettings),
    })
}

/// Where the fix of a blocked Claude Agent leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentFix {
    /// Settings › AI with "Use AI features" selected.
    UseAiFeatures,
    /// Settings › AI with the Claude section selected.
    ClaudeSettings,
    /// The install sheet.
    Install,
    /// Sign in… in a terminal tab.
    SignIn,
    /// The Connect the Claude Agent sheet.
    Connect,
}

/// The error card's sentence for the adapter's `no_sign_in_token` answer (`SPEC-0368` v2.5
/// behaviour 39); the code and the command stay in the reason.
pub const NO_TOKEN_SENTENCE: &str = "The Claude Agent needs its own sign-in token. It works in a \
sandbox that cannot open your keychain.";

/// The person's sentence for a start failure, when it is the adapter's `no_sign_in_token`.
pub fn person_sentence(failure: &str) -> Option<&'static str> {
    failure
        .trim_start()
        .starts_with("no_sign_in_token")
        .then_some(NO_TOKEN_SENTENCE)
}

#[cfg(test)]
mod tests;
