//! Collecting a session's writes into a change set (`SPEC-0340` v5 behaviours 44–48): every file
//! another tool writes for an MCP session that collects is recorded in its set as applied, with
//! the text it had before as the base, so the person reviews the diff and undoes it per file
//! through the same `change_set_*` tools as a proposed change.

use std::path::{Path, PathBuf};

use serde_json::json;

use ferris_idea_vcs::change_set::{
    self, Applied, ChangeSet, FileEdit, FileStatus, MAX_FILES, MAX_TEXT_BYTES, text_hash,
};

use super::{SETS, set_error};
use rmcp::ErrorData as McpError;

use crate::{CALL, IdeServer};

/// One file a tool wrote: its path, its text before (`None`: it did not exist) and after
/// (`None`: it was deleted).
pub(crate) type Written = (PathBuf, Option<String>, Option<String>);

impl IdeServer {
    /// The set this session's writes are collected into (behaviour 44).
    pub(crate) fn collecting_set(&self) -> Option<String> {
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .collecting
            .clone()
    }

    /// Starts collecting into `id`, or stops with `None` (behaviour 44).
    pub(crate) fn set_collecting(&self, id: Option<&str>) {
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .collecting = id.map(str::to_owned);
    }

    /// Records `writes`, made by the tool of the current call, in the session's collecting set
    /// (behaviours 45–47). Nothing happens outside a tool call, without a collecting set, and for
    /// the change-set tools themselves, whose writes are the set's own. The files are written
    /// already: a failure to record never undoes them; it leaves a line in the agent log.
    pub(crate) async fn collect_written(&self, writes: Vec<Written>) {
        let Ok(tool) = CALL.try_with(|c| c.tool.clone()) else {
            return;
        };
        if tool.starts_with("change_set_") || writes.iter().all(|(_, b, a)| b == a) {
            return;
        }
        // Every write of an MCP call is attributed to its client, collected or not (`SPEC-0340`
        // v6 behaviour 58).
        if let Some(author) = self.call_author() {
            self.attribute_writes(&writes, &author);
        }
        let Some(id) = self.collecting_set() else {
            return;
        };
        let _one = SETS.lock().await;
        if let Err(e) = self.collect_into(&id, &tool, writes) {
            let _ = self.log_set(json!({
                "tool": tool,
                "change_set": id,
                "collect_error": e.message,
            }));
        }
    }

    /// The text of a plain file a tool is about to delete or rename, read only while the session
    /// collects (behaviour 46); `None` for a folder, a link or a file that is not text.
    pub(crate) fn collected_text(&self, file: &Path) -> Option<String> {
        self.collecting_set()?;
        let meta = file.symlink_metadata().ok()?;
        if !meta.is_file() || meta.len() > MAX_TEXT_BYTES as u64 {
            return None;
        }
        std::fs::read_to_string(file).ok()
    }

    /// Records files a tool deleted, with the text they had (behaviour 46).
    pub(crate) async fn collect_deleted(&self, texts: Vec<(PathBuf, String)>) {
        let writes = texts.into_iter().map(|(p, t)| (p, Some(t), None)).collect();
        self.collect_written(writes).await;
    }

    fn collect_into(&self, id: &str, tool: &str, writes: Vec<Written>) -> Result<(), McpError> {
        let mut set = self.load_set(id)?;
        let root = self.canonical_root()?;
        let mut collected = Vec::new();
        let mut skipped = Vec::new();
        for (file, before, after) in writes {
            if before == after {
                continue;
            }
            // Outside the workspace, or in `.ferris-idea/` and `.git/`: not a project file.
            let Some(rel) = relative(&root, &file) else {
                continue;
            };
            let Ok(rel) = change_set::check_path(&rel) else {
                continue;
            };
            let too_large = [&before, &after]
                .iter()
                .any(|t| t.as_ref().is_some_and(|t| t.len() > MAX_TEXT_BYTES));
            let full = set.file(&rel).is_none() && set.files.len() >= MAX_FILES;
            if self.secret_family(&rel).is_some() || too_large || full {
                skipped.push(rel);
                continue;
            }
            record(&mut set, &rel, before, after);
            collected.push(rel);
        }
        if collected.is_empty() && skipped.is_empty() {
            return Ok(());
        }
        let caller = self.client_name();
        if !collected.is_empty() {
            super::note_set(&set.id, "collect", &collected);
            set.note(&format!("collect {tool}"), &caller, collected);
        }
        if !skipped.is_empty() {
            set.note(&format!("not collected {tool}"), &caller, skipped);
        }
        self.set_store().save(&set).map_err(set_error)
    }
}

/// `file` relative to the canonical workspace `root`, `/`-separated; a deleted file is resolved
/// through its folder.
pub(super) fn relative(root: &Path, file: &Path) -> Option<String> {
    let resolved = file.canonicalize().ok().or_else(|| {
        let parent = file.parent()?.canonicalize().ok()?;
        Some(parent.join(file.file_name()?))
    })?;
    let rel = resolved.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Records one written file in `set` (behaviour 45): a file the set applied last and that still
/// holds what it wrote takes the new text on top of its base; any other entry of the path is
/// replaced by a new applied one whose base is the text before this write. A file written back to
/// its base leaves the set.
fn record(set: &mut ChangeSet, rel: &str, before: Option<String>, after: Option<String>) {
    let before_hash = before.as_deref().map(text_hash);
    let extends = set.file(rel).is_some_and(|f| {
        f.status == FileStatus::Applied
            && f.applied.as_ref().map(|a| &a.written_hash) == Some(&before_hash)
    });
    let previous = if extends {
        set.files
            .iter()
            .position(|f| f.path == rel)
            .map(|i| set.files.remove(i))
    } else {
        set.files.retain(|f| f.path != rel);
        None
    };
    let (base, base_hash) = match previous {
        Some(f) => (f.base, f.base_hash),
        None => (before, before_hash),
    };
    if base == after {
        return;
    }
    let mut entry = FileEdit {
        path: rel.to_owned(),
        base,
        base_hash,
        proposed: after,
        status: FileStatus::Applied,
        rejected_hunks: Vec::new(),
        applied: None,
    };
    entry.applied = Some(Applied {
        hunks: entry.hunks().iter().map(|h| h.number).collect(),
        written_hash: entry.proposed.as_deref().map(text_hash),
        before_revision: None,
        time: change_set::now_ms(),
    });
    set.files.push(entry);
}
