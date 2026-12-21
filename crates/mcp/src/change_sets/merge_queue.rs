//! The merge-queue tools `merge_queue`, `merge_queue_add`, `merge_queue_test`,
//! `merge_queue_review`, `merge_queue_land` and `merge_queue_rollback` (`SPEC-0381` v1, ROADMAP
//! M12.5, ADR-0014 rule 3): agents' branches tested on the merged state with the workspace's own
//! check gates, approved by another identity, landed as change sets and rolled back through them.
//! Dry runs by default; the real calls with their rights and a line in the agent log. Their own
//! tool router and rows of the shared tables: `build.rs` finds them (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::agent_worktree::integrate;
use ferris_idea_core::agent_worktree::queue::{self, Queue, State, Verdict};
use ferris_idea_core::check_gates::{self, Gates};

use super::integrate::listed;
use super::{ChangeSetChoiceArgs, ChangeSetUndoArgs};
use crate::effects::{Change, Dry, RUN, Reach, TRUSTED, ToolEffect, VCS_WRITE, WRITE, tool};
use crate::{IdeServer, json_result, unix_time};

/// The rows of the merge-queue tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("merge_queue", &[], Dry::None, &[Reach::Process], &[]),
    tool("merge_queue_add", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE]),
    tool("merge_queue_land", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE, WRITE]),
    tool("merge_queue_review", &[Change::Files], Dry::DryRun(true), &[], &[VCS_WRITE]),
    tool("merge_queue_rollback", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("merge_queue_test", &[Change::Files, Change::Processes], Dry::DryRun(true), &[Reach::Process], &[RUN, TRUSTED]),
];

/// The files they change themselves (`SPEC-0220` v4 behaviour 11); landing and rolling back write
/// the project's files through the change-set tools, which go through open editors.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    (
        "merge_queue_add",
        "the merge queue's record .ferris-idea/merge-queue.json",
    ),
    (
        "merge_queue_review",
        "the merge queue's record .ferris-idea/merge-queue.json",
    ),
    (
        "merge_queue_test",
        "the merge queue's record and a throwaway folder outside the workspace",
    ),
];

/// The tools that write project files through open editors (`SPEC-0220` v4 behaviours 7 and 8).
pub(crate) const THROUGH_BUFFER_TOOLS: &[&str] = &["merge_queue_land", "merge_queue_rollback"];

/// Their groups (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("merge_queue", crate::groups::Group::Vcs),
    ("merge_queue_add", crate::groups::Group::Vcs),
    ("merge_queue_land", crate::groups::Group::Vcs),
    ("merge_queue_review", crate::groups::Group::Vcs),
    ("merge_queue_rollback", crate::groups::Group::Vcs),
    ("merge_queue_test", crate::groups::Group::Vcs),
];

/// Their untrusted text (`SPEC-0006` v60 behaviour 25): paths, Git's messages, review notes and
/// the gates' output.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    (
        "merge_queue",
        &[
            crate::untrusted::Source::Git,
            crate::untrusted::Source::Agents,
        ],
    ),
    ("merge_queue_add", &[crate::untrusted::Source::Git]),
    (
        "merge_queue_land",
        &[
            crate::untrusted::Source::Git,
            crate::untrusted::Source::Files,
        ],
    ),
    ("merge_queue_review", &[crate::untrusted::Source::Agents]),
    ("merge_queue_rollback", &[crate::untrusted::Source::Files]),
    (
        "merge_queue_test",
        &[
            crate::untrusted::Source::Git,
            crate::untrusted::Source::Process,
        ],
    ),
];

/// One queue call at a time, so two calls never write the record over each other.
static QUEUE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The longest task in characters.
const TASK_CHARS: usize = 200;

/// Arguments of `merge_queue`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeQueueArgs {}

/// Arguments of `merge_queue_add`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeQueueAddArgs {
    /// The agent worktree's name; its branch `agent/<name>` is queued.
    pub name: String,
    /// The task the change belongs to (at most 200 characters).
    pub task: Option<String>,
    /// Only check (default true); false adds it and needs `vcs-write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `merge_queue_test`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeQueueTestArgs {
    /// The entry, `mq-<n>`.
    pub id: String,
    /// Also run the gates of kind `all_tests` (default false).
    #[serde(default)]
    pub all_tests: bool,
    /// Only name the gates and files (default true); false runs them and needs `run` in a trusted
    /// project.
    pub dry_run: Option<bool>,
}

