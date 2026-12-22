//! The tool `git_undo` (`SPEC-0389` behaviours 21 to 24, 62 to 64): the journal of Git actions,
//! undo and redo of an entry. A dry run by default; with `vcs-write` an agent takes back its own
//! newest work, with `vcs-history` also what rewrites more, and never what somebody else did.
//! Its own tool router and rows ([`TOOL_EFFECTS`]): `build.rs` finds them (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_vcs::{Actor, GitError, Repo};

use crate::effects::{Change, Dry, Reach, ToolEffect, VCS_HISTORY, VCS_WRITE, tool};
use crate::{IdeServer, json_result, vcs_error};

/// The row of `git_undo` in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("git_undo", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE, VCS_HISTORY]),
];

/// Its way with open files (`SPEC-0220` behaviour 11): it moves the working tree as a whole.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "git_undo",
    "the working tree by Git, after refusing files with unsaved edits",
)];

/// The group of `git_undo` (`SPEC-0006` v58 behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("git_undo", crate::groups::Group::Vcs)];

/// Branch names and commit messages come from the repository (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("git_undo", &[crate::untrusted::Source::Git])];

/// `git_undo` split into one capability per operation (`SPEC-0361` v3 behaviours 25, 28).
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = &[
    crate::capabilities::split("git_undo", "action", &[
        crate::capabilities::bound("list", None, &[], Dry::None, &[Reach::Process], &[]),
        crate::capabilities::bound("undo", Some("undo"), &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE, VCS_HISTORY]),
        crate::capabilities::bound("redo", Some("redo"), &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE, VCS_HISTORY]),
    ]),
];

/// Most entries one call lists.
const MAX_ROWS: usize = 100;

/// Arguments of `git_undo`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GitUndoArgs {
    /// Omitted: list the journal. `undo` takes an entry back, `redo` makes an undone one again.
    pub action: Option<String>,
    /// The entry's `id`; default: your newest entry that is left to undo or redo.
    pub entry: Option<u64>,
    /// Entries to list, newest first (default 20, at most 100).
    pub limit: Option<usize>,
    /// Dry run (default true): says what would move, or why not.
    pub dry_run: Option<bool>,
}

impl IdeServer {
    /// Who the journal of Git actions names for this call (`SPEC-0389` behaviour 19): the MCP
    /// client and its session, one name for as long as the session lasts.
    pub(crate) fn actor(&self) -> Actor {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let (agent, history) = self.caller_with_session();
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let id = session.journal.get_or_insert_with(|| {
            history.unwrap_or_else(|| {
                let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let now = ferris_idea_vcs::change_set::now_ms();
                format!("{now}-{}-{n}", std::process::id())
            })
        });
        Actor {
            agent: Some(crate::change_sets::masked_agent(&agent)),
            session: Some(id.clone()),
            ..Actor::default()
        }
    }

    /// Runs `step` on the workspace's repository, as this call's actor, off the async runtime.
    async fn in_repo<T: Send + 'static>(
        &self,
        step: impl FnOnce(&Repo) -> Result<T, GitError> + Send + 'static,
    ) -> Result<T, McpError> {
        let (root, actor) = (self.workspace.root().to_path_buf(), self.actor());
        tokio::task::spawn_blocking(move || {
            let mut repo = Repo::discover(&root)?;
            repo.set_actor(actor);
            step(&repo)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(vcs_error)
    }
}

#[tool_router(router = git_undo_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The journal of Git actions made in Ferris IDEA (commit, amend, switch, branch create/delete), with exact undo and redo. Without `action`: the entries, newest first, with who, references moved, `undone`, and `refused` (why neither undo nor redo is possible now). `undo`/`redo` with `entry` (default: your newest) moves references, HEAD, index and files back exactly, or refuses and changes nothing, e.g. when a branch or file changed since. Undoing a commit keeps its changes staged and returns its message. You can only take back your own entries. Dry run by default: names what moves and `needs_history`; dry_run=false needs `vcs-write`, and `vcs-history` too when `needs_history` says why. Refused while a file it changes has unsaved edits."
    )]
    pub(crate) async fn git_undo(
        &self,
        Parameters(args): Parameters<GitUndoArgs>,
    ) -> Result<CallToolResult, McpError> {
        let redo = match args.action.as_deref() {
            None => {
                let limit = args.limit.unwrap_or(20).clamp(1, MAX_ROWS);
                let rows = self.in_repo(move |r| r.journal_rows(limit)).await?;
                return json_result(json!({ "entries": rows }));
            }
            Some("undo") => false,
            Some("redo") => true,
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("unknown action `{other}`: undo or redo"),
                    None,
                ));
            }
        };
        let (plan, root) = self
            .in_repo(move |r| {
                let id = match args
                    .entry
                    .map_or_else(|| r.next_entry(redo), |id| Ok(Some(id)))?
                {
                    Some(id) => id,
                    None => {
                        let what = if redo { "redo" } else { "undo" };
                        return Err(GitError::Rejected(format!(
                            "you have nothing to {what} in this session"
                        )));
                    }
                };
                let plan = if redo {
                    r.redo(id, true)
                } else {
                    r.undo(id, true)
                }?;
                Ok((plan, r.workdir().map(std::path::Path::to_path_buf)))
            })
            .await?;
        if args.dry_run.unwrap_or(true) {
            return json_result(plan);
        }
        let history = plan.needs_history.is_some();
        self.require_vcs(history).await?;
        let root = root.unwrap_or_else(|| self.workspace.root().to_path_buf());
        let files: Vec<_> = plan.files.iter().map(|f| root.join(f)).collect();
        self.refuse_unsaved(files.iter().map(std::path::PathBuf::as_path))?;
        // Checked again as a whole: what changed since the question is refused.
        let id = plan.entry.id;
        json_result(
            self.in_repo(move |r| r.undo_granted(id, redo, history))
                .await?,
        )
    }
}
