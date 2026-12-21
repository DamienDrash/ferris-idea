//! Hybrid mode (`SPEC-0340` v6 behaviours 49–55, ROADMAP M11.5): while the person's switch is
//! on, a call that would change something is decided before its tool runs. A held tool runs held:
//! it computes on the agent's view (its pending texts) and what it would write becomes pending
//! files of the agent's held set; nothing reaches the disk before the person accepts it. A tool
//! that cannot be held is refused. The tools `hybrid_mode` and `hybrid_mode_set` read and set the
//! switch; turning it off is the person's answer in the window.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use ferris_idea_core::hybrid_mode::{self, Hybrid};
use ferris_idea_vcs::change_set::{self, ChangeSet, Edit, FileStatus, MAX_TEXT_BYTES};

use super::collect::Written;

use super::{SETS, masked_meta, set_error};
use crate::effects::{self, ASKS, Change, Check, Dry, SETTINGS, ToolEffect, tool};
use crate::{Asked, CALL, IdeServer, json_result, unix_time};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("hybrid_mode", &[], Dry::None, &[], &[]),
    tool("hybrid_mode_set", &[Change::Settings], Dry::None, &[], &[SETTINGS, ASKS]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("hybrid_mode", crate::groups::Group::Editing),
    ("hybrid_mode_set", crate::groups::Group::Editing),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("hybrid_mode", &[]), ("hybrid_mode_set", &[])];

/// The tools whose writes are held while hybrid mode is on (behaviour 51, v7 behaviour 63): the
/// tools of the `SPEC-0220` buffer list that change only the text of project files, and the file
/// tools that create, delete or rename a plain file.
pub const HELD_TOOLS: &[&str] = &[
    "apply_code_action",
    "apply_patch",
    "change_signature",
    "compare_files",
    "create_file",
    "delegate_methods",
    "delete_file",
    "eslint_file",
    "extract_interface",
    "extract_superclass",
    "fix_inspection",
    "format_file",
    "generate_code",
    "optimize_imports",
    "override_methods",
    "prettier_file",
    "pull_members_up",
    "rename_file",
    "rename_symbol",
    "replace_text_in_file",
    "resource_bundle",
    "safe_delete",
    "suppress_inspection",
    "surround_with",
    "update_copyright",
];
/// The name of an agent's held set (behaviour 52).
pub const HELD_SET: &str = "Held for review";
/// The key of a held call's answer in `_meta` (behaviour 53).
pub const HELD_META: &str = "ferris-idea/held";

/// What a held call held: its set and files.
#[derive(Debug, Default)]
struct Held {
    set: Option<String>,
    files: Vec<String>,
}

tokio::task_local! {
    static HOLD: Arc<Mutex<Held>>;
}

/// How a call goes while hybrid mode is on.
pub(crate) enum Gate {
    /// As without hybrid mode.
    Pass,
    /// Held (behaviour 51).
    Hold,
}

/// Whether the current call runs held.
pub(crate) fn holding() -> bool {
    HOLD.try_with(|_| ()).is_ok()
}

/// Runs `call` as `gate` says; a held call's answer names what it held (behaviour 53).
pub(crate) async fn held<F>(gate: Gate, call: F) -> Result<rmcp::model::CallToolResponse, McpError>
where
    F: std::future::Future<Output = Result<rmcp::model::CallToolResponse, McpError>>,
{
    let Gate::Hold = gate else {
        return call.await;
    };
    let cell = Arc::new(Mutex::new(Held::default()));
    let result = HOLD.scope(cell.clone(), call).await;
    let held = std::mem::take(&mut *cell.lock().unwrap_or_else(|e| e.into_inner()));
    let Some(set) = held.set else {
        return result;
    };
    result.map(|response| match response {
        rmcp::model::CallToolResponse::Complete(mut r) => {
            let note = format!(
                "Hybrid mode is on: nothing was written. The change is held for review in change set {set} ({}); the person accepts or rejects it in Change Sets.",
                held.files.join(", ")
            );
            r.meta.get_or_insert_with(Default::default).0.insert(
                HELD_META.to_owned(),
                json!({"change_set": set, "files": held.files, "note": note}),
            );
            r.content.push(rmcp::model::ContentBlock::text(note));
            rmcp::model::CallToolResponse::Complete(r)
        }
        other => other,
    })
}