/// Arguments of `merge_queue_review`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeQueueReviewArgs {
    /// The entry.
    pub id: String,
    /// `approve` or `request_changes`.
    pub verdict: String,
    /// A note (at most 2000 characters), kept as data.
    pub note: Option<String>,
    /// Only check (default true); false records it and needs `vcs-write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `merge_queue_land` and `merge_queue_rollback`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeQueueEntryArgs {
    /// The entry.
    pub id: String,
    /// Only show what would happen (default true).
    pub dry_run: Option<bool>,
}

fn invalid(why: impl Into<String>) -> McpError {
    McpError::invalid_params(why.into(), None)
}

/// The JSON answer of a tool called from here.
fn value_of(result: &CallToolResult) -> Value {
    result
        .content
        .first()
        .and_then(|c| c.as_text())
        .and_then(|t| serde_json::from_str(&t.text).ok())
        .unwrap_or(Value::Null)
}

/// `text` with secrets masked (ADR-0023 rule 7).
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

impl IdeServer {
    fn load_queue(&self) -> Result<Queue, McpError> {
        queue::load(self.workspace.root()).map_err(|e| McpError::internal_error(e, None))
    }

    fn save_queue(&self, q: &Queue) -> Result<(), McpError> {
        queue::save(self.workspace.root(), q).map_err(|e| McpError::internal_error(e, None))
    }

    /// The integration of `name` planned now (`SPEC-0365` behaviours 12, 13).
    async fn plan_integration(&self, name: &str) -> Result<integrate::Integration, McpError> {
        let root = self.workspace.root().to_path_buf();
        let name = name.to_owned();
        tokio::task::spawn_blocking(move || integrate::plan(&root, &name))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(invalid)
    }

    /// The workspace's own gates for these changed files (behaviour 4).
    fn queue_gates(&self, changed: &[String]) -> Result<Gates, McpError> {
        let root = self.workspace.root();
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let model = ferris_idea_core::read_project(root, &files);
        Ok(check_gates::load_gates(root, &model, changed))
    }

    /// An entry as answered, with what blocks it now (behaviour 9).
    async fn entry_view(&self, e: &queue::Entry) -> Value {
        let mut v = serde_json::to_value(e).unwrap_or_default();
        if e.state.open() {
            let root = self.workspace.root().to_path_buf();
            let branch = e.branch.clone();
            let (head, tip) =
                tokio::task::spawn_blocking(move || queue::commits_now(&root, &branch))
                    .await
                    .unwrap_or((None, None));
            v["blocked_by"] = json!(e.blocked_by(head.as_deref(), tip.as_deref()));
        }
        v
    }

    /// Logs a real call (`SPEC-0053` v7 behaviour 11).
    fn log_queue(&self, tool: &str, entry: &queue::Entry, more: Value) -> Result<(), McpError> {
        let mut line = json!({
            "time": unix_time(), "tool": tool, "entry": entry.id, "branch": entry.branch,
            "state": entry.state,
        });
        if let (Some(o), Some(m)) = (line.as_object_mut(), more.as_object()) {
            o.extend(m.clone());
        }
        self.log(self.workspace.root(), line)
    }
}

