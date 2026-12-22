//! Who wrote which line (`SPEC-0340` v6 behaviours 56–60, ROADMAP M11.5): every write of an MCP
//! call's tool and every file a set applies records its author in
//! `.ferris-idea/attribution.json`; `change_attribution` reads the authors of a file as the
//! window shows it.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_vcs::attribution::{AttributionStore, Author};
use ferris_idea_vcs::change_set::{MAX_TEXT_BYTES, now_ms};

use super::collect::Written;
use crate::effects::{Dry, ToolEffect, tool};
use crate::{CALL, IdeServer, json_result};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("change_attribution", &[], Dry::None, &[], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("change_attribution", crate::groups::Group::Editing)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("change_attribution", &[crate::untrusted::Source::Records])];

/// Arguments of `change_attribution`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ChangeAttributionArgs {
    /// Workspace-relative file.
    pub path: String,
}

impl IdeServer {
    /// The author of the current MCP call's writes: its client and session (behaviour 58).
    pub(crate) fn call_author(&self) -> Option<Author> {
        CALL.try_with(|_| ()).ok()?;
        let (agent, session) = self.caller_with_session();
        Some(Author {
            agent: super::masked_meta(None, &agent, None, None).agent,
            session,
            change_set: None,
            time: now_ms(),
        })
    }

    /// Records `writes` as written by `author` (behaviours 58 and 59): deletions, files that are
    /// not project files, secret-like names and texts over 2 MiB are left out; a failure leaves
    /// a line in the agent log and undoes nothing.
    pub(crate) fn attribute_writes(&self, writes: &[Written], author: &Author) {
        let store = AttributionStore::of(self.workspace.root());
        for (file, before, after) in writes {
            let Some(after) = after.as_deref().filter(|a| Some(*a) != before.as_deref()) else {
                continue;
            };
            let Some(rel) = self.project_path(file) else {
                continue;
            };
            let large = after.len() > MAX_TEXT_BYTES
                || before.as_ref().is_some_and(|b| b.len() > MAX_TEXT_BYTES);
            if large || self.secret_family(&rel).is_some() {
                continue;
            }
            if let Err(e) = store.record(&rel, before.as_deref(), after, author.clone()) {
                let _ = self.log_set(json!({
                    "tool": CALL.try_with(|c| c.tool.clone()).unwrap_or_default(),
                    "path": rel,
                    "attribution_error": e.to_string(),
                }));
            }
        }
    }
}

#[tool_router(router = attribution_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Who wrote the lines of a workspace file as the window shows it. Lines the person wrote or changed since have no author. The authors survive undo, redo, saving and restarting. Read only; a file whose name commonly holds secrets needs `secret-read`. Fields: the `spans` of consecutive lines an agent wrote (1-based `start` and `end`, `agent`, `session`, `change_set` when they came from an accepted change set, `time` in ms), `lines` and the count of `attributed` lines."
    )]
    async fn change_attribution(
        &self,
        Parameters(args): Parameters<ChangeAttributionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_, file) = self.source(&args.path)?;
        let rel = self.project_path(&file).ok_or_else(|| {
            McpError::invalid_params(format!("{} is not a project file", args.path), None)
        })?;
        let text = self.read_shown(&file)?;
        let record = AttributionStore::of(self.workspace.root())
            .get(&rel)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .unwrap_or_default();
        let spans = record.spans(&text);
        let attributed: usize = spans.iter().map(|s| s.end + 1 - s.start).sum();
        json_result(json!({
            "path": rel,
            "lines": text.lines().count(),
            "attributed": attributed,
            "spans": spans,
        }))
    }
}
