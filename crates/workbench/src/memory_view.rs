//! The Memory tool window (`SPEC-0343` v3 behaviours 17–19): the stored entries this workspace
//! sees, by layer, each with its trust level, origin, date and validity, and Delete, Edit and
//! Confirm as mine. It reads and changes beside the person's grant file off the window's thread.
//! Delete of a task or project entry declares `write`; Delete of a user entry is reserved for the
//! person (behaviour 18); Edit, Save and Confirm as mine are reserved for the person in every
//! layer (behaviour 18b). The team layer of the project file stands between Project and User;
//! its Delete declares `write` and a team entry an agent wrote offers Confirm for the team
//! (v8 behaviour 23a). The model is [`crate::memory_model`].

use std::path::PathBuf;

use ferris_idea_core::memory::{Layer, NOTE, team::TEAM_FILE};
use gpui::{Context, Entity, FocusHandle, Window, div, prelude::*, px};

use crate::editor_view::EditorView;

use crate::memory_model::{self as model, EntryRow, Loaded, SESSION_NOTE};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::workbench_view::c;

/// What the window shows for a project on another machine (behaviour 17).
pub const REMOTE: &str = "Memory is shown for projects on this machine only";
/// What the window shows without entries (behaviour 17).
pub const EMPTY: &str = "No memory entries for this project";
/// The line below the Team heading (v8 behaviour 23a).
pub fn team_line() -> String {
    format!("Shared with the project in {TEAM_FILE}")
}

/// The Memory tool window.
pub struct MemoryToolView {
    root: PathBuf,
    /// The grant file the memory file lies beside.
    grant: Option<PathBuf>,
    focus: FocusHandle,
    loaded: Loaded,
    read_once: bool,
    busy: bool,
    /// The last message and whether it is a refusal.
    message: Option<(String, bool)>,
    remote: bool,
    /// The entry whose text is in the field (behaviour 18a).
    editing: Option<String>,
    field: Entity<EditorView>,
}

/// A change the window makes as the person.
enum Change {
    Delete(String),
    /// Entry, new text, confirm as mine.
    Edit(String, Option<String>, bool),
}

impl MemoryToolView {
    /// The window of the project at `root`, with the memory beside the grant file `grant`.
    pub fn new(root: PathBuf, grant: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        Self {
            root,
            grant,
            focus: cx.focus_handle(),
            loaded: Loaded::default(),
            read_once: false,
            busy: false,
            message: None,
            remote: false,
            editing: None,
            field: cx.new(EditorView::field),
        }
    }

    /// Focus handle of the window.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The entries as shown.
    pub fn entries(&self) -> &Loaded {
        &self.loaded
    }

    /// The entries were read at least once.
    pub fn loaded(&self) -> bool {
        self.read_once
    }

    /// A read or a deletion runs.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// The last message and whether it is a refusal.
    pub fn message(&self) -> Option<(&str, bool)> {
        self.message.as_ref().map(|(m, e)| (m.as_str(), *e))
    }

    /// Uses the grant file `grant` from now on.
    pub fn set_grant(&mut self, grant: Option<PathBuf>) {
        self.grant = grant;
    }

    /// Marks the project as one on another machine (behaviour 17).
    pub fn set_remote(&mut self, remote: bool, cx: &mut Context<Self>) {
        self.remote = remote;
        cx.notify();
    }

