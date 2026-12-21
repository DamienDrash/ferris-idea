//! Local projects through the in-process path (`SPEC-0317` v14, v17): a local folder opens as
//! the `local://` window, and an agent's edit of a file whose document store holds
//! it goes to that store and becomes one undo step of the window's editor.

use std::path::{Path, PathBuf};

use ferris_idea_editor::documents::{DocumentEdit, DocumentEdited, DocumentRegistry};
use ferris_idea_remote::local::LOCAL;
use ferris_idea_remote::{HostSpec, LiveProject, ServeOptions, Timing};
use gpui::{App, Context, Entity};

use super::WorkbenchView;
use super::remote_project::{open_link, open_live_window, recovery_dir, state_dir};

/// What a change of files of several holders is refused with (detail 4).
const SPANS: &str = "the change spans project windows of different kinds; apply it per window";

/// Opens local folder `root` as the `local://` window, or brings that window to the front, and
/// then `file` in it (detail 1). Returns whether a new window was opened.
pub fn open_local_in_process(
    root: &Path,
    file: Option<&Path>,
    cx: &mut App,
) -> Result<bool, String> {
    let folder = ferris_idea_remote::local::local_folder(&root.display().to_string())
        .map_err(|e| e.to_string())?;
    let shown = folder.display().to_string();
    let (live, new) = match ferris_idea_remote::live::find(LOCAL, &shown) {
        Some(live) => (live, false),
        None => {
            let base = state_dir(cx).ok_or("no settings folder for remote projects")?;
            let link = open_link(
                HostSpec::Local,
                &shown,
                ServeOptions::default(),
                recovery_dir(&base),
                &[],
            )
            .map_err(|e| e.to_string())?;
            (LiveProject::start(link, Timing::default()), true)
        }
    };
    let handle = open_live_window(live, cx)?;
    // The folder is an open project of this computer: it is in the recent projects and served to
    // agents as a local window is (`SPEC-0317` v17 detail 17).
    if crate::project_windows::project_window(&folder, cx) != Some(handle) {
        crate::project_windows::register_window(&folder, handle, cx);
    }
    if let Some(rel) = file.and_then(|f| f.strip_prefix(&folder).ok()) {
        let rel = rel.to_string_lossy().replace('\\', "/");
        let bench = handle
            .downcast::<WorkbenchView>()
            .ok_or("the window is no project window")?;
        bench
            .update(cx, |b, window, cx| {
                if let Some(p) = b.remote_local_path(&rel) {
                    b.open(&p, window, cx);
                }
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(new)
}

impl WorkbenchView {
    /// The window's path of the open file `key` when this window's `local://` store holds it.
    fn store_path(&self, key: &Path) -> Option<PathBuf> {
        let r = self.remote_project.as_ref()?;
        if r.live.host() != LOCAL {
            return None;
        }
        let rel = key.strip_prefix(Path::new(&r.live.folder())).ok()?;
        let p = r.stand_in.join(rel);
        self.remote_doc_name(&p).map(|_| p)
    }

    /// An agent's change of open files that a document store holds (details 3 and 4): `None`
    /// when no file of `edits` is held by a store, so the editors take it as before.
    pub(super) fn store_change(
        edits: &[DocumentEdit],
        cx: &mut App,
    ) -> Option<Result<Vec<DocumentEdited>, (PathBuf, String)>> {
        let registry = DocumentRegistry::global();
        let held: Vec<bool> = edits
            .iter()
            .map(|e| registry.held_by_store(&e.path))
            .collect();
        if !held.iter().any(|h| *h) {
            return None;
        }
        let benches = crate::project_windows::workbenches(cx);
        let mut window: Option<Entity<WorkbenchView>> = None;
        for (edit, held) in edits.iter().zip(held) {
            let key = DocumentRegistry::key(&edit.path);
            let found = held
                .then(|| {
                    benches
                        .iter()
                        .find(|b| b.read(cx).store_path(&key).is_some())
                        .cloned()
                })
                .flatten();
            let same = match (&window, &found) {
                (_, None) => false,
                (None, Some(_)) => true,
                (Some(w), Some(f)) => w == f,
            };
            if !same {
                return Some(Err((edit.path.clone(), SPANS.into())));
            }
            window = found;
        }
        let bench = window?;
        Some(bench.update(cx, |b, cx| b.store_apply(edits, cx)))
    }

    /// Applies `edits`, all held by this window's store: the editors meet their replicas first,
    /// the store takes the change, and each editor takes its part as one undo step (details 3
    /// and 5).
    fn store_apply(
        &mut self,
        edits: &[DocumentEdit],
        cx: &mut Context<Self>,
    ) -> Result<Vec<DocumentEdited>, (PathBuf, String)> {
        let first = edits.first().map(|e| e.path.clone()).unwrap_or_default();
        let paths: Vec<PathBuf> = edits
            .iter()
            .filter_map(|e| self.store_path(&DocumentRegistry::key(&e.path)))
            .collect();
        for p in &paths {
            self.remote_sync(p, cx);
        }
        let Some(r) = self.remote_project.as_ref() else {
            return Err((first, "the window has no project of this computer".into()));
        };
        let live = r.live.clone();
        let docs: Vec<String> = paths
            .iter()
            .filter_map(|p| self.remote_doc_name(p))
            .collect();
        // What the user typed reaches the store before the agent's revision is checked.
        if !live.with(|l| l.session().settle(std::time::Duration::from_secs(5))) {
            return Err((
                first,
                "the window's typing did not reach the store in time".into(),
            ));
        }
        let registry = DocumentRegistry::global();
        for e in edits {
            registry
                .check_edit(e)
                .map_err(|why| (e.path.clone(), why))?;
        }
        let done = live
            .agent_change(edits, &docs)
            .map_err(|why| (first, why))?;
        for p in &paths {
            self.remote_meet(p, true, cx);
        }
        cx.notify();
        Ok(done)
    }
}
