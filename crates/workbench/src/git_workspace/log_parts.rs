//! What the Git workspace (`SPEC-0389`) takes from the Git log: the same history, labels, commit
//! menu and details, without a second implementation. A child module of the log's view, since it
//! hands out the view's own parts.

use std::path::Path;

use ferris_idea_vcs::{CommitInfo, GitError, Repo, WorkspaceRefs};
use gpui::{Context, prelude::*};

use super::{BranchName, GitLogView, Label, Palette, graph_cell, label_chip, lane_colors};
use crate::git_graph::GraphRow;
use crate::workbench_view::HostCall;

/// The names, stashes and worktrees of the host repository.
pub(super) fn host_refs(host: &HostCall) -> Result<WorkspaceRefs, String> {
    let v = host("git.workspace", serde_json::json!({}))?;
    serde_json::from_value(v).map_err(|e| e.to_string())
}

/// Reads them where the project is.
pub(crate) fn read_refs(root: &Path, host: Option<&HostCall>) -> Result<WorkspaceRefs, String> {
    match host {
        Some(host) => host_refs(host),
        None => Repo::discover(root)
            .and_then(|r| r.workspace_refs())
            .map_err(|e: GitError| e.to_string()),
    }
}

impl GitLogView {
    /// A history for the Git workspace: commits of every branch, also of a host repository, with
    /// names, stashes and worktrees.
    pub(crate) fn for_workspace(
        root: &Path,
        host: Option<HostCall>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::new(root, cx);
        view.for_workspace = true;
        match host {
            Some(host) => view.set_remote(host, cx),
            None => view.reload(cx),
        }
        view
    }

    pub(crate) fn refs(&self) -> Option<&WorkspaceRefs> {
        self.workspace.as_ref()
    }

    /// Takes a later reading; `true` when names moved, so the history has to be read again.
    pub(crate) fn take_refs(&mut self, refs: WorkspaceRefs) -> bool {
        let moved = self
            .workspace
            .as_ref()
            .is_some_and(|w| w.labels != refs.labels || w.stashes != refs.stashes);
        self.workspace = Some(refs);
        moved
    }

    /// The commits read, or `None` while the first reading runs.
    pub(crate) fn commits(&self) -> Option<&[CommitInfo]> {
        self.commits.as_deref()
    }

    /// Indices of the commits the filter lets through.
    pub(crate) fn shown(&self) -> &[usize] {
        &self.shown
    }

    pub(crate) fn branch_names(&self) -> &[BranchName] {
        &self.branches
    }

    /// Why the history or the filter is not usable.
    pub(crate) fn problem(&self) -> Option<String> {
        self.text_error
            .as_ref()
            .map(|e| ferris_idea_i18n::t!("git-bad-regex", why = e.to_string()))
            .or_else(|| self.error.clone())
    }

    pub(crate) fn labels_of(&self, id: &str) -> Vec<Label> {
        self.labels_for(id)
    }

    /// `(how long ago or the date, now)` as the log writes it.
    pub(crate) fn date_of(&self, commit: &CommitInfo) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        super::date_text(commit.time, now, &self.zone, &self.style)
    }

    pub(crate) fn time_text(&self, time: i64) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        super::date_text(time, now, &self.zone, &self.style)
    }

    /// Nothing is selected: a row of open changes is.
    pub(crate) fn unselect(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        self.load_details(cx);
        cx.notify();
    }

    /// Opens the commit menu of the listed commit `id`.
    pub(crate) fn menu_of(
        &mut self,
        id: &str,
        at: Option<gpui::Point<gpui::Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let commits = self.commits.as_deref().unwrap_or_default();
        let row = self.shown.iter().position(|&i| commits[i].id == id);
        if let Some(row) = row {
            self.open_commit_menu(row, at, cx);
        }
    }

    pub(crate) fn menu_open(&self) -> bool {
        self.commit_menu.is_some()
    }

    pub(crate) fn menu_key(&mut self, key: &str, text: Option<&str>, cx: &mut Context<Self>) {
        self.on_commit_menu_key(key, text, cx);
    }

    pub(crate) fn menu_element(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        self.commit_menu_view(cx)
    }

    pub(crate) fn details_element(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        self.details_pane(cx)
    }

    /// Up, Down and Enter in the files of the selected commit.
    pub(crate) fn file_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let files = self.details.as_ref().map_or(0, |d| d.changes.len());
        self.in_files = true;
        match key {
            "down" => self.file = (self.file + 1).min(files.saturating_sub(1)),
            "up" => self.file = self.file.saturating_sub(1),
            "home" => self.file = 0,
            "end" => self.file = files.saturating_sub(1),
            "enter" => self.open_file(cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// The files of the commit no longer have the keys.
    pub(crate) fn leave_files(&mut self) {
        self.in_files = false;
    }
}

/// Lanes, lines and dot of one row, `height` points high, and its labels, as the log draws them.
pub(crate) fn row_graph(row: &GraphRow, lanes: usize) -> gpui::AnyElement {
    let width = lanes.min(super::MAX_LANES) as f32 * super::LANE + 4.;
    graph_cell(row.clone(), width, lane_colors(Palette::current()))
}

pub(crate) fn chip(label: &Label) -> gpui::AnyElement {
    label_chip(label, Palette::current()).into_any_element()
}
