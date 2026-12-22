//! The MCP tool `git_stage` (`SPEC-0389` behaviours 10–17 and 62): the staged and unstaged lines
//! of a file, staging and unstaging them one by one or as a whole, and discarding single ones. The
//! Git index is the only store. Reading needs no right, a change `vcs-write`; a dry run is the default. Its rows of the
//! shared tables stand here (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;

use ferris_idea_core::Grant;
use ferris_idea_vcs::{FileLines, LineRef, LineSide};

use crate::effects::{Change, Dry, Reach, ToolEffect, VCS_WRITE, tool};
use crate::{IdeServer, json_result, vcs_error};

/// Rows of one list in an answer; the counts always tell all.
const SHOWN_LINES: usize = 2_000;

#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn change(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE])
    }
    &[split("git_stage", "action", &[
        bound("list", None, &[], Dry::None, &[Reach::Process], &[]),
        change("stage"),
        change("unstage"),
        bound("discard", Some("discard"), &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE]),
    ])]
};

#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("git_stage", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE]),
];

/// `discard` writes an open file through its editor (`SPEC-0389` behaviour 17).
pub(crate) const THROUGH_BUFFER_TOOLS: &[&str] = &["git_stage"];

pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("git_stage", crate::groups::Group::Vcs)];

pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[(
    "git_stage",
    &[
        crate::untrusted::Source::Git,
        crate::untrusted::Source::Files,
    ],
)];

/// One changed line in the arguments of `git_stage`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GitStageLine {
    /// `old` for a removed line, `new` for an added one, as the lists give it.
    pub side: String,
    /// Its number on that side, from 1.
    pub line: usize,
}

/// Arguments of `git_stage`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GitStageArgs {
    /// Workspace-relative path.
    pub path: String,
    /// `stage`, `unstage` or `discard`; without it the lines are listed.
    #[serde(default)]
    pub action: Option<String>,
    /// The lines to stage or discard (of `unstaged`) or unstage (of `staged`); left out: the
    /// whole file, but not for `discard`.
    #[serde(default)]
    pub lines: Option<Vec<GitStageLine>>,
    /// The `version` of the list the line numbers come from; needed with `lines`.
    #[serde(default)]
    pub version: Option<String>,
    /// Dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// The state of a file for an answer, its lists cut to [`SHOWN_LINES`].
pub(crate) fn lines_json(mut file: FileLines) -> serde_json::Value {
    let (staged, unstaged) = (file.staged.len(), file.unstaged.len());
    file.staged.truncate(SHOWN_LINES);
    file.unstaged.truncate(SHOWN_LINES);
    let mut v = serde_json::to_value(file).unwrap_or_default();
    v["staged_lines"] = serde_json::json!(staged);
    v["changed_lines"] = serde_json::json!(staged + unstaged);
    v["truncated"] = serde_json::json!(staged.max(unstaged) > SHOWN_LINES);
    v
}

pub(crate) fn line_refs(lines: &[GitStageLine]) -> Result<Vec<LineRef>, McpError> {
    lines
        .iter()
        .map(|l| {
            let side = match l.side.as_str() {
                "old" => LineSide::Old,
                "new" => LineSide::New,
                other => {
                    return Err(McpError::invalid_params(
                        format!("unknown side {other}: old or new"),
                        None,
                    ));
                }
            };
            Ok(LineRef { side, line: l.line })
        })
        .collect()
}