#[tool_router(router = merge_queue_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The merge queue of agents' branches, read only: per entry `id`, `branch` agent/<name>, `task`, `added_by`, `state` (queued, tested, failed, landed, rolled_back, withdrawn), its last `test` (HEAD, branch commit and merged tree tested, per gate status and reason), `reviews` (identity, verdict, note as untrusted data, commit reviewed), `change_set` once landed, and for open entries `blocked_by`: what still keeps it from landing now. Needs no right."
    )]
    async fn merge_queue(
        &self,
        Parameters(_args): Parameters<MergeQueueArgs>,
    ) -> Result<CallToolResult, McpError> {
        let q = self.load_queue()?;
        let mut entries = Vec::new();
        for e in &q.entries {
            entries.push(self.entry_view(e).await);
        }
        json_result(json!({ "entries": entries, "max_entries": queue::MAX_ENTRIES }))
    }

    #[tool(
        description = "Add an agent's branch agent/<name> to the merge queue. Git merges it with HEAD in memory first (no working tree, index or ref changes, no hooks); a conflict, a missing branch, a branch with nothing new or one already open in the queue is refused. Dry run (branch, commits, files) unless `dry_run` false, which needs `vcs-write` and is logged."
    )]
    async fn merge_queue_add(
        &self,
        Parameters(args): Parameters<MergeQueueAddArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::VcsWrite).await?;
        }
        if args
            .task
            .as_ref()
            .is_some_and(|t| t.chars().count() > TASK_CHARS)
        {
            return Err(invalid(format!(
                "a task has at most {TASK_CHARS} characters"
            )));
        }
        let plan = self.plan_integration(&args.name).await?;
        let files: Vec<Value> = plan
            .files
            .iter()
            .map(|f| json!({"path": f.path, "new_file": f.before.is_none(), "delete": f.after.is_none()}))
            .collect();
        let _one = QUEUE.lock().await;
        let mut q = self.load_queue()?;
        let task = args.task.as_deref().map(masked);
        let caller = self.caller();
        let entry = q
            .add(&args.name, task.as_deref(), &caller, unix_time())
            .map_err(invalid)?
            .clone();
        if dry_run {
            return json_result(json!({
                "dry_run": true, "would_add": entry, "head": plan.head, "tip": plan.tip,
                "files": files,
            }));
        }
        self.save_queue(&q)?;
        self.log_queue("merge_queue_add", &entry, json!({"tip": plan.tip}))?;
        json_result(json!({ "dry_run": false, "added": entry, "files": files }))
    }

    #[tool(
        description = "Test a merge-queue entry on the merged state: Git merges its branch with HEAD again and writes the merged tree to a throwaway folder outside the workspace (temporary index, nothing of the repository changes, no hooks); the workspace's own check gates (never the branch's check-gates.toml) run there with the merged files as changed files, `all_tests` as asked. Each gate runs inside the sandbox (write only to that folder, read only the steps' programs and system locations, no network) unless the person opted the workspace out in merge-queue.toml in their own settings folder; a sandbox that cannot be applied refuses the test (`sandboxed` says which). The entry becomes `tested` when every gate passed, else `failed`, keeping HEAD, the branch commit, the tree and per gate status and reason (secrets masked). Dry run names the gates and files unless `dry_run` false, which needs the `run` right and a trusted project, and is logged. Gate output is untrusted project content."
    )]
    async fn merge_queue_test(
        &self,
        Parameters(args): Parameters<MergeQueueTestArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::Run).await?;
            self.require_trusted()?;
        }
        let q = self.load_queue()?;
        let entry = q.get(&args.id).map_err(invalid)?.clone();
        if !entry.state.open() {
            return Err(invalid(format!(
                "{} has closed; only an open entry is tested",
                entry.id
            )));
        }
        let plan = self.plan_integration(&entry.name).await;
        let changed: Vec<String> = match &plan {
            Ok(p) => p.files.iter().map(|f| f.path.clone()).collect(),
            Err(_) => Vec::new(),
        };
        let gates = self.queue_gates(&changed)?;
        // SPEC-0381 v2 behaviour 4a: the sandbox unless the person's own settings opt it out.
        let sandboxed = !queue::confine::opt_in_file()
            .is_some_and(|f| queue::confine::unsandboxed(&f, self.workspace.root()));
        if dry_run {
            let plan = plan?;
            return json_result(json!({
                "dry_run": true, "id": entry.id, "branch": entry.branch, "head": plan.head,
                "tip": plan.tip, "changed": changed, "sandboxed": sandboxed,
                "gates": gates.gates.iter().map(|g| json!({"name": g.name, "kind": g.kind, "runs": check_gates::runs(g, args.all_tests)})).collect::<Vec<_>>(),
                "problems": gates.problems,
            }));
        }
        if !gates.problems.is_empty() {
            return Err(invalid(format!(
                "{} has problems: {}",
                check_gates::GATES_FILE,
                gates.problems.join("; ")
            )));
        }
        let root = self.workspace.root().to_path_buf();
        let name = entry.name.clone();
        let all_tests = args.all_tests;
        let tested = tokio::task::spawn_blocking(move || {
            queue::test(&root, &name, &gates, all_tests, sandboxed, unix_time())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let _one = QUEUE.lock().await;
        let mut q = self.load_queue()?;
        let e = q.get_mut(&args.id).map_err(invalid)?;
        match tested {
            Ok(mut t) => {
                for g in &mut t.gates {
                    g.reason = g.reason.as_deref().map(masked);
                }
                e.state = if t.passed {
                    State::Tested
                } else {
                    State::Failed
                };
                e.test = Some(t);
                e.reason = None;
            }
            Err(why) => {
                e.state = State::Failed;
                e.reason = Some(masked(&why));
            }
        }
        let e = e.clone();
        self.save_queue(&q)?;
        self.log_queue(
            "merge_queue_test",
            &e,
            json!({"passed": e.test.as_ref().map(|t| t.passed), "sandboxed": sandboxed}),
        )?;
        json_result(json!({ "dry_run": false, "entry": self.entry_view(&e).await }))
    }

    #[tool(
        description = "Review a tested merge-queue entry as the calling identity: `verdict` approve or request_changes, optional `note` (at most 2000 characters, kept as untrusted data). An approval by the identity that added the entry or by the agent whose branch it is is refused: another identity approves. A review counts for the branch commit it reviewed; the newest review of each identity counts. Dry run unless `dry_run` false, which needs `vcs-write` and is logged (never the note)."
    )]
    async fn merge_queue_review(
        &self,
        Parameters(args): Parameters<MergeQueueReviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let verdict = match args.verdict.as_str() {
            "approve" => Verdict::Approve,
            "request_changes" => Verdict::RequestChanges,
            other => {
                return Err(invalid(format!(
                    "`{other}` is no verdict: approve or request_changes"
                )));
            }
        };
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::VcsWrite).await?;
        }
        let _one = QUEUE.lock().await;
        let mut q = self.load_queue()?;
        let note = args.note.as_deref().map(masked);
        let caller = self.caller();
        let e = q
            .review(&args.id, &caller, verdict, note.as_deref(), unix_time())
            .map_err(invalid)?
            .clone();
        if dry_run {
            return json_result(json!({ "dry_run": true, "entry": self.entry_view(&e).await }));
        }
        self.save_queue(&q)?;
        self.log_queue(
            "merge_queue_review",
            &e,
            json!({"verdict": args.verdict, "by": caller}),
        )?;
        json_result(json!({ "dry_run": false, "entry": self.entry_view(&e).await }))
    }

    #[tool(
        description = "Land a merge-queue entry: only when it is `tested`, HEAD and its branch are still at the commits tested, no current review requests changes and another identity approved it (else refused naming `blocked_by`). It makes the integration's change set and applies every file of it, all or nothing over the text each file has at HEAD; a file with uncommitted changes refuses the landing and nothing is written. The entry becomes `landed` with the set's id; roll it back with merge_queue_rollback. Dry run lists the files unless `dry_run` false, which needs `vcs-write` and `write` and is logged."
    )]
    async fn merge_queue_land(
        &self,
        Parameters(args): Parameters<MergeQueueEntryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::VcsWrite).await?;
            self.require(Grant::Write).await?;
        }
        let _one = QUEUE.lock().await;
        let q = self.load_queue()?;
        let entry = q.get(&args.id).map_err(invalid)?.clone();
        let root = self.workspace.root().to_path_buf();
        let branch = entry.branch.clone();
        let (head, tip) = tokio::task::spawn_blocking(move || queue::commits_now(&root, &branch))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let blocked = entry.blocked_by(head.as_deref(), tip.as_deref());
        if !blocked.is_empty() {
            return Err(invalid(format!(
                "{} cannot land: {}",
                entry.id,
                blocked.join("; ")
            )));
        }
        let plan = self.plan_integration(&entry.name).await?;
        if entry.test.as_ref().is_none_or(|t| t.tree != plan.tree) {
            return Err(invalid(format!(
                "{} cannot land: the merged state is not the one tested; test again",
                entry.id
            )));
        }
        let files = self.integration_files(&plan, "merge_queue_land").await?;
        if dry_run {
            return json_result(json!({
                "dry_run": true, "id": entry.id, "branch": entry.branch, "files": listed(&files),
            }));
        }
        let (set, _) = self
            .integration_set(&plan, files, entry.task.as_deref(), "merge_queue_land")
            .await?;
        let applied = self
            .change_set_apply(Parameters(ChangeSetChoiceArgs {
                id: set.id.clone(),
                files: None,
                hunks: None,
                dry_run: Some(false),
            }))
            .await
            .map_err(|e| {
                invalid(format!(
                    "{} did not land: the change set {} was made but not applied: {}",
                    entry.id, set.id, e.message
                ))
            })?;
        let mut q = self.load_queue()?;
        let e = q.get_mut(&args.id).map_err(invalid)?;
        e.state = State::Landed;
        e.change_set = Some(set.id.clone());
        let e = e.clone();
        self.save_queue(&q)?;
        self.log_queue("merge_queue_land", &e, json!({"change_set": set.id}))?;
        json_result(json!({
            "dry_run": false, "entry": e, "change_set": set.id,
            "applied": value_of(&applied)["applied"],
        }))
    }

    #[tool(
        description = "Roll back a landed merge-queue entry through its change set: every file goes back to its state before the landing from the local history, only while it still holds what the landing wrote; a file changed since is a conflict and nothing is written, so later work is never overwritten. Roll back newer entries over the same files first: `landed_after` names them. The entry becomes `rolled_back` (needs `write`). On an entry that has not landed it withdraws it (`withdrawn`, needs `vcs-write`). Dry run unless `dry_run` false; logged."
    )]
    async fn merge_queue_rollback(
        &self,
        Parameters(args): Parameters<MergeQueueEntryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let _one = QUEUE.lock().await;
        let mut q = self.load_queue()?;
        let entry = q.get(&args.id).map_err(invalid)?.clone();
        let dry_run = args.dry_run.unwrap_or(true);
        if entry.state.open() {
            if dry_run {
                return json_result(json!({ "dry_run": true, "would_withdraw": entry.id }));
            }
            self.require(Grant::VcsWrite).await?;
            let e = q.get_mut(&args.id).map_err(invalid)?;
            e.state = State::Withdrawn;
            let e = e.clone();
            self.save_queue(&q)?;
            self.log_queue("merge_queue_rollback", &e, json!({}))?;
            return json_result(json!({ "dry_run": false, "withdrawn": e.id }));
        }
        let Some(set_id) = entry
            .change_set
            .clone()
            .filter(|_| entry.state == State::Landed)
        else {
            return Err(invalid(format!(
                "{} is not landed; only a landed entry is rolled back",
                entry.id
            )));
        };
        let paths = |id: &str| -> Vec<String> {
            self.load_set(id)
                .map(|s| s.files.iter().map(|f| f.path.clone()).collect())
                .unwrap_or_default()
        };
        let mine = paths(&set_id);
        let after: Vec<String> = q
            .landed_after(&entry.id, |e| {
                e.change_set
                    .as_deref()
                    .is_some_and(|s| paths(s).iter().any(|p| mine.contains(p)))
            })
            .into_iter()
            .map(str::to_owned)
            .collect();
        if !dry_run {
            self.require(Grant::Write).await?;
        }
        let undone = self
            .change_set_undo(Parameters(ChangeSetUndoArgs {
                id: set_id.clone(),
                files: None,
                dry_run: Some(dry_run),
            }))
            .await
            .map_err(|e| {
                invalid(format!(
                    "{} is not rolled back: {}{}",
                    entry.id,
                    e.message,
                    if after.is_empty() {
                        String::new()
                    } else {
                        format!("; roll back {} first", after.join(", "))
                    }
                ))
            })?;
        if dry_run {
            return json_result(json!({
                "dry_run": true, "id": entry.id, "change_set": set_id,
                "undo": value_of(&undone), "landed_after": after,
            }));
        }
        let e = q.get_mut(&args.id).map_err(invalid)?;
        e.state = State::RolledBack;
        let e = e.clone();
        self.save_queue(&q)?;
        self.log_queue("merge_queue_rollback", &e, json!({"change_set": set_id}))?;
        json_result(json!({
            "dry_run": false, "entry": e, "undone": value_of(&undone)["undone"],
        }))
    }
}
