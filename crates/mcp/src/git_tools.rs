//! The Git tools of the MCP server for history and remotes: merge, stash, commit actions, cherry-pick,
//! rebase, fetch, clone, pull, push and branches. Moved out of `lib.rs` without a change
//! (ROADMAP M8.8).

use crate::*;

use crate::capabilities::{Split, bound, split};
use crate::effects::{Change as C, Dry, REMOTE, Reach as R, VCS_HISTORY, VCS_WRITE};

/// What the changing Git operations change.
const CHANGES: &[C] = &[C::Files, C::Repository];
/// What every Git operation reaches: the `git` program.
const GIT: &[R] = &[R::Process];

/// The tools of this module split into one capability per operation (`SPEC-0361` v3 behaviours
/// 25, 28). The reading values check no right, as the tools' code decides; the window-only
/// entries of `git_commit_action` are refused by the tool and are no capability.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[Split] = &[
    split("git_branch_action", "action", &[
        bound("delete", Some("delete"), CHANGES, Dry::DryRun(true), GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("rename", Some("rename"), CHANGES, Dry::DryRun(true), GIT, &[VCS_WRITE]),
        bound("checkout_revision", Some("checkout_revision"), CHANGES, Dry::DryRun(true), GIT, &[VCS_WRITE]),
        bound("checkout_and_rebase", Some("checkout_and_rebase"), CHANGES, Dry::DryRun(true), GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("is_merged", Some("is_merged"), &[], Dry::None, GIT, &[]),
        bound("compare", Some("compare"), &[], Dry::None, GIT, &[]),
        bound("diff_worktree", Some("diff-worktree"), &[], Dry::None, GIT, &[]),
    ]),
    split("git_commit_action", "action", &[
        bound("menu", None, &[], Dry::None, GIT, &[]),
        bound("show_repository", Some("show-repository"), &[], Dry::None, GIT, &[]),
        bound("compare_local", Some("compare-local"), &[], Dry::None, GIT, &[]),
        bound("copy_patch", Some("copy-patch"), &[], Dry::None, GIT, &[]),
        bound("cherry_pick", Some("cherry-pick"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
        bound("checkout", Some("checkout"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
        bound("reset", Some("reset"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("revert", Some("revert"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
        bound("undo", Some("undo"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("edit_message", Some("edit-message"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("fixup", Some("fixup"), CHANGES, Dry::DryRun(true), GIT, &[VCS_WRITE]),
        bound("squash", Some("squash"), CHANGES, Dry::DryRun(true), GIT, &[VCS_WRITE]),
        bound("drop", Some("drop"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("push_up_to", Some("push-up-to"), &[C::Repository], Dry::None, &[R::Process, R::Network], &[REMOTE, VCS_WRITE]),
        bound("new_branch", Some("new-branch"), &[C::Repository], Dry::None, GIT, &[VCS_WRITE]),
        bound("new_tag", Some("new-tag"), &[C::Repository], Dry::None, GIT, &[VCS_WRITE]),
    ]),
    split("git_rebase", "action", &[
        bound("onto", None, CHANGES, Dry::DryRun(true), GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("continue", Some("continue"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("abort", Some("abort"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
        bound("skip", Some("skip"), CHANGES, Dry::None, GIT, &[VCS_HISTORY, VCS_WRITE]),
    ]),
    split("git_stash", "action", &[
        bound("list", Some("list"), &[], Dry::None, GIT, &[]),
        bound("show", Some("show"), &[], Dry::None, GIT, &[]),
        bound("push", Some("push"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
        bound("apply", Some("apply"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
        bound("pop", Some("pop"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
        bound("drop", Some("drop"), CHANGES, Dry::None, GIT, &[VCS_WRITE]),
    ]),
];

/// Arguments of `git_branch_action`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitBranchActionArgs {
    /// `delete` (merged into HEAD), `rename` (to `new_name`), `checkout_revision` (detached),
    /// `checkout_and_rebase` (`name` onto `onto`), `is_merged`, `compare` (commits `ahead` and
    /// `behind` of HEAD) or `diff-worktree` (with `path` its diff rows).
    pub action: String,
    /// Branch, tag or revision.
    pub name: String,
    /// New name for `rename`.
    #[serde(default)]
    pub new_name: Option<String>,
    /// Base for `checkout_and_rebase` (default: the current branch).
    #[serde(default)]
    pub onto: Option<String>,
    /// For `diff-worktree`: the diff rows of this file (branch left, working copy right) instead
    /// of the changed files.
    #[serde(default)]
    pub path: Option<String>,
    /// Dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments of `git_branch_favorite`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitBranchFavoriteArgs {
    /// Branch name as `git_branches` lists it (`main`, `feature/x`, `origin/main`).
    pub name: String,
    /// `true` marks, `false` unmarks; left out, the mark is toggled.
    #[serde(default)]
    pub favorite: Option<bool>,
    /// The remote-tracking branch `name` (default: the local one when it exists).
    #[serde(default)]
    pub remote: Option<bool>,
}

/// Arguments of `git_switch_branch`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitSwitchBranchArgs {
    /// Local branch to switch to.
    pub name: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Stash local changes in the way and bring them back after (needs dry_run=false).
    #[serde(default)]
    pub smart: Option<bool>,
}

/// Arguments of `git_merge`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitMergeArgs {
    /// Branch or revision to merge into the current branch.
    pub source: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Let a conflicting merge stop for `git_conflicts` and `git_rebase` continue/abort (needs
    /// dry_run=false).
    #[serde(default)]
    pub allow_conflicts: Option<bool>,
    /// Put local changes aside and back after the merge (implies allow_conflicts; needs
    /// dry_run=false).
    #[serde(default)]
    pub smart: Option<bool>,
}

/// Arguments of `git_stash`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitStashArgs {
    /// `list` (default), `push`, `apply`, `pop`, `drop` or `show` (the files a stash changes).
    #[serde(default)]
    pub action: Option<String>,
    /// Stash position for `apply`, `pop`, `drop` and `show` (0 is the newest; default 0).
    #[serde(default)]
    pub index: Option<usize>,
    /// Message of a new stash (`push`).
    #[serde(default)]
    pub message: Option<String>,
    /// Stash untracked files too (`push`, default false).
    #[serde(default)]
    pub include_untracked: Option<bool>,
    /// Leave the staged changes in the index (`push`, default false).
    #[serde(default)]
    pub keep_index: Option<bool>,
}

/// Arguments of `git_commit_action` (`SPEC-0086` v7 behaviour 13).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitCommitActionArgs {
    /// The commit (hash, branch, tag or other revision).
    pub commit: String,
    /// copy-patch, cherry-pick, checkout, show-repository, compare-local, reset, revert, undo,
    /// edit-message, fixup, squash, drop, push-up-to, new-branch, new-tag. Omit to list them with
    /// their state.
    #[serde(default)]
    pub action: Option<String>,
    /// `show-repository`: the file's text at the commit; `compare-local`: its diff rows (commit
    /// left, working copy right).
    #[serde(default)]
    pub path: Option<String>,
    /// For `fixup` and `squash`: the files to commit (repository-relative).
    #[serde(default)]
    pub paths: Option<Vec<String>>,
    /// For `fixup` and `squash`: dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
    /// For `reset`: soft, mixed (default), hard or keep.
    #[serde(default)]
    pub mode: Option<String>,
    /// For `new-branch` and `new-tag`: the name; for `push-up-to`: the remote branch (default:
    /// the current branch's name).
    #[serde(default)]
    pub name: Option<String>,
    /// For `edit-message`: the new message.
    #[serde(default)]
    pub message: Option<String>,
}

/// Arguments of `git_cherry_pick`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitCherryPickArgs {
    /// Commit to apply onto the current branch (hash, branch or other revision).
    pub rev: String,
    /// Dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments of `git_rebase`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitRebaseArgs {
    /// Branch or revision to replay the current branch onto; omit with `action`.
    #[serde(default)]
    pub onto: Option<String>,
    /// `continue`, `abort` or `skip` the stopped rebase, cherry-pick or merge instead of starting
    /// one (`skip` only for a rebase or cherry-pick).
    #[serde(default)]
    pub action: Option<String>,
    /// Dry run (default true; ignored with `action`).
    #[serde(default)]
    pub dry_run: Option<bool>,
    /// Interactive rebase (`SPEC-0145`): the dry run returns the todo list, oldest first; with
    /// `todo` and dry_run=false it runs.
    #[serde(default)]
    pub interactive: Option<bool>,
    /// The commits since `onto` in the new order, each once, with an action.
    #[serde(default)]
    pub todo: Option<Vec<RebaseTodoArg>>,
}

/// Arguments of `git_fetch`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitFetchArgs {
    /// Remote to fetch (default: all remotes; required with `vault`).
    pub remote: Option<String>,
    /// Vault handle (`vlt_…`, use `git`), see the description (`SPEC-0353` behaviour 12c).
    #[serde(default)]
    pub vault: Option<String>,
}

/// Arguments of `clone_repository`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CloneRepositoryArgs {
    /// The repository's address: `https://host/path` or `ssh://host/path` / `user@host:path`,
    /// never with a password or token.
    pub url: String,
    /// The folder the clone goes in (absolute): the workspace's parent folder (default) or a
    /// folder inside the workspace.
    pub location: Option<String>,
    /// The new folder's name (default: the repository's name).
    pub name: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Seconds before the clone is ended (default 600, at most 3600).
    pub timeout_s: Option<u64>,
    /// A vault handle (`vlt_…`, use `git`) for the HTTPS password; asked of the person first, never
    /// shown to you nor kept in the clone (`SPEC-0353` behaviour 12d).
    #[serde(default)]
    pub vault: Option<String>,
}

/// Arguments of `new_project`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct NewProjectArgs {
    /// The new project folder's name.
    pub name: String,
    /// The folder it goes in (absolute): the workspace's parent folder (default) or a folder
    /// inside the workspace.
    pub location: Option<String>,
    /// Run `git init` in it (default false).
    pub git_init: Option<bool>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `git_pull`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitPullArgs {
    /// Only preview the merge against the last fetched upstream, without network (default true).
    pub dry_run: Option<bool>,
    /// Rebase onto the upstream instead of merging, stashing local changes around it (default
    /// false).
    pub rebase: Option<bool>,
    /// Reset the branch to its upstream instead, giving up its own commits (listed in `dropped`),
    /// keeping local changes (default false). The dry run lists them as of the last fetch.
    #[serde(default)]
    pub reset: Option<bool>,
    /// Vault handle (`vlt_…`, use `git`), see the description (`SPEC-0353` behaviour 12c).
    #[serde(default)]
    pub vault: Option<String>,
}

/// Arguments of `git_push`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GitPushArgs {
    /// Local branch (default: the current one).
    pub branch: Option<String>,
    /// Remote (default: the branch's upstream remote, else `origin`).
    pub remote: Option<String>,
    /// Record the pushed branch as upstream.
    pub set_upstream: Option<bool>,
    /// Overwrite the remote branch only if it still points at this commit (no plain force push).
    pub force_with_lease: Option<String>,
    /// Only list the commits that would be sent, without network (default true).
    pub dry_run: Option<bool>,
    /// Branch name on the remote (default: the local name); current branch only.
    pub target: Option<String>,
    /// Also push the tags on the pushed history; current branch only.
    pub tags: Option<bool>,
    /// Vault handle (`vlt_…`, use `git`), see the description (`SPEC-0353` behaviour 12c).
    #[serde(default)]
    pub vault: Option<String>,
}

/// Arguments of `merge_three_way`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MergeThreeWayArgs {
    /// Common ancestor text.
    pub base: String,
    /// Our version.
    pub ours: String,
    /// Their version.
    pub theirs: String,
    /// Marker style: `merge` (default) or `diff3`.
    pub style: Option<String>,
    /// Labels after the markers: ours, base, theirs (default `ours`, `base`, `theirs`).
    pub labels: Option<[String; 3]>,
    /// Resolve simple conflicts word by word before writing the text (default false).
    #[serde(default)]
    pub resolve_simple: Option<bool>,
}

/// One line of an interactive rebase.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RebaseTodoArg {
    /// `pick`, `reword`, `squash`, `fixup` or `drop`.
    pub action: String,
    /// Commit id (full, as the dry run returns it).
    pub id: String,
    /// New message for `reword`.
    #[serde(default)]
    pub message: Option<String>,
}

#[tool_router(router = git_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Three-way merge of texts (base, ours, theirs) as a merge editor sees it: chunks with their lines, the number of conflicts and the merged text with Git-style conflict markers (style merge or diff3). Chunk kinds: stable, ours, theirs, both, conflict."
    )]
    pub(crate) async fn merge_three_way(
        &self,
        Parameters(args): Parameters<MergeThreeWayArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (mut merge, style) = match args.style.as_deref().unwrap_or("merge") {
            "merge" => (
                ferris_idea_vcs::Merge3::new(&args.base, &args.ours, &args.theirs),
                ferris_idea_vcs::MarkerStyle::Merge,
            ),
            "diff3" => (
                ferris_idea_vcs::Merge3::untrimmed(&args.base, &args.ours, &args.theirs),
                ferris_idea_vcs::MarkerStyle::Diff3,
            ),
            other => {
                return Err(McpError::invalid_params(
                    format!("style must be merge or diff3, not {other}"),
                    None,
                ));
            }
        };
        let labels = match args.labels {
            Some([ours, base, theirs]) => ferris_idea_vcs::Labels { ours, base, theirs },
            None => ferris_idea_vcs::Labels::default(),
        };
        let resolved_simple = if args.resolve_simple.unwrap_or(false) {
            merge.resolve_simple()
        } else {
            0
        };
        json_result(serde_json::json!({
            "chunks": merge.chunks,
            "conflicts": merge.open_conflicts(),
            "simple_conflicts": merge.simple_conflicts(),
            "resolved_simple": resolved_simple,
            "text": merge.text(&labels, style),
        }))
    }

    /// The right to change the repository and, with `history`, the one to rewrite a branch
    /// (`SPEC-0053` v16 behaviour 6).
    pub(crate) async fn require_vcs(&self, history: bool) -> Result<(), McpError> {
        self.require(ferris_idea_core::Grant::VcsWrite).await?;
        if history {
            self.require(ferris_idea_core::Grant::VcsHistory).await?;
        }
        Ok(())
    }

    #[tool(
        description = "Merge a branch or revision into the current branch: up-to-date, fast-forward or a merge commit; refuses (listing paths) on merge conflicts or local changes in the way. Dry run by default: reports kind, changes and conflicts without writing anything. With dry_run=false, allow_conflicts=true runs `git merge` and lets a conflicting merge stop for git_conflicts / git_resolve_conflict and git_rebase continue or abort; smart=true also puts local changes in the way aside in a stash and brings them back once the merge is done (result: outcome and stash)."
    )]
    pub(crate) async fn git_merge(
        &self,
        Parameters(args): Parameters<GitMergeArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Changing the repository needs the user-granted right (SPEC-0053 v4 behaviour 6).
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::VcsWrite).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        let dry_run = args.dry_run.unwrap_or(true);
        let smart = args.smart.unwrap_or(false);
        if dry_run || !(smart || args.allow_conflicts.unwrap_or(false)) {
            let repo = self.repo()?;
            return json_result(repo.merge(&args.source, dry_run).map_err(vcs_error)?);
        }
        let root = self.workspace.root().to_path_buf();
        let actor = self.actor();
        tokio::task::spawn_blocking(move || {
            let mut repo = ferris_idea_vcs::Repo::discover(&root).map_err(vcs_error)?;
            repo.set_actor(actor);
            if smart {
                json_result(repo.smart_merge(&args.source).map_err(vcs_error)?)
            } else {
                json_result(repo.merge_stopping(&args.source).map_err(vcs_error)?)
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "Git stashes: `list` them (newest first, also reports a stopped rebase, cherry-pick or merge), `push` the local changes, `apply` or `pop` a stash (pop drops it when it applied without conflicts) or `drop` it, or `show` the files a stash changes with their text before and in the stash. Returns Git's message, files left with conflicts and the stash list afterwards. Push options: optionally with untracked files, a message and keep_index to leave the staged changes in the index."
    )]
    pub(crate) async fn git_stash(
        &self,
        Parameters(args): Parameters<GitStashArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Changing the repository needs the user-granted right (SPEC-0053 v4 behaviour 6).
        if !matches!(args.action.as_deref().unwrap_or("list"), "list" | "show") {
            self.require(ferris_idea_core::Grant::VcsWrite).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        let root = self.workspace.root().to_path_buf();
        let index = args.index.unwrap_or(0);
        let actor = self.actor();
        tokio::task::spawn_blocking(move || {
            let mut repo = ferris_idea_vcs::Repo::discover(&root).map_err(vcs_error)?;
            repo.set_actor(actor);
            let outcome = match args.action.as_deref().unwrap_or("list") {
                "list" => None,
                "push" => Some(repo.stash_push_with(&ferris_idea_vcs::StashOptions {
                    message: args.message.clone(),
                    include_untracked: args.include_untracked.unwrap_or(false),
                    keep_index: args.keep_index.unwrap_or(false),
                })),
                "apply" => Some(repo.stash_apply(index, false)),
                "pop" => Some(repo.stash_apply(index, true)),
                "drop" => Some(repo.stash_drop(index)),
                "show" => {
                    return json_result(serde_json::json!({
                        "index": index,
                        "files": repo.stash_files(index).map_err(vcs_error)?,
                    }));
                }
                other => {
                    return Err(McpError::invalid_params(
                        format!("unknown action `{other}` (list, push, apply, pop, drop, show)"),
                        None,
                    ));
                }
            }
            .transpose()
            .map_err(vcs_error)?;
            json_result(serde_json::json!({
                "outcome": outcome,
                "stashes": repo.stashes().map_err(vcs_error)?,
                "in_progress": repo.operation_in_progress(),
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "The Git log's commit menu. Without `action`: the entries for the commit with `enabled` and the disabling `reason`, plus branches at it. Actions: show-repository, compare-local, copy-patch, cherry-pick, checkout (detached), reset (`hard` stashes uncommitted changes first), revert (aborted on conflict), undo, edit-message, fixup/squash (dry run by default), drop, push-up-to, new-branch, new-tag. Disabled entries are refused with the same reason. All but listing and copy-patch need the vcs-write right; reset, undo, edit-message and drop also `vcs-history`; push-up-to also `remote`. Undo entry: latest unpushed commit, changes stay staged."
    )]
    pub(crate) async fn git_commit_action(
        &self,
        Parameters(args): Parameters<GitCommitActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_vcs::CommitAction as A;
        let action = match args.action.as_deref() {
            None => None,
            Some(id) => Some(A::from_id(id).ok_or_else(|| {
                McpError::invalid_params(format!("unknown commit action `{id}`"), None)
            })?),
        };
        // Reading entries and dry runs need no right (SPEC-0086 v8 behaviour 17).
        let reads = |a: A| {
            matches!(a, A::CopyPatch | A::ShowRepository | A::CompareLocal)
                || (matches!(a, A::Fixup | A::SquashInto) && args.dry_run.unwrap_or(true))
        };
        // Replaying or taking away commits rewrites the branch (SPEC-0389 behaviour 63).
        let rewrites = |a: A| matches!(a, A::Reset | A::Undo | A::EditMessage | A::Drop);
        if let Some(a) = action.filter(|a| !reads(*a)) {
            self.require_vcs(rewrites(a)).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        if action == Some(A::PushUpTo) {
            // A push reaches the remote (SPEC-0055, SPEC-0053 v8 behaviour 13).
            self.require(ferris_idea_core::Grant::Remote).await?;
        }
        let (root, actor) = (self.workspace.root().to_path_buf(), self.actor());
        tokio::task::spawn_blocking(move || {
            let mut repo = ferris_idea_vcs::Repo::discover(&root).map_err(vcs_error)?;
            repo.set_actor(actor);
            let commit = args.commit.as_str();
            let Some(action) = action else {
                let facts = repo.commit_facts(commit).map_err(vcs_error)?;
                let info = repo.commit_details(commit).map_err(vcs_error)?.info;
                // The branch pages and the Checkout page (v8): branches at the commit.
                let names = repo
                    .ref_labels()
                    .map_err(vcs_error)?
                    .remove(&info.id)
                    .unwrap_or_default();
                let all = repo.branches().map_err(vcs_error)?.branches;
                let mut branches: Vec<serde_json::Value> = Vec::new();
                let mut checkout: Vec<String> = Vec::new();
                for b in all.iter().filter(|b| !b.current && names.contains(&b.name)) {
                    branches.push(serde_json::json!({ "name": b.name, "remote": b.remote }));
                    if !b.remote {
                        checkout.push(b.name.clone());
                    }
                }
                return json_result(serde_json::json!({
                    "commit": info,
                    "facts": facts,
                    "actions": ferris_idea_vcs::commit_actions(&facts),
                    "branches": branches,
                    "checkout": checkout,
                }));
            };
            repo.check_commit_action(commit, action).map_err(vcs_error)?;
            let need = |v: Option<String>, what: &str| {
                v.filter(|s| !s.trim().is_empty()).ok_or_else(|| {
                    McpError::invalid_params(format!("`{}` needs `{what}`", action.id()), None)
                })
            };
            match action {
                A::CopyPatch => json_result(serde_json::json!({
                    "patch": repo.commit_patch(commit).map_err(vcs_error)?,
                })),
                A::CherryPick => json_result(repo.cherry_pick(commit).map_err(vcs_error)?),
                A::Checkout => json_result(repo.checkout_revision(commit).map_err(vcs_error)?),
                A::Reset => {
                    let mode = match args.mode.as_deref() {
                        None => ferris_idea_vcs::ResetMode::Mixed,
                        Some(m) => ferris_idea_vcs::ResetMode::from_id(m).ok_or_else(|| {
                            McpError::invalid_params(format!("unknown reset mode `{m}`"), None)
                        })?,
                    };
                    json_result(repo.reset_to(commit, mode).map_err(vcs_error)?)
                }
                A::Revert => json_result(repo.revert_commit(commit).map_err(vcs_error)?),
                A::Undo => json_result(repo.undo_commit(commit).map_err(vcs_error)?),
                A::Drop => json_result(repo.drop_commit(commit).map_err(vcs_error)?),
                A::EditMessage => {
                    let message = need(args.message, "message")?;
                    json_result(repo.reword_commit(commit, &message).map_err(vcs_error)?)
                }
                A::NewBranch => {
                    let name = need(args.name, "name")?;
                    json_result(repo.create_branch(&name, Some(commit)).map_err(vcs_error)?)
                }
                A::NewTag => {
                    let name = need(args.name, "name")?;
                    repo.create_tag(&name, commit).map_err(vcs_error)?;
                    json_result(serde_json::json!({ "tag": name, "commit": commit }))
                }
                A::ShowRepository => match args.path {
                    Some(path) => json_result(serde_json::json!({
                        "path": path,
                        "text": repo.text_at(commit, &path).map_err(vcs_error)?,
                    })),
                    None => json_result(serde_json::json!({
                        "files": repo.files_at(commit).map_err(vcs_error)?,
                    })),
                },
                A::CompareLocal => match args.path {
                    Some(path) => {
                        let old = repo
                            .text_at(commit, &path)
                            .map_err(vcs_error)?
                            .unwrap_or_default();
                        let new = repo
                            .workdir()
                            .and_then(|w| std::fs::read_to_string(w.join(&path)).ok())
                            .unwrap_or_default();
                        json_result(serde_json::json!({
                            "path": path,
                            "rows": ferris_idea_vcs::side_by_side(&old, &new),
                        }))
                    }
                    None => json_result(serde_json::json!({
                        "files": repo.changes_against_worktree(commit).map_err(vcs_error)?,
                    })),
                },
                A::Fixup | A::SquashInto => {
                    let paths = args.paths.unwrap_or_default();
                    json_result(
                        repo.commit_fixup(
                            commit,
                            action == A::SquashInto,
                            &paths,
                            args.dry_run.unwrap_or(true),
                        )
                        .map_err(vcs_error)?,
                    )
                }
                A::PushUpTo => {
                    let options = ferris_idea_vcs::PushOptions {
                        target: args.name.filter(|n| !n.trim().is_empty()),
                        up_to: Some(commit.to_owned()),
                        ..ferris_idea_vcs::PushOptions::default()
                    };
                    json_result(
                        repo.push_with(&options, ferris_idea_vcs::REMOTE_TIMEOUT)
                            .map_err(vcs_error)?,
                    )
                }
                A::CopyRevision
                | A::ShowDiff
                | A::RebaseFromHere
                | A::GoToChild
                | A::GoToParent => Err(McpError::invalid_params(
                    format!(
                        "`{}` acts in the window only; use git_log (ids, parents), git_show (diff) or git_rebase with interactive",
                        action.id()
                    ),
                    None,
                )),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "Cherry-pick: apply the change of one commit onto the current branch as a new commit. Stops on conflicts and reports the files (resolve, stage, then `git_rebase` with action continue, or abort). Refused while a rebase, cherry-pick or merge is in progress. Dry run by default: only shows the commit."
    )]
    pub(crate) async fn git_cherry_pick(
        &self,
        Parameters(args): Parameters<GitCherryPickArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Changing the repository needs the user-granted right (SPEC-0053 v4 behaviour 6).
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::VcsWrite).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        let root = self.workspace.root().to_path_buf();
        let actor = self.actor();
        tokio::task::spawn_blocking(move || {
            let mut repo = ferris_idea_vcs::Repo::discover(&root).map_err(vcs_error)?;
            repo.set_actor(actor);
            if args.dry_run.unwrap_or(true) {
                let details = repo.commit_details(&args.rev).map_err(vcs_error)?;
                return json_result(serde_json::json!({ "dry_run": true, "commit": details }));
            }
            json_result(repo.cherry_pick(&args.rev).map_err(vcs_error)?)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "Rebase: replay the current branch's own commits onto another branch or revision, or `continue`/`abort` a stopped rebase, cherry-pick or merge (after resolving and staging the conflicts), or `skip` the commit a rebase or cherry-pick stopped on; finishing brings back changes a smart checkout or merge put aside. Stops on conflicts and reports the files. Dry run by default: lists the commits that would be replayed, oldest first. interactive=true: the dry run returns the todo list (pick each commit, oldest first); send it back reordered with actions pick/reword (with message)/squash/fixup/drop as `todo` and dry_run=false to run it. Rebasing needs `vcs-write` and `vcs-history`; finishing a merge or cherry-pick only `vcs-write`."
    )]
    pub(crate) async fn git_rebase(
        &self,
        Parameters(args): Parameters<GitRebaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Changing the repository needs the user-granted right (SPEC-0053 v4 behaviour 6).
        // A rebase rewrites the branch (SPEC-0389 behaviour 63); finishing or giving up a merge or
        // cherry-pick that stopped does not.
        let rebasing = |repo: &ferris_idea_vcs::Repo| {
            repo.operation_in_progress() == Some(ferris_idea_vcs::Operation::Rebase)
        };
        let history = args.action.is_none() || rebasing(&self.repo()?);
        if args.action.is_some() || !args.dry_run.unwrap_or(true) {
            self.require_vcs(history).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        let root = self.workspace.root().to_path_buf();
        let actor = self.actor();
        tokio::task::spawn_blocking(move || {
            let mut repo = ferris_idea_vcs::Repo::discover(&root).map_err(vcs_error)?;
            repo.set_actor(actor);
            // Looked at again: a rebase may have started while the person was asked.
            if !history && rebasing(&repo) {
                return Err(McpError::invalid_params(
                    "a rebase has started meanwhile: call again",
                    None,
                ));
            }
            match (args.action.as_deref(), args.onto.as_deref()) {
                (Some("continue"), None) => {
                    json_result(repo.continue_operation().map_err(vcs_error)?)
                }
                (Some("abort"), None) => json_result(repo.abort_operation().map_err(vcs_error)?),
                (Some("skip"), None) => json_result(repo.skip_operation().map_err(vcs_error)?),
                (None, Some(onto)) if args.interactive.unwrap_or(false) => {
                    if args.dry_run.unwrap_or(true) {
                        return json_result(serde_json::json!({
                            "dry_run": true,
                            "todo": repo.rebase_todo(onto).map_err(vcs_error)?,
                        }));
                    }
                    let listed = repo.rebase_todo(onto).map_err(vcs_error)?;
                    let mut entries = Vec::new();
                    for t in args.todo.unwrap_or_default() {
                        let action = match t.action.as_str() {
                            "pick" => ferris_idea_vcs::TodoAction::Pick,
                            "reword" => ferris_idea_vcs::TodoAction::Reword,
                            "squash" => ferris_idea_vcs::TodoAction::Squash,
                            "fixup" => ferris_idea_vcs::TodoAction::Fixup,
                            "drop" => ferris_idea_vcs::TodoAction::Drop,
                            other => {
                                return Err(McpError::invalid_params(
                                    format!("unknown todo action `{other}`"),
                                    None,
                                ));
                            }
                        };
                        let known = listed.iter().find(|e| e.id == t.id);
                        entries.push(ferris_idea_vcs::TodoEntry {
                            action,
                            short_id: known.map(|e| e.short_id.clone()).unwrap_or_default(),
                            subject: known.map(|e| e.subject.clone()).unwrap_or_default(),
                            id: t.id,
                            message: t.message,
                        });
                    }
                    json_result(repo.rebase_interactive(onto, &entries).map_err(vcs_error)?)
                }
                (None, Some(onto)) if args.dry_run.unwrap_or(true) => {
                    json_result(serde_json::json!({
                        "dry_run": true,
                        "commits": repo.rebase_preview(onto).map_err(vcs_error)?,
                    }))
                }
                (None, Some(onto)) => json_result(repo.rebase(onto).map_err(vcs_error)?),
                _ => Err(McpError::invalid_params(
                    "give `onto`, or `action` continue, abort or skip",
                    None,
                )),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "What Push would send from the current branch, without network access (as of the last fetch). Fields: branch, remote, whether an upstream is set, the commits the remote lacks, newest first, the files each of them changes (`files`, by commit id, with Git's status letter) and the branches the remote has (`remote_branches`; a target among them is not new)."
    )]
    pub(crate) async fn git_outgoing(&self) -> Result<CallToolResult, McpError> {
        let repo = self.repo()?;
        json_result(repo.outgoing().map_err(vcs_error)?)
    }

    #[tool(
        description = "Git remotes and upstream tracking without network access: remotes with fetch and push URLs; local branches with upstream, commits ahead and behind (as of the last fetch) and whether the upstream is gone."
    )]
    pub(crate) async fn git_remotes(&self) -> Result<CallToolResult, McpError> {
        let repo = self.repo()?;
        json_result(serde_json::json!({
            "remotes": repo.remotes().map_err(vcs_error)?,
            "branches": repo.tracking().map_err(vcs_error)?,
        }))
    }

    #[tool(
        description = "Fetch a remote (default: all) and prune deleted remote branches. No local branch or file changes. Needs the `remote` right. Git never prompts: missing credentials fail at once with auth_required; an SSH remote without a post-quantum key exchange is refused with ssh_refusal; only Git over SSH to Azure DevOps may use a classical one. Logged. `vault` (use `git`: an HTTPS password, or an SSH key without passphrase, which signs once) goes to Git once the person allows it; you never see it. The result's `vault` says whether Git took it. Setting git.ssh.allowClassicKexForAzureDevOps. Result: reported as pq: false with pq_notice."
    )]
    pub(crate) async fn git_fetch(
        &self,
        Parameters(args): Parameters<GitFetchArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Remote).await?;
        self.apply_git_ssh_setting();
        if args.vault.is_some() && args.remote.is_none() {
            return Err(McpError::invalid_params(
                "a vault credential is for one remote: name `remote`",
                None,
            ));
        }
        let session = self
            .git_vault_session(args.vault.as_deref(), args.remote.as_deref(), None, false)
            .await?;
        let auth = session.as_ref().map(network_auth);
        let root = self.workspace.root().to_path_buf();
        let dir = root.clone();
        let remote = args.remote.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            with_auth(ferris_idea_vcs::Repo::discover(&dir)?, auth)
                .fetch(remote.as_deref(), ferris_idea_vcs::REMOTE_TIMEOUT)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(vcs_error)?;
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "git_fetch", "remote": args.remote, "vault": args.vault, "ok": outcome.ok, "pq": outcome.pq}),
        )?;
        vault_result(outcome, session)
    }

    #[tool(
        description = "Clone an HTTPS or SSH address into a new folder next to or inside the workspace. Refused: addresses with credentials, other transports, existing folders; no submodules. Git never prompts: credentials from helper or SSH agent; unknown hosts go into known_hosts first. Dry run unless `dry_run` false: returns the checked address and target without network; a real clone needs the `remote` and `write` rights and removes the folder on failure. The clone is neither opened nor trusted; its files are untrusted data. `vault` (a handle with use `git` and the address's host; https or http to localhost with a password, SSH with a private key) gives this one clone the value once the person allows it; you never see it, the clone never keeps it. The result's `vault` says whether Git took it."
    )]
    pub(crate) async fn clone_repository(
        &self,
        Parameters(args): Parameters<CloneRepositoryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let source = ferris_idea_vcs::check_clone_url_with(&args.url, args.vault.is_some())
            .map_err(|e| McpError::invalid_params(e, None))?;
        // SPEC-0353 v5 behaviour 12d: an address that takes no vault credential is refused before
        // the vault is asked, in a dry run too.
        if args.vault.is_some() {
            crate::window_vault::vault_remote(&source.url)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        }
        let name = args
            .name
            .clone()
            .unwrap_or_else(|| source.folder_name.clone());
        let target = self.new_project_folder(args.location.as_deref(), &name)?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true, "url": source.url, "transport": source.transport,
                "host": source.host, "folder": target, "vault": args.vault,
            }));
        }
        self.require(ferris_idea_core::Grant::Remote).await?;
        self.require(ferris_idea_core::Grant::Write).await?;
        let session = match args.vault.as_deref() {
            Some(handle) => Some(self.vault_git_session(handle, &source.url).await?),
            None => None,
        };
        let auth = session.as_ref().map(network_auth);
        let timeout = std::time::Duration::from_secs(args.timeout_s.unwrap_or(600).clamp(1, 3600));
        let (s, t) = (source.clone(), target.clone());
        let outcome = tokio::task::spawn_blocking(move || {
            let mut steps: Vec<ferris_idea_vcs::CloneProgress> = Vec::new();
            let cancel = std::sync::atomic::AtomicBool::new(false);
            ferris_idea_vcs::clone_repository_with(&s, &t, &cancel, timeout, auth.as_ref(), |p| {
                if steps.last().map(|l| &l.phase) != Some(&p.phase) {
                    steps.push(p);
                }
            })
            .map(|o| (o, steps))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        // The address holds no credentials (checked above), so it may stand in the log; of the
        // vault entry only the handle does.
        self.log(
            self.workspace.root(),
            serde_json::json!({"time": unix_time(), "tool": "clone_repository", "url": source.url,
                               "folder": target, "vault": args.vault, "ok": outcome.is_ok()}),
        )?;
        // The session ends here, removing its socket; its outcome goes into the answer.
        let vault = session.map(|s| s.outcome().label());
        let outcome = match outcome {
            Ok(o) => o,
            Err(e) => {
                let e = vcs_error(e);
                return Err(match vault {
                    Some(v) => McpError::new(e.code, format!("{} (vault: {v})", e.message), e.data),
                    None => e,
                });
            }
        };
        let mut result = serde_json::json!({
            "dry_run": false, "url": source.url, "folder": outcome.0.folder,
            "phases": outcome.1.iter().map(|p| &p.phase).collect::<Vec<_>>(),
        });
        if let Some(v) = vault {
            result["vault"] = v.into();
        }
        json_result(result)
    }

    #[tool(
        description = "New Project: an empty project folder `name` next to the workspace (its parent folder, the default `location`) or inside it, with `git init` when git_init is true. An existing folder is refused. Dry run by default: returns the folder; dry_run=false needs the `write` right. The folder is not opened: the user opens it."
    )]
    pub(crate) async fn new_project(
        &self,
        Parameters(args): Parameters<NewProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let target = self.new_project_folder(args.location.as_deref(), &args.name)?;
        let git = args.git_init.unwrap_or(false);
        if args.dry_run.unwrap_or(true) {
            return json_result(
                serde_json::json!({"dry_run": true, "folder": target, "git_init": git}),
            );
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        let made = ferris_idea_vcs::new_project(&target, git);
        self.log(
            self.workspace.root(),
            serde_json::json!({"time": unix_time(), "tool": "new_project", "folder": target,
                               "git_init": git, "ok": made.is_ok()}),
        )?;
        made.map_err(vcs_error)?;
        json_result(serde_json::json!({"dry_run": false, "folder": target, "git_init": git}))
    }

    #[tool(
        description = "Pull the current branch: fetch, then merge the upstream (fast-forward or merge commit); a conflicting merge is reported, not attempted. `rebase=true` replays own commits onto it (conflicts stop for `git_rebase`); `reset=true` moves the branch to it, dropping own commits (`dropped`), keeping local changes. `info` lists incoming commits and files. Dry run by default: previews offline against the last fetch; dry_run=false needs `remote` and `vcs-write` (`rebase` and `reset` also `vcs-history`) and is logged. `vault` (use `git`: an HTTPS password, or an SSH key without passphrase, which signs once) goes to Git once the person allows it; you never see it. The result's `vault` says whether Git took it."
    )]
    pub(crate) async fn git_pull(
        &self,
        Parameters(args): Parameters<GitPullArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.dry_run.unwrap_or(true) {
            let repo = self.repo()?;
            let current = repo
                .tracking()
                .map_err(vcs_error)?
                .into_iter()
                .find(|t| t.current)
                .ok_or_else(|| McpError::invalid_params("HEAD is not on a branch", None))?;
            let upstream = current.upstream.clone().ok_or_else(|| {
                McpError::invalid_params(format!("branch {} has no upstream", current.branch), None)
            })?;
            if args.reset.unwrap_or(false) {
                let dropped = repo
                    .commits_between(&upstream, "HEAD")
                    .map(|c| {
                        c.into_iter()
                            .map(|c| format!("{} {}", c.short_id, c.summary))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                return json_result(serde_json::json!({
                    "dry_run": true,
                    "upstream": upstream,
                    "reset": true,
                    "dropped": dropped,
                    "note": "as of the last fetch; git_fetch or dry_run=false contacts the remote",
                }));
            }
            if args.rebase.unwrap_or(false) {
                let replayed = repo.rebase_preview(&upstream).map_err(vcs_error)?;
                return json_result(serde_json::json!({
                    "dry_run": true,
                    "upstream": upstream,
                    "behind": current.behind,
                    "rebase": true,
                    "replayed": replayed,
                    "note": "as of the last fetch; git_fetch or dry_run=false contacts the remote",
                }));
            }
            let merge = repo.merge(&upstream, true).map_err(vcs_error)?;
            return json_result(serde_json::json!({
                "dry_run": true,
                "upstream": upstream,
                "behind": current.behind,
                "merge": merge,
                "note": "as of the last fetch; git_fetch or dry_run=false contacts the remote",
            }));
        }
        self.require(ferris_idea_core::Grant::Remote).await?;
        self.apply_git_ssh_setting();
        // Replaying or giving up own commits rewrites the branch (SPEC-0389 behaviour 63).
        let rewrites = args.rebase.unwrap_or(false) || args.reset.unwrap_or(false);
        self.require_vcs(rewrites).await?;
        // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
        // behaviour 9).
        self.refuse_unsaved_under(self.workspace.root())?;
        let session = self
            .git_vault_session(args.vault.as_deref(), None, None, false)
            .await?;
        let auth = session.as_ref().map(network_auth);
        let root = self.workspace.root().to_path_buf();
        let dir = root.clone();
        let rebase = args.rebase.unwrap_or(false);
        let reset = args.reset.unwrap_or(false);
        let actor = self.actor();
        let outcome = tokio::task::spawn_blocking(move || {
            let mut repo = with_auth(ferris_idea_vcs::Repo::discover(&dir)?, auth);
            repo.set_actor(actor);
            if reset {
                repo.reset_to_upstream(false, ferris_idea_vcs::REMOTE_TIMEOUT)
            } else if rebase {
                repo.pull_rebase(false, ferris_idea_vcs::REMOTE_TIMEOUT)
            } else {
                repo.pull(false, ferris_idea_vcs::REMOTE_TIMEOUT)
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(vcs_error)?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "git_pull",
                "upstream": outcome.upstream,
                "fetched": outcome.fetch.ok,
                "merged": outcome.merge.as_ref().map(|m| m.merged),
                "rebased": outcome.rebase.as_ref().map(|r| r.ok),
                "reset": outcome.reset.as_ref().map(|r| r.ok),
                "dropped": outcome.dropped,
                "vault": args.vault,
            }),
        )?;
        vault_result(outcome, session)
    }

    #[tool(
        description = "Push a local branch (default current) to a remote (default its upstream's, else origin). Dry run by default: lists the commits the remote lacks, offline; dry_run=false needs the `remote` right. No plain force push: `force_with_lease` overwrites only if the remote branch still points at the given commit. Rejections return git's reason; missing credentials fail with auth_required. Azure DevOps SSH may report `pq: false`. Logged. `vault` (use `git`: an HTTPS password, or an SSH key without passphrase, which signs once) goes to Git once the person allows it; you never see it. The result's `vault` says whether Git took it."
    )]
    pub(crate) async fn git_push(
        &self,
        Parameters(args): Parameters<GitPushArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.dry_run.unwrap_or(true) {
            let repo = self.repo()?;
            let tracking = repo.tracking().map_err(vcs_error)?;
            let entry = match &args.branch {
                Some(b) => tracking.iter().find(|t| &t.branch == b),
                None => tracking.iter().find(|t| t.current),
            }
            .ok_or_else(|| {
                McpError::invalid_params("no such local branch (or HEAD detached)", None)
            })?;
            let remote = args.remote.clone().unwrap_or_else(|| {
                entry
                    .upstream
                    .as_deref()
                    .and_then(|u| u.split('/').next())
                    .unwrap_or("origin")
                    .to_owned()
            });
            let commits = repo
                .unpushed_commits(&entry.branch, &remote)
                .map_err(vcs_error)?;
            return json_result(serde_json::json!({
                "dry_run": true,
                "branch": entry.branch,
                "remote": remote,
                "commits": commits,
                "force_with_lease": args.force_with_lease,
                "vault": args.vault,
            }));
        }
        self.require(ferris_idea_core::Grant::Remote).await?;
        self.apply_git_ssh_setting();
        self.require(ferris_idea_core::Grant::VcsWrite).await?;
        let root = self.workspace.root().to_path_buf();
        // Protected branches are never force pushed (SPEC-0150 behaviour 4).
        if args.force_with_lease.is_some() {
            let vcs = self
                .ide_settings_file
                .as_ref()
                .map(|f| ferris_idea_core::load_ide_settings(f))
                .unwrap_or_default()
                .vcs;
            let branch = match &args.branch {
                Some(b) => b.clone(),
                None => ferris_idea_vcs::Repo::discover(&root)
                    .and_then(|r| r.tracking())
                    .ok()
                    .and_then(|t| t.into_iter().find(|t| t.current).map(|t| t.branch))
                    .unwrap_or_default(),
            };
            if !vcs.may_force_push(&branch) {
                return Err(McpError::invalid_params(
                    format!(
                        "`{branch}` may not be force pushed: force push is off or the branch is protected in the IDE's Version Control settings"
                    ),
                    None,
                ));
            }
        }
        let dir = root.clone();
        let (branch, remote, lease) = (
            args.branch.clone(),
            args.remote.clone(),
            args.force_with_lease.clone(),
        );
        let upstream = args.set_upstream.unwrap_or(false);
        let tags = args.tags.unwrap_or(false);
        let options = (args.target.is_some() || tags).then(|| ferris_idea_vcs::PushOptions {
            target: args.target.clone(),
            set_upstream: upstream,
            tags,
            force_with_lease: false,
            ..ferris_idea_vcs::PushOptions::default()
        });
        if options.is_some()
            && (args.branch.is_some() || args.remote.is_some() || args.force_with_lease.is_some())
        {
            return Err(McpError::invalid_params(
                "target and tags push the current branch to its remote; leave branch, remote and force_with_lease out",
                None,
            ));
        }
        let session = self
            .git_vault_session(
                args.vault.as_deref(),
                args.remote.as_deref(),
                args.branch.as_deref(),
                true,
            )
            .await?;
        let auth = session.as_ref().map(network_auth);
        let outcome = tokio::task::spawn_blocking(move || {
            let repo = with_auth(ferris_idea_vcs::Repo::discover(&dir)?, auth);
            match options {
                Some(o) => repo.push_with(&o, ferris_idea_vcs::REMOTE_TIMEOUT),
                None => repo.push(
                    branch.as_deref(),
                    remote.as_deref(),
                    upstream,
                    lease.as_deref(),
                    ferris_idea_vcs::REMOTE_TIMEOUT,
                ),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(vcs_error)?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "git_push",
                "command": outcome.command,
                "ok": outcome.ok,
                "updates": outcome.updates,
                "vault": args.vault,
            }),
        )?;
        vault_result(outcome, session)
    }

    #[tool(
        description = "Switch to a local branch, keeping unrelated local changes; refused (listing the paths) when local changes would be overwritten. Dry run by default: only lists changes and conflicts. smart=true (with dry_run=false) puts all local changes aside in a named stash, switches and brings them back; changes that conflict stay in the stash and the files get conflict markers (result: switch and stash)."
    )]
    pub(crate) async fn git_switch_branch(
        &self,
        Parameters(args): Parameters<GitSwitchBranchArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Changing the repository needs the user-granted right (SPEC-0053 v4 behaviour 6).
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::VcsWrite).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        let repo = self.repo()?;
        if args.smart.unwrap_or(false) {
            if args.dry_run.unwrap_or(true) {
                return Err(McpError::invalid_params("smart needs dry_run=false", None));
            }
            return json_result(repo.smart_checkout(&args.name, false).map_err(vcs_error)?);
        }
        json_result(
            repo.switch_branch(&args.name, args.dry_run.unwrap_or(true))
                .map_err(vcs_error)?,
        )
    }

    #[tool(
        description = "Local and remote-tracking branches with target commit; the current branch first and marked; reports a detached HEAD. Also, as the branch popup shows them: `tracking` (upstream and commits ahead/behind of each local branch as of the last fetch), `recent` (local branches checked out recently, newest first, the current branch first) and `tags` (name and commit). Every branch carries `favorite` (SPEC-0068 v8: `main`/`master` and `<remote>/main`/`<remote>/master` by default; set with git_branch_favorite)."
    )]
    pub(crate) async fn git_branches(&self) -> Result<CallToolResult, McpError> {
        let repo = self.repo()?;
        let branches = repo
            .branches()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut value = serde_json::to_value(&branches)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let favorites = self.favorites_of(&repo);
        if let Some(list) = value.get_mut("branches").and_then(|b| b.as_array_mut()) {
            for b in list {
                let name = b["name"].as_str().unwrap_or_default().to_owned();
                let remote = b["remote"].as_bool().unwrap_or(false);
                if let Some(map) = b.as_object_mut() {
                    map.insert(
                        "favorite".into(),
                        favorites.is_favorite(&name, remote).into(),
                    );
                }
            }
        }
        if let Some(map) = value.as_object_mut() {
            map.insert(
                "tracking".into(),
                serde_json::to_value(repo.tracking().unwrap_or_default()).unwrap_or_default(),
            );
            map.insert(
                "recent".into(),
                serde_json::to_value(
                    repo.recent_branches(ferris_idea_vcs::RECENT_BRANCHES)
                        .unwrap_or_default(),
                )
                .unwrap_or_default(),
            );
            map.insert(
                "tags".into(),
                serde_json::to_value(repo.tags().unwrap_or_default()).unwrap_or_default(),
            );
        }
        json_result(value)
    }

    #[tool(
        description = "Marks (`favorite: true`), unmarks (`false`) or toggles (left out) a favourite branch, as the star of the branch popup and of the Git log's branches pane do. `name` as git_branches lists it; `remote: true` picks the remote-tracking branch when a local branch has the same name. Favourites are kept per repository in the workspace's `.ferris-idea/branch-favorites.toml` (never in `.git`), local and remote apart; `main`/`master` are favourites until unmarked. Needs the `write` right, because the file is a file of the project. Returns the branch with its new `favorite`."
    )]
    pub(crate) async fn git_branch_favorite(
        &self,
        Parameters(args): Parameters<GitBranchFavoriteArgs>,
    ) -> Result<CallToolResult, McpError> {
        // The mark is a file of the project (SPEC-0053 v8 behaviour 13).
        self.require(ferris_idea_core::Grant::Write).await?;
        let repo = self.repo()?;
        let branches = repo.branches().map_err(vcs_error)?.branches;
        let local = branches.iter().any(|b| !b.remote && b.name == args.name);
        let remote_exists = branches.iter().any(|b| b.remote && b.name == args.name);
        let remote = match args.remote {
            Some(r) => r,
            None => !local && remote_exists,
        };
        if !(if remote { remote_exists } else { local }) {
            return Err(McpError::invalid_params(
                format!(
                    "no {} branch `{}`",
                    if remote { "remote-tracking" } else { "local" },
                    args.name
                ),
                None,
            ));
        }
        let root = self.workspace.root().to_path_buf();
        let key = Self::favorites_key(&root, &repo);
        let now = ferris_idea_core::BranchFavorites::load(&root)
            .of(&key)
            .is_favorite(&args.name, remote);
        let favorite = args.favorite.unwrap_or(!now);
        let favorite =
            ferris_idea_core::set_branch_favorite(&root, &key, &args.name, remote, favorite)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(serde_json::json!({
            "name": args.name,
            "remote": remote,
            "favorite": favorite,
            "repository": key,
        }))
    }

    #[tool(
        description = "Branch operations of the branch popup: `delete` (merged local branches only, never the current one, never forced), `rename`, `checkout_revision` (detached HEAD; refused when local changes would be overwritten), `checkout_and_rebase` (stops on conflicts for git_rebase continue/abort), `is_merged`, `compare` (`ahead`/`behind` commits) or `diff-worktree`. Dry run unless `dry_run` false: only reports whether a changing action would be allowed. Real changes need `vcs-write`; `delete` and `checkout_and_rebase` also `vcs-history`."
    )]
    pub(crate) async fn git_branch_action(
        &self,
        Parameters(args): Parameters<GitBranchActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        // Reading actions (SPEC-0068 v6 behaviour 23) need no right.
        let reads = matches!(
            args.action.as_str(),
            "is_merged" | "compare" | "diff-worktree" | "diff_worktree"
        );
        if !reads && !dry_run {
            // Changing the repository needs the user-granted right (SPEC-0053 v4 behaviour 6),
            // deleting a branch and rebasing the one that rewrites (SPEC-0389 behaviour 63).
            let rewrites = matches!(args.action.as_str(), "delete" | "checkout_and_rebase");
            self.require_vcs(rewrites).await?;
            // Changes the working tree: refused while an editor has unsaved changes (SPEC-0220 v2
            // behaviour 9).
            self.refuse_unsaved_under(self.workspace.root())?;
        }
        let (root, actor) = (self.workspace.root().to_path_buf(), self.actor());
        tokio::task::spawn_blocking(move || {
            let mut repo = ferris_idea_vcs::Repo::discover(&root).map_err(vcs_error)?;
            repo.set_actor(actor);
            let name = args.name.as_str();
            let current = repo.current_branch().map_err(vcs_error)?;
            let local = repo
                .branches()
                .map_err(vcs_error)?
                .branches
                .into_iter()
                .any(|b| !b.remote && b.name == name);
            match args.action.as_str() {
                "is_merged" => json_result(serde_json::json!({
                    "name": name,
                    "merged": repo.is_merged(name).map_err(vcs_error)?,
                })),
                "compare" => {
                    let (ahead, behind) = repo.compare_with(name).map_err(vcs_error)?;
                    json_result(serde_json::json!({
                        "name": name,
                        "current": current,
                        "ahead": ahead,
                        "behind": behind,
                    }))
                }
                "diff-worktree" | "diff_worktree" => match args.path.as_deref() {
                    Some(path) => {
                        let old = repo
                            .text_at(name, path)
                            .map_err(vcs_error)?
                            .unwrap_or_default();
                        let new = repo
                            .workdir()
                            .and_then(|w| std::fs::read_to_string(w.join(path)).ok())
                            .unwrap_or_default();
                        json_result(serde_json::json!({
                            "name": name,
                            "path": path,
                            "rows": ferris_idea_vcs::side_by_side(&old, &new),
                        }))
                    }
                    None => json_result(serde_json::json!({
                        "name": name,
                        "files": repo.changes_against_worktree(name).map_err(vcs_error)?,
                    })),
                },
                "delete" if dry_run => json_result(serde_json::json!({
                    "dry_run": true,
                    "name": name,
                    "local": local,
                    "current": current.as_deref() == Some(name),
                    "merged": local && repo.is_merged(name).unwrap_or(false),
                })),
                "delete" => json_result(repo.delete_branch(name).map_err(vcs_error)?),
                "rename" => {
                    let new = args.new_name.as_deref().ok_or_else(|| {
                        McpError::invalid_params("rename needs new_name", None)
                    })?;
                    if dry_run {
                        return json_result(serde_json::json!({
                            "dry_run": true,
                            "name": name,
                            "new_name": new,
                            "local": local,
                            "valid": ferris_idea_vcs::valid_branch_name(new),
                        }));
                    }
                    let out = repo.rename_branch(name, new).map_err(vcs_error)?;
                    // A favourite keeps its mark under the new name (SPEC-0068 v8, IMP-0340).
                    if out.ok {
                        let key = IdeServer::favorites_key(&root, &repo);
                        let _ = ferris_idea_core::rename_branch_favorite(&root, &key, name, new);
                    }
                    json_result(out)
                }
                "checkout_revision" if dry_run => json_result(serde_json::json!({
                    "dry_run": true,
                    "name": name,
                    "commit": repo.commit_details(name).map_err(vcs_error)?,
                })),
                "checkout_revision" => {
                    json_result(repo.checkout_revision(name).map_err(vcs_error)?)
                }
                "checkout_and_rebase" => {
                    let onto = args
                        .onto
                        .clone()
                        .or(current)
                        .ok_or_else(|| McpError::invalid_params("give `onto`", None))?;
                    if dry_run {
                        let commits = repo
                            .commits_between(&onto, name)
                            .map_err(vcs_error)?
                            .into_iter()
                            .rev()
                            .map(|c| format!("{} {}", c.short_id, c.summary))
                            .collect::<Vec<_>>();
                        return json_result(serde_json::json!({
                            "dry_run": true,
                            "name": name,
                            "onto": onto,
                            "commits": commits,
                        }));
                    }
                    json_result(repo.checkout_and_rebase(name, &onto).map_err(vcs_error)?)
                }
                other => Err(McpError::invalid_params(
                    format!(
                        "unknown action `{other}` (delete, rename, checkout_revision, checkout_and_rebase, is_merged)"
                    ),
                    None,
                )),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }
}

impl IdeServer {
    /// The vault credential session of a `git_fetch`, `git_pull` or `git_push` with `vault`
    /// (`SPEC-0353` v4 behaviour 12c): the remote is `remote`, else the upstream's remote of
    /// `branch` (default the current one), else `origin`; its fetch or push URL decides the
    /// destination. `None` without a handle.
    async fn git_vault_session(
        &self,
        handle: Option<&str>,
        remote: Option<&str>,
        branch: Option<&str>,
        push: bool,
    ) -> Result<Option<ferris_idea_vault::git_auth::GitCredential>, McpError> {
        let Some(handle) = handle else {
            return Ok(None);
        };
        // The repository is not `Send`: it is gone before the vault asks the person.
        let url = {
            let repo = self.repo()?;
            let name = match remote {
                Some(r) => r.to_owned(),
                None => repo
                    .tracking()
                    .map_err(vcs_error)?
                    .into_iter()
                    .find(|t| branch.map_or(t.current, |b| t.branch == b))
                    .and_then(|t| t.upstream)
                    .and_then(|u| u.split('/').next().map(str::to_owned))
                    .unwrap_or_else(|| "origin".into()),
            };
            let found = repo
                .remotes()
                .map_err(vcs_error)?
                .into_iter()
                .find(|r| r.name == name)
                .ok_or_else(|| McpError::invalid_params(format!("no remote `{name}`"), None))?;
            if push {
                found.push_url
            } else {
                found.fetch_url
            }
        };
        Ok(Some(self.vault_git_session(handle, &url).await?))
    }
}

/// The Git options of a vault credential session (`SPEC-0353` v4 behaviour 12c).
pub(crate) fn network_auth(
    session: &ferris_idea_vault::git_auth::GitCredential,
) -> ferris_idea_vcs::NetworkAuth {
    ferris_idea_vcs::NetworkAuth {
        config: session.config(),
        env: session.env(),
        env_remove: ferris_idea_vault::git_credential::REMOVED_ENV
            .iter()
            .map(|v| (*v).to_owned())
            .collect(),
        ssh_options: session.identity_options(),
        ssh_program: session.ssh_program(),
        started: session.git_started().map(ferris_idea_vcs::Started),
    }
}

fn with_auth(
    repo: ferris_idea_vcs::Repo,
    auth: Option<ferris_idea_vcs::NetworkAuth>,
) -> ferris_idea_vcs::Repo {
    match auth {
        Some(auth) => repo.with_network_auth(auth),
        None => repo,
    }
}

/// `outcome` with `vault`: whether Git took the credential (`given`, `not asked`, `refused: …`).
/// The session ends here, removing its socket.
fn vault_result(
    outcome: impl Serialize,
    session: Option<ferris_idea_vault::git_auth::GitCredential>,
) -> Result<CallToolResult, McpError> {
    let Some(session) = session else {
        return json_result(outcome);
    };
    let mut value =
        serde_json::to_value(outcome).map_err(|e| McpError::internal_error(e.to_string(), None))?;
    if let Some(map) = value.as_object_mut() {
        map.insert("vault".into(), session.outcome().label().into());
    }
    drop(session);
    json_result(value)
}