    /// Reads the entries again in the background (behaviour 17).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.run(None, cx);
    }

    /// Deletes entry `id` as the person, then reads again (behaviour 18).
    pub fn delete(&mut self, id: &str, cx: &mut Context<Self>) {
        self.run(Some(Change::Delete(id.to_owned())), cx);
    }

    /// The entry whose text is in the field (behaviour 18a).
    pub fn editing(&self) -> Option<&str> {
        self.editing.as_deref()
    }

    /// Puts entry `id`'s text in the field (behaviour 18a); another entry's change is dropped.
    pub fn start_edit(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(text) = self
            .loaded
            .rows
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.text.clone())
        else {
            return;
        };
        self.editing = Some(id.to_owned());
        self.field.update(cx, |f, cx| f.set_text(&text, cx));
        cx.notify();
    }

    /// Puts `text` in the field.
    pub fn set_edit_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Drops the change in the field.
    pub fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        cx.notify();
    }

    /// Saves the field's text as the person's change, keeping author and trust (behaviour 18a).
    pub fn save_edit(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.editing.clone() else {
            return;
        };
        let text = self.field.read(cx).state.buffer.text();
        self.run(Some(Change::Edit(id, Some(text), false)), cx);
    }

    /// Makes entry `id` the person's: author the person, trust `user` (behaviour 18b).
    pub fn confirm(&mut self, id: &str, cx: &mut Context<Self>) {
        self.run(Some(Change::Edit(id.to_owned(), None, true)), cx);
    }

    fn run(&mut self, change: Option<Change>, cx: &mut Context<Self>) {
        if self.remote || self.busy {
            return;
        }
        let Some(grant) = self.grant.clone() else {
            self.read_once = true;
            self.message = Some(("No settings folder: memory cannot be read".into(), true));
            cx.notify();
            return;
        };
        self.busy = true;
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let done = change.map(|change| match change {
                Change::Delete(id) => model::delete(&grant, &root, &id),
                Change::Edit(id, text, confirm) => model::edit(&grant, &root, &id, text, confirm),
            });
            (done, model::read(&grant, &root))
        });
        cx.spawn(async move |this, cx| {
            let (done, loaded) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                // A saved change closes the field; a refused one keeps it for another try.
                if matches!(done, Some(Ok(_))) {
                    this.editing = None;
                }
                this.read_once = true;
                this.loaded = loaded;
                this.message = done.map(|d| match d {
                    Ok(m) => (m, false),
                    Err(e) => (e, true),
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// A small button of a row: `label`, its test id `memory-<first word of label>-<id>`, its
    /// effect, and whether it is reserved for the person and why.
    fn button(
        &self,
        label: &'static str,
        id: &str,
        effect: Effect,
        reserved: Option<Reserved>,
        cx: &mut Context<Self>,
        handler: impl Fn(&mut Self, &str, &mut Context<Self>) + 'static,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let key = label.split(' ').next().unwrap_or(label).to_lowercase();
        let test_id = format!("memory-{key}-{id}");
        let mut sem = Semantics::new(Role::Button)
            .name(label)
            .test_id(test_id.clone())
            .enabled(!self.busy)
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(reserved) = reserved {
            sem = sem.reserved(reserved);
        }
        let id = id.to_owned();
        div()
            .id(gpui::SharedString::from(test_id))
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(label)
            .semantics(sem)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                handler(this, &id, cx);
            }))
            .into_any_element()
    }

    fn entry_row(&self, r: &EntryRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        // The user layer is the person's own settings (behaviour 18).
        let delete_reserved = (r.layer == Layer::User).then_some(Reserved::Settings);
        let delete = self.button(
            "Delete",
            &r.id,
            Effect::Write,
            delete_reserved,
            cx,
            |t, id, cx| t.delete(id, cx),
        );
        // Only the person edits and confirms (behaviours 18a and 18b).
        let person = Some(Reserved::Decision);
        let edit = self.button("Edit", &r.id, Effect::Write, person, cx, |t, id, cx| {
            t.start_edit(id, cx)
        });
        // A team entry becomes a member's, never the person's own (v8 behaviour 23a).
        let confirm_label = if r.layer == Layer::Team {
            "Confirm for the team"
        } else {
            "Confirm as mine"
        };
        let confirm = (!r.mine).then(|| {
            self.button(
                confirm_label,
                &r.id,
                Effect::Write,
                person,
                cx,
                |t, id, cx| t.confirm(id, cx),
            )
        });
        let editor = (self.editing.as_deref() == Some(r.id.as_str())).then(|| {
            div()
                .pt_1()
                .flex()
                .gap_1()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(crate::metrics::field_frame().child(self.field.clone()))
                        .semantics(
                            Semantics::new(Role::TextInput)
                                .name("Entry text")
                                .test_id("memory-edit-field"),
                        ),
                )
                .child(
                    self.button("Save", &r.id, Effect::Write, person, cx, |t, _, cx| {
                        t.save_edit(cx)
                    }),
                )
                .child(
                    self.button("Cancel", &r.id, Effect::None, None, cx, |t, _, cx| {
                        t.cancel_edit(cx)
                    }),
                )
        });
        let meta_color = if r.untrusted {
            p.status_text(Status::Warning)
        } else {
            p.ui_dim
        };
        div()
            .px_2()
            .py_1()
            .flex()
            .gap_2()
            .items_start()
            .when(r.expired, |d| d.opacity(0.6))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .whitespace_normal()
                            .text_color(c(p.ui_text))
                            .child(r.text.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(meta_color))
                            .child(r.meta.clone()),
                    )
                    .children(editor),
            )
            .child(edit)
            .children(confirm)
            .child(delete)
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(r.text.clone())
                    .value(r.meta.clone())
                    .test_id(format!("memory-entry-{}", r.id))
                    .effects(&[Effect::None]),
            )
    }
}

