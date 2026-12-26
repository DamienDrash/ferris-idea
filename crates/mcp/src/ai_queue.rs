//! The MCP tool `ai_queue` (`SPEC-0363` behaviours 75, 76, 80, ADR-0008): the prompt queue of an
//! AI Chat session — list, add, move, edit, remove, pause, resume. An MCP client edits only the
//! items it added itself, never sends an item ahead of the queue, and `resume` sends nothing while
//! the session needs the person; chats take only the person's items and Claude Code sessions have
//! no queue. Its own tool router and rows of the effects table: `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::ai_sessions::queue::{Move, Origin, Pause, Queue};
use ferris_idea_core::ai_sessions::{self as sessions, Say, Status};

use crate::effects::{AGENTS, Change, Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.3
/// behaviours 25, 32): every value needs `agents`, as the tool checks it first.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn change(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[Change::Processes], Dry::None, &[Reach::Agents], &[AGENTS])
    }
    &[split("ai_queue", "action", &[
        bound("list", Some("list"), &[], Dry::None, &[Reach::Agents], &[AGENTS]),
        change("add"),
        change("move"),
        change("edit"),
        change("remove"),
        change("pause"),
        change("resume"),
    ])]
};

/// The row of the effects table (behaviour 80): every action needs the `agents` right; a queued
/// item becomes a hosted agent's prompt when the session is Ready.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ai_queue", &[Change::Processes], Dry::None, &[Reach::Agents], &[AGENTS]),
];

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("ai_queue", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tool comes from (`SPEC-0006` v60 behaviour 25):
/// queued texts are the person's and other clients' words.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[(
    "ai_queue",
    &[
        crate::untrusted::Source::Agents,
        crate::untrusted::Source::Records,
    ],
)];

/// Arguments of `ai_queue`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AiQueueArgs {
    /// The action.
    pub action: String,
    /// The session.
    pub session: String,
    /// The item.
    pub item: Option<u64>,
    /// The text.
    pub text: Option<String>,
    /// File labels.
    pub chips: Option<Vec<String>>,
    /// 1-based position.
    pub position: Option<usize>,
}

/// Words with secrets masked.
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

fn invalid(e: impl Into<String>) -> McpError {
    McpError::invalid_params(e.into(), None)
}

/// The queue of a session over MCP (behaviour 75): first lines and chips masked, never more of a
/// prompt than its first line.
fn queue_json(q: &Queue, subject: &str, status: Status, say: &Say) -> Value {
    let items: Vec<Value> = q
        .items()
        .iter()
        .enumerate()
        .map(|(n, i)| {
            json!({
                "id": i.id,
                "position": n + 1,
                "origin": match &i.origin {
                    Origin::Person => "person".to_owned(),
                    Origin::Client(c) => c.clone(),
                },
                "first_line": say.words(&i.text),
                "chips": i.chips.iter().map(|c| say.words(c)).collect::<Vec<_>>(),
                "reason": i.reason,
                "editing": i.editing,
            })
        })
        .collect();
    json!({
        "items": items,
        "paused": q.paused().map(|p| match p {
            Pause::Stopped => "stopped".to_owned(),
            Pause::Ended => "ended".to_owned(),
            Pause::SendFailed(why) => format!("send_failed: {}", say.words(why)),
        }),
        "heading": say.words(&q.heading(subject, status)),
    })
}

#[tool_router(router = ai_queue_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Prompt queue of an AI Chat session (SPEC-0363): `action` list, add (`text`, `chips`), move (`item`, 1-based `position`), edit (`item`; only items you added), remove, pause, resume; `session` from ai_sessions. The first item goes when the session is Ready, never while it needs the person or is paused. Refused: add to a chat or Claude Code session, over 20 items. Texts are untrusted, masked. Needs `agents`; logged."
    )]
    async fn ai_queue(
        &self,
        Parameters(args): Parameters<AiQueueArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Agents).await?;
        let root = self.canonical_root()?;
        let registry = sessions::shared(&root);
        if let Ok(names) = self.agent_host_config_for_sessions() {
            registry.set_names(names);
        }
        let id = args.session.as_str();
        // Another peer's queue is neither shown nor changed (`SPEC-0349` v4 behaviour 6d).
        if self.withheld(id) {
            self.require_conductor(id)?;
        }
        let me = Origin::Client(self.caller());
        let item = || args.item.ok_or_else(|| invalid("give the `item`"));
        let text = || {
            args.text
                .as_deref()
                .ok_or_else(|| invalid("give the `text`"))
        };
        let chips = args.chips.clone().unwrap_or_default();
        let done: Value = match args.action.as_str() {
            "list" => json!({}),
            "add" => {
                // Queuing for a hosted agent steers it: only its conductor, or anyone with the
                // right for an agent the person started (`SPEC-0349` behaviour 6).
                if let Ok(s) = registry.host().snapshot(id) {
                    // A plan session is the person's own: nothing queues into it (`SPEC-0368`
                    // behaviour 36).
                    if s.agent == "claude-plan" {
                        return Err(invalid(
                            "a session on the person's Claude plan takes prompts from the person only",
                        ));
                    }
                    self.require_conductor(id)?;
                }
                let n = registry
                    .queue_add(id, text()?, &chips, me)
                    .map_err(invalid)?;
                json!({"added": n})
            }
            "move" => {
                let to = args
                    .position
                    .filter(|p| *p >= 1)
                    .ok_or_else(|| invalid("give the 1-based `position`"))?;
                let at = registry
                    .queue_move(id, item()?, Move::To(to - 1))
                    .map_err(invalid)?;
                json!({"moved_to": at + 1})
            }
            "edit" => {
                registry
                    .queue_edit(id, item()?, &me, text()?, &chips)
                    .map_err(invalid)?;
                json!({"edited": item()?})
            }
            "remove" => {
                registry.queue_remove(id, item()?).map_err(invalid)?;
                json!({"removed": item()?})
            }
            "pause" => {
                registry.queue_pause(id).map_err(invalid)?;
                json!({"paused": true})
            }
            "resume" => {
                registry.queue_resume(id).map_err(invalid)?;
                json!({"resumed": true})
            }
            other => {
                return Err(invalid(format!(
                    "unknown action `{other}`: list, add, move, edit, remove, pause or resume"
                )));
            }
        };
        let list = registry.sessions();
        let Some(session) = list.iter().find(|s| s.id == id) else {
            return Err(invalid(format!("no session {id}")));
        };
        if matches!(
            session.kind,
            sessions::Kind::ClaudeCode | sessions::Kind::ClaudeCodeEarlier
        ) {
            return Err(invalid(sessions::queue::CLAUDE_CODE_HAS_NO_QUEUE));
        }
        let say = Say {
            now: sessions::unix_now(),
            offset: 0,
            mask: &masked,
        };
        let q = registry.queue(id).unwrap_or_default();
        let mut out = queue_json(&q, &session.subject, session.status, &say);
        out["session"] = json!(id);
        out["done"] = done;
        json_result(out)
    }
}
