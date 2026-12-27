//! The MCP tools `ai_sessions` and `ai_session_focus` (`SPEC-0363` behaviours 73, 74, 80,
//! ADR-0008): the sessions of the AI Chat window — chats, hosted agents, Claude Code sessions and
//! earlier Claude Code sessions — with the status word and sentence the window draws, and the
//! window's view; and the view's changes (show a session, the next one that needs the person, open
//! or close the switcher). Neither answers, starts, stops nor sends anything. Their own tool
//! router and rows of the effects table: `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::ai_sessions::{self as sessions, FocusRequest, Say, Session};

use crate::effects::{Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.3
/// behaviours 25, 32): every value of `ai_session_focus` changes only the view and needs no
/// right.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn view(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[], Dry::None, &[], &[])
    }
    &[split("ai_session_focus", "action", &[
        view("show"),
        view("next_needs_you"),
        view("previous_needs_you"),
        view("open_switcher"),
        view("close_popup"),
    ])]
};

/// The rows of the effects table (behaviour 80): both read or change only the view.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ai_session_focus", &[], Dry::None, &[], &[]),
    tool("ai_sessions", &[], Dry::None, &[Reach::Agents], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("ai_session_focus", crate::groups::Group::Ide),
    ("ai_sessions", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// titles, steps and errors are agents' words.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("ai_session_focus", &[]),
    ("ai_sessions", &[crate::untrusted::Source::Agents]),
];

/// Arguments of `ai_sessions`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AiSessionsArgs {}

/// Arguments of `ai_session_focus`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AiSessionFocusArgs {
    /// `show` (with `id`), `next_needs_you`, `previous_needs_you`, `open_switcher` or
    /// `close_popup`.
    pub action: String,
    /// The session to show (`id` from `ai_sessions`).
    pub id: Option<String>,
}

/// Agent words with secrets masked.
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

/// One session over MCP (behaviour 73): agent words masked, never more of a prompt than its
/// first line.
pub(crate) fn session_json(s: &Session, say: &Say) -> Value {
    json!({
        "id": s.id,
        "kind": s.kind.name(),
        "name": say.words(&s.name),
        "title": s.title.as_deref().map(|t| say.words(t)),
        "status": s.status.word(),
        "status_sentence": s.sentence(say),
        "since": s.since,
        "step": s.step.as_deref().map(|t| say.words(t)),
        "step_since": s.step_since,
        "needs_you": s.needs_you,
        "unseen": s.unseen,
        "mode": s.mode.as_deref().map(|t| say.words(t)),
        "model": s.model.as_deref().map(|t| say.words(t)),
        "model_source": s.model_source,
        "error": s.error(say),
        "turns": s.turns,
        "queue_length": s.queue_length,
        "queue_paused": s.queue_paused,
    })
}

#[tool_router(router = ai_sessions_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Sessions of the AI Chat window (SPEC-0363): chats, ACP agents, Claude Code sessions (current and earlier). Per session id, kind, name, title, status, status_sentence, since, step, needs_you, unseen, ticket, mode, model, error, queue_length, queue_paused; plus the window view. Titles, steps, errors: untrusted agent data, secrets masked. Needs no right."
    )]
    async fn ai_sessions(
        &self,
        Parameters(_args): Parameters<AiSessionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.canonical_root()?;
        let registry = sessions::shared(&root);
        if let Ok(loaded) = self.agent_host_config_for_sessions() {
            registry.set_names(loaded);
        }
        let say = Say {
            now: sessions::unix_now(),
            offset: 0,
            mask: &masked,
        };
        let list = self.sessions_shown(&registry);
        let needs_you = list.iter().filter(|s| s.needs_you).count();
        let tickets = ferris_idea_core::ai_inbox::ticket_links(&root);
        let answered: Vec<Value> = list
            .iter()
            .map(|s| {
                let mut v = session_json(s, &say);
                v["ticket"] = json!(tickets.get(&s.id));
                // Its sentence speaks to who may answer it (SPEC-0349 v4 behaviour 6d), as in
                // `agent_host_list`.
                if self.withheld(&s.id) {
                    v["status_sentence"] = serde_json::Value::Null;
                }
                v
            })
            .collect();
        json_result(json!({
            "sessions": answered,
            "needs_you": needs_you,
            "view": registry.view(),
        }))
    }

    #[tool(
        description = "Change what the AI Chat window shows (SPEC-0363 behaviour 74): `action` `show` with `id` (a session from ai_sessions), `next_needs_you`, `previous_needs_you`, `open_switcher` or `close_popup`. Only the view changes: it never answers a request, starts, stops or sends anything. Refused for an unknown session. Needs no right."
    )]
    async fn ai_session_focus(
        &self,
        Parameters(args): Parameters<AiSessionFocusArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.canonical_root()?;
        let request = match (args.action.as_str(), args.id) {
            ("show", Some(id)) => FocusRequest::Show(id),
            ("show", None) => {
                return Err(McpError::invalid_params("`show` needs an `id`", None));
            }
            ("next_needs_you", _) => FocusRequest::NextNeedsYou,
            ("previous_needs_you", _) => FocusRequest::PreviousNeedsYou,
            ("open_switcher", _) => FocusRequest::OpenSwitcher,
            ("close_popup", _) => FocusRequest::ClosePopup,
            (other, _) => {
                return Err(McpError::invalid_params(
                    format!(
                        "unknown action `{other}`: show, next_needs_you, previous_needs_you, open_switcher or close_popup"
                    ),
                    None,
                ));
            }
        };
        sessions::shared(&root)
            .request(request)
            .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(json!({
            "asked": true,
            "hint": "the window applies it on its next look (four times a second)",
        }))
    }
}

impl IdeServer {
    /// The names of the configured agents, for the sessions' names.
    pub(crate) fn agent_host_config_for_sessions(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, McpError> {
        let grant_file = self
            .permissions
            .file
            .as_ref()
            .ok_or_else(|| McpError::invalid_params("no settings folder", None))?;
        let loaded = ferris_idea_core::agent_host::load_host_config(
            &ferris_idea_core::agent_host::host_file(grant_file),
            self.workspace.root(),
        );
        Ok(loaded
            .config
            .agent
            .iter()
            .map(|a| (a.id.clone(), a.name.clone().unwrap_or_else(|| a.id.clone())))
            .collect())
    }
}