#[tool_router(router = git_stage_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Staged and unstaged lines of a workspace file, and staging in the Git index (`git add -p` by line). Without `action`: `state` (none, whole, partly), `staged` (HEAD → index) and `unstaged` (index → file on disk) lines with side (`old` removed, `new` added), number, block and text, the `version` of this reading, and `refused` when single lines cannot be chosen (binary, filtered, not in Git, over 20,000 lines or 5 MiB). `stage`/`unstage` take `lines` with that `version` (refused if the file changed since), or the whole file without `lines`. `discard` takes chosen `unstaged` lines back out of the file (through its editor when open) after a snapshot; its `entry` brings them back with `git_undo`. `git_commit` still commits whole files. Unsaved edits in an editor are refused: save first. Dry run by default; dry_run=false needs the `vcs-write` right."
    )]
    pub(crate) async fn git_stage(
        &self,
        Parameters(args): Parameters<GitStageArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        // Every answer holds the text of lines (SPEC-0053 v6 behaviour 10).
        self.guard_secret("git_stage", &args.path).await?;
        let stage = match args.action.as_deref() {
            None => None,
            Some("stage") => Some(true),
            Some("unstage") => Some(false),
            Some("discard") => return self.discard(&args).await,
            Some(other) => {
                return Err(invalid(format!(
                    "unknown action {other}: stage, unstage or discard"
                )));
            }
        };
        let dry_run = args.dry_run.unwrap_or(true);
        // The right is asked first: the repository may not be held across the question.
        if stage.is_some() && !dry_run {
            self.require(Grant::VcsWrite).await?;
        }
        let repo = self.repo()?;
        let path = self.staged_path(&repo, &args.path)?;
        let Some(stage) = stage else {
            if args.lines.is_some() {
                return Err(invalid(
                    "`lines` needs an `action`: stage, unstage or discard".into(),
                ));
            }
            return json_result(lines_json(repo.line_state(&path).map_err(vcs_error)?));
        };
        // The index is built from the disk; the editor would show other lines (behaviour 16).
        self.refuse_unsaved([self.workspace.root().join(&args.path).as_path()])?;
        let done = match args.lines.as_deref() {
            Some(lines) => {
                let lines = line_refs(lines)?;
                let version = args.version.as_deref().ok_or_else(|| {
                    invalid("`lines` needs the `version` of the list they come from".into())
                })?;
                if stage {
                    repo.stage_lines(&path, &lines, version, dry_run)
                } else {
                    repo.unstage_lines(&path, &lines, version, dry_run)
                }
            }
            None if stage => repo.stage_file(&path, dry_run),
            None => repo.unstage_file(&path, dry_run),
        }
        .map_err(vcs_error)?;
        // Applied: the state after it, with the version the next choice needs.
        json_result(serde_json::json!({ "dry_run": dry_run, "file": lines_json(done) }))
    }

    /// `discard`: the chosen lines go back to what the index holds, after a snapshot. An open
    /// file changes in its editor, as one undo step, and is saved.
    async fn discard(&self, args: &GitStageArgs) -> Result<CallToolResult, McpError> {
        let invalid = |m: &str| McpError::invalid_params(m.to_owned(), None);
        let (Some(lines), Some(version)) = (args.lines.as_deref(), args.version.as_deref()) else {
            return Err(invalid(
                "discard needs `lines` and the `version` of the list they come from; git_rollback takes back whole files",
            ));
        };
        let lines = line_refs(lines)?;
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::VcsWrite).await?;
        }
        let file = self.workspace.root().join(&args.path);
        self.refuse_unsaved([file.as_path()])?;
        // The repository is not held across the window's answer (it is not `Send`).
        let (path, discarded, begun) = {
            let repo = self.repo()?;
            let path = self.staged_path(&repo, &args.path)?;
            let (discarded, text) = repo
                .preview_discard(&path, &lines, version)
                .map_err(vcs_error)?;
            if dry_run {
                return json_result(serde_json::json!({
                    "dry_run": true, "path": path, "count": discarded.len(), "discarded": discarded,
                }));
            }
            if self.documents.get(&file).is_none() {
                let entry = repo
                    .discard_lines(&path, &lines, version)
                    .map_err(vcs_error)?;
                (path, discarded, Err(entry))
            } else {
                let shown = self.read_document(&file)?;
                let on_disk = std::fs::read(&file).ok();
                let (Ok(new), true) = (
                    String::from_utf8(text),
                    on_disk.as_deref() == Some(shown.as_bytes()),
                ) else {
                    return Err(invalid(
                        "the open editor shows this file otherwise than the disk holds it (encoding or line ends): close it first",
                    ));
                };
                let begun = repo
                    .begin_discard(&path, &lines, version)
                    .map_err(vcs_error)?;
                (path, discarded, Ok((begun, [(file, shown, new)])))
            }
        };
        let entry = match begun {
            Err(entry) => entry,
            Ok((begun, writes)) => {
                let written = self.write_shown("Discard Lines", &writes, true).await;
                // The disk decides what became of the entry, also when the editor refused.
                let changed = self
                    .repo()?
                    .finish_discard(&begun, true)
                    .map_err(vcs_error)?;
                written?;
                if !changed {
                    return Err(invalid(
                        "the editor did not save the file: nothing was discarded",
                    ));
                }
                begun.id
            }
        };
        let state = self.repo()?.line_state(&path).map_err(vcs_error)?;
        json_result(serde_json::json!({
            "dry_run": false, "path": path, "count": discarded.len(), "discarded": discarded,
            "entry": entry, "file": lines_json(state),
        }))
    }

    /// Repository-relative path of a workspace path that names the entry itself: a symbolic link
    /// is not followed, as Git stores the link.
    pub(crate) fn staged_path(
        &self,
        repo: &ferris_idea_vcs::Repo,
        path: &str,
    ) -> Result<String, McpError> {
        let plain = std::path::Path::new(path);
        if plain
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err(McpError::invalid_params(
                format!("{path}: only plain workspace-relative paths"),
                None,
            ));
        }
        if !self.workspace.root().join(plain).is_symlink() {
            return self.repo_path(repo, path);
        }
        let parent = plain.parent().and_then(|p| p.to_str()).unwrap_or_default();
        let name = plain
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        Ok(match self.repo_path(repo, parent)?.as_str() {
            "" => name.to_owned(),
            dir => format!("{dir}/{name}"),
        })
    }
}
