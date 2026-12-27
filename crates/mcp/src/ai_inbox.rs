//! The MCP tool `ai_inbox` (`SPEC-0363` behaviours 59–66, 78, 80, ADR-0008): the agent inbox —
//! sessions that need the person, messages to the person, turns and items to review, items an
//! agent assigned to the person, decisions by agents — with `list`, `open` (shows the target in the
//! window, effect None), `dismiss` and `restore` (the person's local marks; need `agents`). A
//! Decide now item is never dismissed here, and nothing here answers, allows, signs in, reviews or
//! writes to the ticket store. Its own tool router and rows of the effects table: `build.rs` finds
//! both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::ai_inbox::{self as inbox, Inbox, Target};
use ferris_idea_core::ai_sessions::{self as sessions, FocusRequest, Say};

use crate::effects::{AGENTS, Change, Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.3
/// behaviours 25, 32): `list` is the call without `action`; `open` only shows an item.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{bound, split};
    &[split("ai_inbox", "action", &[
        bound("list", None, &[], Dry::None, &[Reach::Agents], &[]),
        bound("open", Some("open"), &[], Dry::None, &[Reach::Agents], &[]),
        bound("dismiss", Some("dismiss"), &[Change::Files], Dry::None, &[Reach::Agents], &[AGENTS]),
        bound("restore", Some("restore"), &[Change::Files], Dry::None, &[Reach::Agents], &[AGENTS]),
    ])]
};

/// The row of the effects table (behaviour 80): `dismiss` and `restore` write the person's marks
/// in `.ferris-idea/` and check `agents`; `list` and `open` change nothing but the view.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ai_inbox", &[Change::Files], Dry::None, &[Reach::Agents], &[AGENTS]),
];

/// The tool changes only Ferris IDEA's own file of the person's marks (`SPEC-0220` v4 behaviour 11).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "ai_inbox",
    "the person's seen and dismissed marks in .ferris-idea/inbox-marks.json",
)];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("ai_inbox", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// agents' words and ticket text.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[(
    "ai_inbox",
    &[
        crate::untrusted::Source::Agents,
        crate::untrusted::Source::Records,
    ],
)];

/// Arguments of `ai_inbox`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AiInboxArgs {
    /// `list` (default), `open`, `dismiss` or `restore`.
    pub action: Option<String>,
    /// The item's `id` from `list` (open, dismiss, restore).
    pub id: Option<String>,
}

/// Agent and ticket words with secrets masked.
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

/// The inbox as `list` answers it (behaviour 78).
pub(crate) fn inbox_json(inbox: &Inbox, say: &Say) -> Value {
    json!({
        "groups": inbox.groups.iter().map(|(g, items)| json!({
            "group": g.name(),
            "title": g.title(),
            "count": items.len(),
            "items": items.iter().map(|i| inbox::item_json(i, say)).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "open": inbox.open_count(),
        "dismissed": inbox.dismissed.iter().map(|i| inbox::item_json(i, say)).collect::<Vec<_>>(),
        "problems": inbox.problems,
    })
}

impl IdeServer {
    /// The names of the configured agents by id, for the sessions' names.
    fn agent_host_names(&self) -> Option<std::collections::HashMap<String, String>> {
        let grant_file = self.permissions.file.as_ref()?;
        let loaded = ferris_idea_core::agent_host::load_host_config(
            &ferris_idea_core::agent_host::host_file(grant_file),
            self.workspace.root(),
        );
        Some(
            loaded
                .config
                .agent
                .iter()
                .map(|a| (a.id.clone(), a.name.clone().unwrap_or_else(|| a.id.clone())))
                .collect(),
        )
    }

    /// The inbox of this workspace now, read off the async threads.
    pub(crate) async fn read_inbox(&self) -> Result<Inbox, McpError> {
        let root = self.canonical_root()?;
        let grant = self.permissions.file.clone();
        let names = self.agent_host_names().unwrap_or_default();
        let server = self.clone();
        tokio::task::spawn_blocking(move || {
            let registry = sessions::shared(&root);
            registry.set_names(names);
            let say = Say {
                now: sessions::unix_now(),
                offset: 0,
                mask: &masked,
            };
            inbox::collect(
                &root,
                grant.as_deref(),
                &server.sessions_shown(&registry),
                &[],
                &inbox::person(),
                &say,
            )
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))
    }
}

#[tool_router(router = ai_inbox_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Agent inbox (SPEC-0363): what agents need from or hand to the person, in groups decide_now, messages_to_you, to_review, assigned_to_you, decisions_by_agents. `action`: list (default), open+id (shows it in the window), dismiss+id (needs `agents`; not decide_now), restore+id. Never allows, answers or writes tickets. Untrusted text, secrets masked."
    )]
    async fn ai_inbox(
        &self,
        Parameters(args): Parameters<AiInboxArgs>,
    ) -> Result<CallToolResult, McpError> {
        let action = args.action.as_deref().unwrap_or("list");
        if !matches!(action, "list" | "open" | "dismiss" | "restore") {
            return Err(McpError::invalid_params(
                format!("unknown action `{action}`: list, open, dismiss or restore"),
                None,
            ));
        }
        let now = sessions::unix_now();
        if action == "list" {
            let inbox = self.read_inbox().await?;
            let say = Say {
                now,
                offset: 0,
                mask: &masked,
            };
            return json_result(inbox_json(&inbox, &say));
        }
        let id = args.id.ok_or_else(|| {
            McpError::invalid_params(format!("`{action}` needs an `id` from `list`"), None)
        })?;
        let root = self.canonical_root()?;
        if action == "restore" {
            self.require(Grant::Agents).await?;
            inbox::restore(&root, &id).map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(json!({"restored": id}));
        }
        let current = self.read_inbox().await?;
        if action == "dismiss" {
            if let Some(i) = current.find(&id)
                && !i.group.dismissable()
            {
                return Err(McpError::invalid_params(
                    format!(
                        "`{id}` is in Decide now: it leaves only when the person decides it in its session (an Error only by the person in the AI Chat window); it cannot be dismissed"
                    ),
                    None,
                ));
            }
            self.require(Grant::Agents).await?;
            inbox::dismiss(&root, &current, &id, now)
                .map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(json!({
                "dismissed": id,
                "hint": "kept for 7 days under `dismissed`; `restore` brings it back",
            }));
        }
        // Shown, not seen: only the window marks an item seen once the person has it in front
        // of them, so a client cannot make a handoff or an assignment leave by opening it.
        let target = current
            .find(&id)
            .map(|i| i.target.clone())
            .ok_or_else(|| McpError::invalid_params(format!("no inbox item `{id}`"), None))?;
        match &target {
            Target::Session { id } => sessions::shared(&root)
                .request(FocusRequest::Show(id.clone()))
                .map_err(|e| McpError::invalid_params(e, None))?,
            other => inbox::request_open(&root, other.clone()),
        }
        json_result(json!({
            "opened": id,
            "target": target,
            "hint": "the window shows it on its next look; nothing was answered or decided",
        }))
    }
}