/// The refusal of a held call that would change what a change set cannot hold (v7 behaviour
/// 64): nothing was written or held.
pub(crate) fn not_held(what: &str) -> McpError {
    refused(format!(
        "{what} cannot be held for review while hybrid mode is on; nothing was written or held"
    ))
}

fn refused(why: String) -> McpError {
    McpError::invalid_params(format!("refused: hybrid_mode: {why}"), None)
}

impl IdeServer {
    /// The person's switch for this server's settings folder (behaviour 49); never on without
    /// a grant file.
    pub(crate) fn hybrid(&self) -> Option<Hybrid> {
        self.permissions
            .file
            .as_deref()
            .and_then(hybrid_mode::state)
    }

    /// Decides a call of `tool` with `args` before it runs (behaviour 50).
    pub(crate) fn hybrid_gate(
        &self,
        tool: &str,
        args: Option<&Map<String, Value>>,
    ) -> Result<Gate, McpError> {
        let Some(hybrid) = self.hybrid() else {
            return Ok(Gate::Pass);
        };
        if HELD_TOOLS.contains(&tool) {
            return Ok(Gate::Hold);
        }
        let Some(row) = effects::effect(tool) else {
            return Ok(Gate::Pass);
        };
        if !crate::control::changes(tool, args)
            || tool == "hybrid_mode_set"
            || crate::control::STOP_TOOLS.contains(&tool)
            || row.checks.contains(&Check::OwnRecords)
        {
            return Ok(Gate::Pass);
        }
        let blocked: Vec<&str> = row
            .changes
            .iter()
            .filter(|c| match c {
                Change::Ide | Change::Database | Change::Network => false,
                Change::Processes => !hybrid.allow_runs,
                _ => true,
            })
            .map(|c| c.name())
            .collect();
        if blocked.is_empty() {
            return Ok(Gate::Pass);
        }
        Err(refused(format!(
            "`{tool}` would change {} without the person's review while hybrid mode is on; propose files with change_set_edit, or use replace_text_in_file or apply_patch, whose writes are held for review. The person accepts in Change Sets or turns hybrid mode off.",
            blocked.join(" and ")
        )))
    }

    /// The MCP client of the call and its session, as a held set's events name it (behaviour
    /// 52).
    pub(crate) fn caller_with_session(&self) -> (String, Option<String>) {
        let session = self
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .history
            .as_ref()
            .map(|h| h.id().to_owned());
        (self.client_name(), session)
    }

    /// The newest held set of `agent` with pending files that holds none of `paths` as applied,
    /// rejected or undone (behaviour 52).
    fn find_held(&self, agent: &str, paths: &[&str]) -> Option<ChangeSet> {
        let root = self.canonical_root().ok()?;
        self.set_store().list().into_iter().rev().find(|s| {
            s.name == HELD_SET
                && Path::new(&s.root) == root
                && s.meta.agent == agent
                && s.has_pending()
                && paths
                    .iter()
                    .all(|p| s.file(p).is_none_or(|f| f.status == FileStatus::Pending))
        })
    }

    /// The agent's view of `file` in a held call: its pending text in the agent's held set
    /// (behaviour 51); `None` outside a held call or when the set does not hold it.
    pub(crate) fn held_text(&self, file: &Path) -> Option<Result<String, McpError>> {
        if !holding() {
            return None;
        }
        let rel = self.project_path(file)?;
        let agent = masked_meta(None, &self.client_name(), None, None).agent;
        let set = self.find_held(&agent, &[&rel])?;
        let f = set.file(&rel)?;
        Some(f.proposed.clone().ok_or_else(|| {
            McpError::invalid_params(
                format!("{rel} is proposed for deletion in your held set {}", set.id),
                None,
            )
        }))
    }

    /// A file only the agent's held set holds, for a held call (v7 behaviour 63).
    pub(crate) fn held_new_file(&self, relative: &str) -> Option<PathBuf> {
        if !holding() {
            return None;
        }
        let (_, file) = self.set_file_path(relative).ok()?;
        self.held_text(&file)?.ok()?;
        Some(file)
    }

