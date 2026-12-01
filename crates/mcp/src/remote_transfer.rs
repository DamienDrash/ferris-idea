//! `remote_upload` and `remote_download` (`SPEC-0253` v4 behaviour 11): what a drop between the
//! Project tree and the Remote Host list does in the window, for agents (ADR-0008). A file or
//! folder of the workspace is copied into a folder of an SSH host, or an entry of the host into a
//! folder of the workspace, under its own name; a taken name is refused before anything is
//! written, links are left out, nothing is replaced. Dry run by default; a real copy needs the
//! `ssh` right (and `write` for a download) and is logged. Its own router and rows (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use crate::effects::{Change, Dry, Reach, SSH, ToolEffect, WRITE, tool};
use crate::{IdeServer, json_result};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("remote_download", &[Change::Files], Dry::DryRun(true), &[Reach::Process, Reach::Network], &[SSH, WRITE]),
    tool("remote_upload", &[Change::Files, Change::Remote], Dry::DryRun(true), &[Reach::Process, Reach::Network], &[SSH]),
];

/// How they treat open files: a download writes new files only, an upload the host's.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    ("remote_download", "new files only, never an existing one"),
    ("remote_upload", "an SSH host"),
];

/// Their group (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("remote_download", crate::groups::Group::Remote),
    ("remote_upload", crate::groups::Group::Remote),
];

/// Where their untrusted text comes from (`SPEC-0006` v60 behaviour 25): the host's names.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("remote_download", &[crate::untrusted::Source::Remote]),
    ("remote_upload", &[]),
];

/// Arguments of `remote_upload`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoteUploadArgs {
    /// Host alias or `[user@]host[:port]`.
    pub host: String,
    /// File or folder of the workspace (relative to it, or absolute inside it).
    pub path: String,
    /// Absolute folder on the host to copy into.
    pub into: String,
    /// Only report (default true); false copies, needs `ssh` and is logged.
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_download`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoteDownloadArgs {
    /// Host alias or `[user@]host[:port]`.
    pub host: String,
    /// Absolute path of a file or folder on the host.
    pub path: String,
    /// Folder of the workspace to copy into (relative to it; `""` for its root).
    pub into: String,
    /// Only report (default true); false copies, needs `ssh` and `write`, and is logged.
    pub dry_run: Option<bool>,
}

fn invalid(e: impl ToString) -> McpError {
    McpError::invalid_params(e.to_string(), None)
}

#[tool_router(router = remote_transfer_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Upload a file or folder of the workspace into a folder of an SSH host under its own name, as dropping it from the Project tree on the Remote Host list does. Refused before anything is written when the name is taken on the host, a file is over 10 MiB or the copy holds over 1000 entries; links are left out, nothing is replaced. dry_run (default true) lists the steps; dry_run=false needs the user-granted `ssh` right and is logged."
    )]
    async fn remote_upload(
        &self,
        Parameters(args): Parameters<RemoteUploadArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let p = std::path::Path::new(&args.path);
        let rel = if p.is_absolute() {
            p.strip_prefix(&root)
                .map_err(|_| invalid(format!("{} is not inside the workspace", args.path)))?
                .to_string_lossy()
                .into_owned()
        } else {
            args.path.clone()
        };
        let local = self.resolve(&rel)?;
        ferris_idea_remote::check_path(&args.into).map_err(invalid)?;
        if args.dry_run.unwrap_or(true) {
            let (steps, links) =
                ferris_idea_remote::transfer::local_steps(&local).map_err(invalid)?;
            return json_result(json!({
                "dry_run": true,
                "host": args.host,
                "into": args.into,
                "steps": steps,
                "links_skipped": links,
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let (l, into) = (local.clone(), args.into.clone());
        let result = tokio::task::spawn_blocking(move || r.upload(&l, &into))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.remote_log(
            "remote_upload",
            &args.host,
            json!({"path": rel, "into": args.into}),
            result.is_ok(),
        )?;
        let done = result.map_err(invalid)?;
        json_result(json!({ "dry_run": false, "copied": done }))
    }

    #[tool(
        description = "Download a file or folder of an SSH host into a folder of the workspace under its own name, as dropping it from the Remote Host list on a folder of the Project tree does. Refused before anything is written when the name is taken in the workspace or the copy holds over 1000 entries; links are left out, nothing is replaced. dry_run (default true) lists the steps; dry_run=false needs the user-granted `ssh` and `write` rights and is logged."
    )]
    async fn remote_download(
        &self,
        Parameters(args): Parameters<RemoteDownloadArgs>,
    ) -> Result<CallToolResult, McpError> {
        ferris_idea_remote::check_path(&args.path).map_err(invalid)?;
        let into = if args.into.trim().is_empty() || args.into == "." {
            self.workspace.root().to_path_buf()
        } else {
            self.resolve(&args.into)?
        };
        if !into.is_dir() {
            return Err(invalid(format!("{} is not a folder", args.into)));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let path = args.path.clone();
        if args.dry_run.unwrap_or(true) {
            let found = tokio::task::spawn_blocking(move || {
                let parent = ferris_idea_remote::parent(&path);
                let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
                let dir = r
                    .list(&parent)?
                    .into_iter()
                    .find(|e| e.name == name)
                    .map(|e| e.kind == ferris_idea_remote::EntryKind::Dir)
                    .ok_or_else(|| {
                        ferris_idea_remote::RemoteError::Failed(format!("{path}: not found"))
                    })?;
                r.remote_steps(&path, dir)
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            let (steps, links) = found.map_err(invalid)?;
            return json_result(json!({
                "dry_run": true,
                "host": args.host,
                "into": into,
                "steps": steps,
                "links_skipped": links,
            }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        let i = into.clone();
        let result = tokio::task::spawn_blocking(move || {
            let parent = ferris_idea_remote::parent(&path);
            let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
            let dir = r
                .list(&parent)?
                .into_iter()
                .find(|e| e.name == name)
                .map(|e| e.kind == ferris_idea_remote::EntryKind::Dir)
                .ok_or_else(|| {
                    ferris_idea_remote::RemoteError::Failed(format!("{path}: not found"))
                })?;
            r.download(&path, dir, &i)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.remote_log(
            "remote_download",
            &args.host,
            json!({"path": args.path, "into": args.into}),
            result.is_ok(),
        )?;
        let done = result.map_err(invalid)?;
        json_result(json!({ "dry_run": false, "copied": done }))
    }
}