impl Render for MemoryToolView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let message = if self.remote {
            Some((REMOTE.to_owned(), false))
        } else if self.message.is_some() {
            self.message.clone()
        } else if self.read_once && self.loaded.rows.is_empty() {
            Some((EMPTY.to_owned(), false))
        } else {
            None
        };
        let refresh = div()
            .id("memory-refresh")
            .h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child("Refresh")
            .semantics(
                Semantics::new(Role::Button)
                    .name("Refresh")
                    .test_id("memory-refresh")
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.message = None;
                this.refresh(cx);
            }));
        let warn = c(p.status_text(Status::Warning));
        let mut list = div()
            .id("memory-list")
            .flex_1()
            .min_h_0()
            .px_1()
            .overflow_y_scroll()
            .children(self.loaded.problems.iter().map(|problem| {
                div()
                    .px_2()
                    .text_color(warn)
                    .whitespace_normal()
                    .child(problem.clone())
            }));
        for (layer, title) in [
            (Layer::Task, "Task"),
            (Layer::Project, "Project"),
            (Layer::Team, "Team"),
            (Layer::User, "User"),
        ] {
            let rows: Vec<EntryRow> = self.loaded.of(layer).cloned().collect();
            if rows.is_empty() {
                continue;
            }
            let heading = format!("{title} ({})", rows.len());
            list = list
                .child(
                    div()
                        .mt_2()
                        .px_2()
                        .text_color(c(p.ui_muted))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(heading.clone())
                        .semantics(
                            Semantics::new(Role::Heading)
                                .name(heading)
                                .test_id(format!("memory-layer-{}", layer.name())),
                        ),
                )
                .when(layer == Layer::Team, |d| {
                    d.child(
                        div()
                            .px_2()
                            .text_xs()
                            .text_color(c(p.ui_dim))
                            .child(team_line()),
                    )
                })
                .children(
                    rows.iter()
                        .map(|r| self.entry_row(r, cx))
                        .collect::<Vec<_>>(),
                );
        }
        div()
            .id("memory-tool-window")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(c(p.island))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(refresh)
                    .when_some(message, |d, (text, error)| {
                        d.child(
                            div()
                                .text_color(c(if error {
                                    p.status_text(Status::Error)
                                } else {
                                    p.ui_dim
                                }))
                                .child(text.clone())
                                .semantics(
                                    Semantics::new(Role::Status)
                                        .name(text)
                                        .test_id("memory-message"),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .whitespace_normal()
                    .child(format!("{NOTE} {SESSION_NOTE}.")),
            )
            .child(
                list.semantics(
                    Semantics::new(Role::List)
                        .name("Memory entries")
                        .test_id("memory-list"),
                ),
            )
    }
}