    /// The agent's view of a plain file a held call deletes or renames (v7 behaviour 63); a
    /// folder, a link or a file that is not text cannot be held.
    pub(crate) fn held_plain_text(&self, file: &Path) -> Result<String, McpError> {
        let plain = file.symlink_metadata().is_ok_and(|m| m.is_file());
        let pending = self.held_text(file).is_some();
        if !plain && !pending {
            return Err(not_held(&format!(
                "{}, not a plain file,",
                self.shown_path(file)
            )));
        }
        self.read_document(file)
            .map_err(|_| not_held(&format!("{}, not a text file,", self.shown_path(file))))
    }

    /// `file` relative to the workspace when it is a project file a set can hold.
    pub(crate) fn project_path(&self, file: &Path) -> Option<String> {
        let root = self.canonical_root().ok()?;
        let rel = super::collect::relative(&root, file)?;
        change_set::check_path(&rel).ok()
    }

    /// Holds what a held tool would write (behaviours 51 and 52): each `(file, text read, new
    /// text)` becomes a pending file of the agent's held set, all or nothing.
    pub(crate) async fn hold_writes(
        &self,
        writes: Vec<(PathBuf, String, String)>,
    ) -> Result<(), McpError> {
        let writes = writes
            .into_iter()
            .map(|(f, old, new)| (f, Some(old), Some(new)))
            .collect();
        self.hold_files(writes).await
    }

    /// [`Self::hold_writes`] for files a tool creates (text read `None`) or deletes (new text
    /// `None`) as well (v7 behaviour 63).
    pub(crate) async fn hold_files(&self, writes: Vec<Written>) -> Result<(), McpError> {
        let Ok(cell) = HOLD.try_with(Arc::clone) else {
            return Err(McpError::internal_error("not a held call", None));
        };
        let tool = CALL.try_with(|c| c.tool.clone()).unwrap_or_default();
        let _one = SETS.lock().await;
        let mut items = Vec::new();
        for (file, old, new) in writes {
            if old == new {
                continue;
            }
            let too_large = [&old, &new]
                .iter()
                .any(|t| t.as_ref().is_some_and(|t| t.len() > MAX_TEXT_BYTES));
            if too_large {
                return Err(not_held(&format!(
                    "{}, larger than 2 MiB,",
                    self.shown_path(&file)
                )));
            }
            let Some(rel) = self.project_path(&file) else {
                return Err(refused(format!(
                    "{} is not a project file a change set can hold; nothing was held",
                    self.shown_path(&file)
                )));
            };
            if self.secret_family(&rel).is_some() {
                return Err(refused(format!(
                    "{rel} commonly holds secrets, so its text is not copied into a change set; nothing was held"
                )));
            }
            items.push((rel, file, old, new));
        }
        if items.is_empty() {
            return Ok(());
        }
        let (client, session) = self.caller_with_session();
        let meta = masked_meta(None, &client, None, None);
        let paths: Vec<&str> = items.iter().map(|i| i.0.as_str()).collect();
        let mut set = match self.find_held(&meta.agent, &paths) {
            Some(s) => s,
            None => ChangeSet::new(
                HELD_SET,
                &self.canonical_root()?.to_string_lossy(),
                meta,
                self.worktree_of(),
            ),
        };
        for (rel, file, old, new) in &items {
            let current = self.read_shown(file).ok();
            let pending = set
                .file(rel)
                .filter(|f| f.status == FileStatus::Pending)
                .map(|f| (f.base.is_none(), f.proposed.clone()));
            let view = match &pending {
                Some((_, proposed)) => proposed.clone(),
                None => current.clone(),
            };
            if view != *old {
                return Err(refused(format!(
                    "{rel} changed since the tool read it; nothing was held"
                )));
            }
            match new {
                // Deleting a file the set itself would create drops it from the set.
                None if pending.as_ref().is_some_and(|(created, _)| *created) => {
                    set.files.retain(|f| f.path != *rel);
                }
                None => {
                    set.propose(rel, current, Edit::Delete).map_err(set_error)?;
                }
                Some(text) => {
                    set.propose(rel, current, Edit::Text(text.clone()))
                        .map_err(set_error)?;
                }
            }
        }
        let rels: Vec<String> = items.into_iter().map(|i| i.0).collect();
        let by = match &session {
            Some(s) => format!("{client} (session {s})"),
            None => client,
        };
        set.note(&format!("hold {tool}"), &by, rels.clone());
        let store = self.set_store();
        if set.id.is_empty() {
            store.make_room().map_err(set_error)?;
            store.create(&mut set).map_err(set_error)?;
        } else {
            store.save(&set).map_err(set_error)?;
        }
        super::note_set(&set.id, "hold", &rels);
        let mut held = cell.lock().unwrap_or_else(|e| e.into_inner());
        held.set = Some(set.id);
        for r in rels {
            if !held.files.contains(&r) {
                held.files.push(r);
            }
        }
        Ok(())
    }
}

