//! Undo and Redo of a rename or a quick fix that the host carried out for this window in a project
//! room (`SPEC-0323` v29 behaviour 115). Which change an editor takes is decided in
//! [`crate::room_undo_model`]; the room takes back exactly that one by its group.

use ferris_idea_i18n::t;
use std::path::Path;
use std::time::Duration;

use ferris_idea_session::ErrorCode;
use gpui::Context;
use serde_json::{Value, json};

use super::WorkbenchView;
use crate::room_undo_model::{RoomChanges, Steps};

/// How long the host may take for one change.
const LIMIT: Duration = Duration::from_secs(30);

impl WorkbenchView {
    fn room_changes(&mut self) -> Option<&mut RoomChanges> {
        self.remote_project.as_mut().map(|r| &mut r.room.changes)
    }

    /// The newest own step of every open file, taken before the host is asked for a change: what is
    /// typed from then on counts as later.
    pub(super) fn own_steps(&self, cx: &Context<Self>) -> Steps {
        let step = |e: &gpui::Entity<crate::EditorView>| e.read(cx).state.buffer.top_step();
        self.editors
            .iter()
            .map(|(path, e)| (path.clone(), step(e).unwrap_or(0)))
            .collect()
    }

    /// The host answered a rename or a quick fix with `v`: in a room, Undo in its files takes the
    /// whole of it back from now on.
    pub(super) fn room_change_made(
        &mut self,
        v: &Value,
        name: String,
        steps: &Steps,
        cx: &mut Context<Self>,
    ) {
        let Some(group) = v["group"].as_u64() else {
            return;
        };
        let changed = v["changed"].as_array().into_iter().flatten();
        let files = changed
            .filter_map(Value::as_str)
            .filter_map(|doc| self.remote_local_path(doc))
            .collect();
        if let Some(changes) = self.room_changes() {
            changes.made(group, name, files, steps);
        }
        self.show_room_changes(cx);
    }

    /// ⌘Z (or ⇧⌘Z) in the editor of `path`, whose newest change is one of the room's.
    pub(super) fn room_undo(&mut self, path: &Path, redo: bool, cx: &mut Context<Self>) {
        let steps = self.own_steps(cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let Some(change) = r.room.changes.ask(path, redo) else {
            return;
        };
        let live = r.live.clone();
        let method = if redo { "room.redo" } else { "room.undo" };
        let group = change.group;
        let task = cx
            .background_executor()
            .spawn(async move { live.host_call(method, json!({ "group": group }), LIMIT) });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                let n = change.files();
                this.status = Some(match &done {
                    Ok(_) if redo => t!("d2-undo-redone", name = change.name.as_str(), n = n),
                    Ok(_) => t!("d2-undo-undone", name = change.name.as_str(), n = n),
                    Err(e) if redo => t!(
                        "d2-undo-cannot-redo",
                        name = change.name.as_str(),
                        why = e.message.as_str()
                    ),
                    Err(e) => t!(
                        "d2-undo-cannot-undo",
                        name = change.name.as_str(),
                        why = e.message.as_str()
                    ),
                });
                if let Some(changes) = this.room_changes() {
                    match done {
                        Ok(_) => changes.answered(group, !redo, &steps),
                        // Without a connection or the right for it, it can still be taken back later.
                        Err(e) => {
                            let later =
                                matches!(e.code, ErrorCode::Unavailable | ErrorCode::NotGranted);
                            changes.refused(group, !later);
                        }
                    }
                }
                this.show_room_changes(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// A new editor shows `path`, beside no other one or in a split.
    pub(super) fn room_changes_opened(&mut self, path: &Path, cx: &mut Context<Self>) {
        let counts_anew = self
            .editors
            .get(path)
            .is_some_and(|e| e.read(cx).state.buffer.top_step().is_none());
        let Some(changes) = self.room_changes().filter(|c| !c.is_empty()) else {
            return;
        };
        if counts_anew {
            changes.opened(path);
        }
        self.show_room_changes(cx);
    }

    /// `from` has the name `to` now.
    pub(super) fn room_changes_follow(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        if let Some(changes) = self.room_changes().filter(|c| !c.is_empty()) {
            changes.moved(from, to);
            self.show_room_changes(cx);
        }
    }

    /// The window has no place in a room any more.
    pub(super) fn room_changes_end(&mut self, cx: &mut Context<Self>) {
        if let Some(changes) = self.room_changes().filter(|c| !c.is_empty()) {
            changes.clear();
            self.show_room_changes(cx);
        }
    }

    /// Tells every view of every file whether a change of the room is newer than its own steps.
    fn show_room_changes(&mut self, cx: &mut Context<Self>) {
        let Some(changes) = self.remote_project.as_ref().map(|r| &r.room.changes) else {
            return;
        };
        for (path, editor) in &self.editors {
            let newer = changes.newer(path);
            for view in std::iter::once(editor.clone()).chain(self.twins(path)) {
                view.update(cx, |e, _| e.set_room_changes(newer));
            }
        }
    }
}
