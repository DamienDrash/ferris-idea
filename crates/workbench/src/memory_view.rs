//! The Memory tool window (`SPEC-0343` v3 behaviours 17–19): the stored entries this workspace
//! sees, by layer, each with its trust level, origin, date and validity, and Delete, Edit and
//! Confirm as mine. It reads and changes beside the person's grant file off the window's thread.
//! Delete of a task or project entry declares `write`; Delete of a user entry is reserved for the
//! person (behaviour 18); Edit, Save and Confirm as mine are reserved for the person in every
//! layer (behaviour 18b). The team layer of the project file stands between Project and User;
//! its Delete declares `write` and a team entry an agent wrote offers Confirm for the team
//! (v8 behaviour 23a). The model is [`crate::memory_model`].

use crate::said::Said;
use ferris_idea_i18n::{protected, t};
use std::path::PathBuf;
use std::rc::Rc;

use ferris_idea_core::memory::{Layer, team::TEAM_FILE};
use gpui::{Context, Entity, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use crate::editor_view::EditorView;

use crate::dialog_keys::Control;
use crate::memory_model::{self as model, EntryRow, Loaded};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::tool_keys::{Press, ToolKey, ToolKeys};
use crate::workbench_view::c;

/// The line below the Team heading (v8 behaviour 23a).
pub fn team_line() -> String {
    t!("memory-team-line", file = TEAM_FILE)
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
    message: Option<(Said, bool)>,
    /// The language the entries were read in.
    language: u64,
    /// The next read is for another language: what the window said stays.
    keep_message: bool,
    remote: bool,
    /// The entry whose text is in the field (behaviour 18a).
    editing: Option<String>,
    field: Entity<EditorView>,
    /// The buttons by keyboard.
    keys: ToolKeys<Self>,
}

/// A change the window makes as the person.
enum Change {
    Delete(String),
    /// Entry, new text, confirm as mine.
    Edit(String, Option<String>, bool),
}

/// What a button does with its entry.
type Handler = dyn Fn(&mut MemoryToolView, &str, &mut Context<MemoryToolView>);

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
            language: ferris_idea_i18n::revision(),
            keep_message: false,
            remote: false,
            editing: None,
            field: cx.new(EditorView::field),
            keys: ToolKeys::new(),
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
    pub fn message(&self) -> Option<(String, bool)> {
        self.message.as_ref().map(|(m, e)| (m.text(), *e))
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
            let why = Said::new(|| t!("memory-no-settings"));
            self.message = Some((why, true));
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
                // What a key was about to decide may read otherwise now.
                this.keys.content_changed();
                this.loaded = loaded;
                if !std::mem::take(&mut this.keep_message) || done.is_some() {
                    this.message = done.map(|d| match d {
                        Ok(m) => (m, false),
                        Err(e) => (Said::from(e), true),
                    });
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// A small button of a row: `label`, its test id `memory-<first word of label>-<id>`, its
    /// effect, and whether it is reserved for the person and why.
    #[allow(clippy::too_many_arguments)]
    fn button(
        &self,
        label: &str,
        key: &str,
        id: &str,
        effect: Effect,
        reserved: Option<Reserved>,
        cx: &mut Context<Self>,
        handler: impl Fn(&mut Self, &str, &mut Context<Self>) + 'static,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let test_id = format!("memory-{key}-{id}");
        let mut sem = Semantics::new(Role::Button)
            .name(label)
            .test_id(test_id.clone())
            .enabled(!self.busy)
            .focused(self.keys.on(&test_id))
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(reserved) = reserved {
            sem = sem.reserved(reserved);
        }
        // Whatever is reserved or writes takes only the person's key.
        let control =
            Control::button(test_id.clone()).decides(reserved.is_some() || effect == Effect::Write);
        let handler: Rc<Handler> = Rc::new(handler);
        let (id, by_key, of) = (id.to_owned(), handler.clone(), id.to_owned());
        let press: Press<Self> = Rc::new(move |this, _, cx| by_key(this, &of, cx));
        let button = div()
            .id(gpui::SharedString::from(test_id))
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(label.to_owned())
            .semantics(sem)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                handler(this, &id, cx);
            }));
        (self.keys.stop(control, true, press, button, cx)).into_any_element()
    }

    /// The keys of the buttons and of the field.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.read(cx).focus();
        if event.keystroke.key == "escape" && self.editing.is_some() {
            self.cancel_edit(cx);
            window.focus(&self.focus, cx);
            cx.stop_propagation();
            return;
        }
        match self.keys.key(event, &self.focus, window, cx) {
            ToolKey::Pass => return,
            ToolKey::Taken => {}
            ToolKey::Refused(why) => {
                self.message = Some((Said::new(move || why.text()), true));
            }
            ToolKey::Press(press) => {
                let before = self.editing.is_some();
                press(self, window, cx);
                // What opens a field gives it the keys.
                if !before && self.editing.is_some() {
                    window.focus(&field, cx);
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn entry_row(&self, r: &EntryRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        // Only the person edits and confirms (behaviours 18a and 18b).
        let person = Some(Reserved::Decision);
        let edit = self.button(
            &String::from(protected!("memory-edit")),
            "edit", // not-shown: part of the test id
            &r.id,
            Effect::Write,
            person,
            cx,
            |t, id, cx| t.start_edit(id, cx),
        );
        // A team entry becomes a member's, never the person's own (v8 behaviour 23a).
        let confirm_label = if r.layer == Layer::Team {
            String::from(protected!("memory-confirm-team"))
        } else {
            String::from(protected!("memory-confirm-mine"))
        };
        let confirm = (!r.mine).then(|| {
            self.button(
                &confirm_label,
                "confirm", // not-shown: part of the test id
                &r.id,
                Effect::Write,
                person,
                cx,
                |t, id, cx| t.confirm(id, cx),
            )
        });
        // The user layer is the person's own settings (behaviour 18).
        let delete_reserved = (r.layer == Layer::User).then_some(Reserved::Settings);
        let delete = self.button(
            &String::from(protected!("memory-delete")),
            "delete", // not-shown: part of the test id
            &r.id,
            Effect::Write,
            delete_reserved,
            cx,
            |t, id, cx| t.delete(id, cx),
        );
        let editor = (self.editing.as_deref() == Some(r.id.as_str())).then(|| {
            div()
                .pt_1()
                .flex()
                .gap_1()
                .items_center()
                .child(
                    self.keys.field(
                        "memory-edit-field",
                        self.field.read(cx).focus(),
                        crate::metrics::field_frame()
                            .child(self.field.clone())
                            .semantics(
                                Semantics::new(Role::TextInput)
                                    .name(t!("memory-entry-text"))
                                    .test_id("memory-edit-field"),
                            ),
                    ),
                )
                .child(self.button(
                    &String::from(protected!("memory-save")),
                    "save", // not-shown: part of the test id
                    &r.id,
                    Effect::Write,
                    person,
                    cx,
                    |t, _, cx| t.save_edit(cx),
                ))
                .child(self.button(
                    &String::from(protected!("memory-cancel")),
                    "cancel", // not-shown: part of the test id
                    &r.id,
                    Effect::None,
                    None,
                    cx,
                    |t, _, cx| t.cancel_edit(cx),
                ))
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // SPEC-0369: what was read is worded in the language it was read in, so it is read again.
        let language = ferris_idea_i18n::revision();
        if self.language != language && self.read_once && !self.remote && !self.busy {
            self.language = language;
            self.keep_message = true;
            self.refresh(cx);
        }
        self.keys.begin(window);
        let p = Palette::current();
        let message = if self.remote {
            Some((t!("memory-remote"), false))
        } else if self.message.is_some() {
            self.message.as_ref().map(|(m, e)| (m.text(), *e))
        } else if self.read_once && self.loaded.rows.is_empty() {
            Some((t!("memory-empty"), false))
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
            .child(t!("memory-refresh"))
            .semantics(
                Semantics::new(Role::Button)
                    .name(t!("memory-refresh"))
                    .test_id("memory-refresh")
                    .focused(self.keys.on("memory-refresh"))
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.message = None;
                this.refresh(cx);
            }));
        let press: Press<Self> = Rc::new(|this, _, cx| {
            this.message = None;
            this.refresh(cx);
        });
        let refresh =
            (self.keys).stop(Control::button("memory-refresh"), false, press, refresh, cx);
        let warn = c(p.status_text(Status::Warning));
        let mut list = div()
            .id("memory-list")
            .flex_1()
            .min_h_0()
            .px_1()
            .overflow_y_scroll()
            .track_scroll(&self.keys.scroll)
            .children(self.loaded.problems.iter().enumerate().map(|(i, problem)| {
                let said = crate::crate_words::said(problem);
                // Read out too: why an entry is missing is nowhere else.
                div()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(said.clone())
                            .test_id(format!("memory-problem-{i}")),
                    )
                    .px_2()
                    .text_color(warn)
                    .whitespace_normal()
                    .child(said)
            }));
        for (layer, title) in [
            (Layer::Task, t!("memory-layer-task")),
            (Layer::Project, t!("memory-layer-project")),
            (Layer::Team, t!("memory-layer-team")),
            (Layer::User, t!("memory-layer-user")),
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
        self.keys.end(&self.focus, window, cx);
        div()
            .id("memory-tool-window")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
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
                    .child(format!(
                        "{} {}",
                        protected!("memory-note"),
                        model::session_note()
                    )),
            )
            .child(
                list.semantics(
                    Semantics::new(Role::List)
                        .name(t!("memory-list"))
                        .test_id("memory-list"),
                ),
            )
    }
}