/// Arguments of `hybrid_mode_set`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct HybridModeSetArgs {
    /// true turns hybrid mode on; false asks the person to turn it off.
    pub on: bool,
}

fn answer(hybrid: Option<&Hybrid>) -> Value {
    json!({
        "on": hybrid.is_some(),
        "since": hybrid.map(|h| h.since),
        "by": hybrid.map(|h| h.by.clone()),
        "allow_runs": hybrid.is_some_and(|h| h.allow_runs),
        "held_tools": HELD_TOOLS,
    })
}

#[tool_router(router = hybrid_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Whether hybrid mode is on: while it is, nothing an agent writes reaches the disk before the person accepts it. Returns `on`, `since` (seconds since 1970), `by`, `allow_runs` (tools that run processes still run) and `held_tools`, whose writes are held as pending files of the agent's change set `Held for review` instead of being written; other tools that change files, Git, settings or remote hosts are refused while it is on. Read only."
    )]
    async fn hybrid_mode(&self) -> Result<CallToolResult, McpError> {
        json_result(answer(self.hybrid().as_ref()))
    }

    #[tool(
        description = "Turn hybrid mode on (`on: true`, needs the `settings` right) or ask the person to turn it off (`on: false`: the Ferris IDEA window asks for this call only; without a window or an answer it is refused). Whether tools that run processes still run is the person's choice in the window. Returns the switch as hybrid_mode does."
    )]
    async fn hybrid_mode_set(
        &self,
        Parameters(args): Parameters<HybridModeSetArgs>,
    ) -> Result<CallToolResult, McpError> {
        let Some(grant) = self.permissions.file.clone() else {
            return Err(McpError::invalid_params(
                "no settings folder is known, so hybrid mode cannot be kept",
                None,
            ));
        };
        let by = format!("mcp:{}", self.client_name());
        if args.on {
            self.require(ferris_idea_core::Grant::Settings).await?;
            let on = hybrid_mode::turn_on(&grant, &by, unix_time(), None)
                .map_err(|e| McpError::internal_error(e, None))?;
            return json_result(answer(Some(&on)));
        }
        if self.hybrid().is_none() {
            return json_result(answer(None));
        }
        let meaning =
            "turn hybrid mode off: what agents write reaches the disk again without your review";
        match self
            .ask_user(
                "hybrid-mode-off",
                "hybrid-mode",
                meaning,
                crate::window::Scope::ThisCall,
            )
            .await
        {
            Asked::Once | Asked::Always => {
                hybrid_mode::turn_off(&grant, &format!("{by}, allowed in the window"), unix_time())
                    .map_err(|e| McpError::internal_error(e, None))?;
                json_result(answer(None))
            }
            Asked::Denied => Err(McpError::invalid_params(
                "denied: the person kept hybrid mode on",
                None,
            )),
            Asked::Unanswered(why) => Err(McpError::invalid_params(
                format!(
                    "refused: turning hybrid mode off is the person's decision in the Ferris IDEA window; {}",
                    if why.is_empty() {
                        "no window asked"
                    } else {
                        why
                    }
                ),
                None,
            )),
        }
    }
}
