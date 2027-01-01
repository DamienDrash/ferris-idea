//! The Tickets tool window (`SPEC-0352` v2 behaviours 30–37): a toolbar with Refresh and Show
//! Closed, the typed filter, the list of the workspace store's items and the selected item's
//! detail as plain text. What the rows are is [`crate::tickets_model`]; the workbench reads the
//! store in the background and sets it (`workbench_tickets.rs`). From v3 a person edits in it:
//! New, Edit, Comment and Move to (behaviours 38–45); the workbench writes what it asks for
//! ([`TicketsEvent::Write`]) through [`crate::tickets_edit`]. From v4 the toolbar chooses the
//! board: List, Kanban, Scrum, Gantt or Eisenhower (`tickets_plan_view.rs`); from v6 also Flow,
//! the cumulative flow diagram (`tickets_flow_view.rs`).

#[path = "tickets_baseline_view.rs"]
mod baseline;
#[path = "tickets_export_view.rs"]
mod export;
#[path = "tickets_flow_view.rs"]
mod flow;
#[path = "tickets_lean_view.rs"]
mod lean;
#[path = "tickets_plan_view.rs"]
mod plan;
#[path = "tickets_roadmap_view.rs"]
mod roadmap;
#[path = "tickets_scrumban_view.rs"]
mod scrumban;
#[path = "tickets_stages_view.rs"]
mod stages;
#[path = "tickets_todo_view.rs"]
mod todo;

use std::ops::Range;

use ferris_idea_core::tickets::board::{Board, BoardSettings, Lanes, View, WIP_MAX};
use ferris_idea_core::tickets::scrumban::Trigger;
use ferris_idea_core::tickets::{Kind, Loaded, Priority, State, StoreKind};
use ferris_idea_i18n::t;
use ferris_idea_ui::tooltip::Control;
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, UniformListScrollHandle, Window, div,
    prelude::*, px, uniform_list,
};

use crate::editor_view::EditorView;
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tickets_edit::{Draft, Edit};
use crate::tickets_model::{Row, TicketsModel};
use crate::tickets_view::plan::IterForm;
use crate::tickets_words as words;
use crate::tips::Tipped;
use crate::workbench_view::c;

// not-shown-from: agents read these; the window shows tooltips.ftl (SPEC-0369), compared in tips.rs.
static REFRESH: Control =
    Control::new("tickets-refresh", "Refresh").detail("Reads the tickets of this project again");
static SHOW_CLOSED: Control = Control::new("tickets-show-closed", "Show Closed")
    .detail("Lists done, cancelled and failed tickets too");
/// The board choice in the toolbar's order of [`View::ALL`] (v4 behaviour 59).
static VIEWS: [Control; 10] = [
    Control::new("tickets-view-list", "List").detail("Shows the tickets as a list"),
    Control::new("tickets-view-board", "Kanban")
        .detail("Shows the tickets as a Kanban board with a column per state"),
    Control::new("tickets-view-scrum", "Scrum")
        .detail("Shows the backlog, the iteration, its burndown and the velocity"),
    Control::new("tickets-view-gantt", "Gantt")
        .detail("Shows the schedule by the critical path method"),
    Control::new("tickets-view-eisenhower", "Eisenhower")
        .detail("Shows the open tickets by importance and urgency"),
    Control::new("tickets-view-flow", "Flow")
        .detail("Shows the cumulative flow diagram: the tickets per state and day"),
    Control::new("tickets-view-todo", "To do")
        .detail("Shows the open tickets as a checklist beside their Gantt bars"),
    Control::new("tickets-view-scrumban", "Scrumban")
        .detail("Shows an iteration as a Kanban board beside the backlog it pulls from"),
    Control::new("tickets-view-lean", "Lean")
        .detail("Shows flow, the value stream, cycle times and the Kaizen board"),
    Control::new("tickets-view-roadmap", "Roadmap")
        .detail("Shows the epics and milestones on a timeline by month or quarter"),
];
static EXPORT: Control = Control::new("tickets-export", "Export")
    .detail("Copies or saves the board shown as CSV or Markdown");
static STAGES: Control = Control::new("tickets-stages-open", "Stages…")
    .detail("Joins adjacent columns of the Kanban board into named stages with one limit");
static LANES: Control = Control::new("tickets-swimlanes", "Swimlanes")
    .detail("Groups the board's cards by assignee or kind");
static NEW: Control = Control::new("tickets-new", "New").detail("Writes a new ticket");
static EDIT: Control =
    Control::new("tickets-edit", "Edit").detail("Changes the selected ticket's fields");

// not-shown-to-here

/// Every control above, for the test of the tooltips' texts.
#[cfg(test)]
pub(crate) fn controls() -> Vec<&'static Control> {
    let single = [
        &REFRESH,
        &SHOW_CLOSED,
        &EXPORT,
        &STAGES,
        &LANES,
        &NEW,
        &EDIT,
    ];
    VIEWS.iter().chain(single).collect()
}

/// A field of the New and Edit form (behaviour 39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormField {
    /// The title, one line.
    Title,
    /// The assignee.
    Assignee,
    /// The labels.
    Labels,
    /// The description.
    Description,
    /// The estimate (v4 behaviour 57).
    Estimate,
    /// The iteration's name.
    Iteration,
    /// The start date.
    Start,
    /// The due date.
    Due,
    /// The duration in days.
    Duration,
}

impl FormField {
    const ALL: [FormField; 9] = [
        Self::Title,
        Self::Assignee,
        Self::Labels,
        Self::Description,
        Self::Estimate,
        Self::Iteration,
        Self::Start,
        Self::Due,
        Self::Duration,
    ];

    /// The name in test ids; [`words::field`] shows it.
    fn name(self) -> &'static str {
        // not-shown-from: names, tickets_words shows them in the window's language
        match self {
            Self::Title => "Title",
            Self::Assignee => "Assignee",
            Self::Labels => "Labels",
            Self::Description => "Description",
            Self::Estimate => "Estimate",
            Self::Iteration => "Iteration",
            Self::Start => "Start",
            Self::Due => "Due",
            Self::Duration => "Duration",
        }
        // not-shown-to-here
    }
}

/// The New or Edit form in place of the detail (behaviours 39–41).
struct Form {
    /// The item edited; `None` for New.
    id: Option<String>,
    /// The values when the form opened.
    before: Draft,
    kind: Kind,
    priority: Priority,
    urgent: bool,
    fields: [Entity<EditorView>; 9],
}

/// What the window asks the workbench to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketsEvent {
    /// Read the store again (behaviour 31).
    Refresh,
    /// Write a person's change (behaviours 38–44); the answer comes back through
    /// [`TicketsToolView::written`].
    Write(Box<Edit>),
    /// Keep the person's board settings (v3 behaviour 52).
    SaveBoard(BoardSettings),
}

/// A card being dragged on the board: the item's id only (v3 behaviour 55).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDrag {
    /// The item's id.
    pub id: String,
    /// What follows the pointer.
    pub title: String,
}

/// The Tickets tool window.
pub struct TicketsToolView {
    model: TicketsModel,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    form: Option<Form>,
    comment: Entity<EditorView>,
    /// The To do board's add line (v7 behaviour 107).
    todo_add: Entity<EditorView>,
    /// Why the last change was not written (behaviours 41, 43).
    note: Option<String>,
    /// A write runs (behaviour 44).
    busy: bool,
    /// The state of the card pressed for a drag (v3 behaviour 49).
    drag_from: Option<State>,
    /// New Iteration or Edit Iteration in place of the detail (v4 behaviour 62).
    iter_form: Option<IterForm>,
    /// Export ▾ is open (v6 behaviour 86).
    exporting: bool,
    /// What the last export did.
    info: Option<String>,
    /// The note shown once the write under way is done: a pull whose state was refused
    /// (v7 behaviour 99).
    after_write: Option<String>,
    /// The name field of Save Baseline… while it is open (v7 behaviour 113).
    baseline_name: Option<Entity<EditorView>>,
    /// Stages… in place of the detail while it is open (v7 behaviour 93).
    stages_form: Option<Vec<stages::StageRow>>,
}

impl EventEmitter<TicketsEvent> for TicketsToolView {}

impl TicketsToolView {
    /// The window before its first read; `remote` for a project opened over SSH (behaviour 36).
    pub fn new(remote: bool, cx: &mut Context<Self>) -> Self {
        Self {
            model: TicketsModel::new(remote),
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            form: None,
            comment: cx.new(EditorView::field),
            todo_add: cx.new(EditorView::field),
            note: None,
            busy: false,
            drag_from: None,
            iter_form: None,
            exporting: false,
            info: None,
            after_write: None,
            baseline_name: None,
            stages_form: None,
        }
    }

    /// Says what an export did, in the muted colour under the window.
    fn set_info(&mut self, info: String, cx: &mut Context<Self>) {
        self.info = Some(info);
        cx.notify();
    }

    /// A button of a row without a static control (Export ▾).
    fn plain_button(
        &self,
        id: &'static str,
        title: String,
        cx: &mut Context<Self>,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        div()
            .id(id)
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(title.clone())
            .semantics(
                Semantics::new(Role::Button)
                    .name(title)
                    .test_id(id)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                click(this, window, cx);
            }))
            .into_any_element()
    }

    /// Sets the person's board settings as read (v3 behaviour 52).
    pub fn set_board_settings(&mut self, settings: BoardSettings, cx: &mut Context<Self>) {
        self.model.set_board_settings(settings);
        cx.notify();
    }

    fn change_board(&mut self, change: impl FnOnce(&mut BoardSettings), cx: &mut Context<Self>) {
        let mut settings = self.model.board_settings().clone();
        change(&mut settings);
        self.model.set_board_settings(settings.clone());
        cx.emit(TicketsEvent::SaveBoard(settings));
        cx.notify();
    }

    /// The board: List, Kanban, Scrum, Gantt, Eisenhower or Flow (v4 behaviour 59, v6 82).
    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.change_board(|s| s.view = view, cx);
    }

    /// The Flow board's period, 14, 30 or 90 days (v6 behaviour 82).
    pub fn set_flow_days(&mut self, days: u32, cx: &mut Context<Self>) {
        self.change_board(
            |s| {
                let _ = s.set_flow_days(days);
            },
            cx,
        );
    }

    /// The swimlanes (v3 behaviour 51).
    pub fn set_lanes(&mut self, lanes: Lanes, cx: &mut Context<Self>) {
        self.change_board(|s| s.lanes = lanes, cx);
    }

    /// − and + of a column header: the WIP limit of `state` one lower or higher; − at 1
    /// removes it (v3 behaviour 50).
    pub fn step_wip(&mut self, state: State, up: bool, cx: &mut Context<Self>) {
        let now = self
            .model
            .board_settings()
            .wip
            .get(&state)
            .copied()
            .unwrap_or(0);
        let next = if up {
            (now + 1).min(WIP_MAX)
        } else {
            now.saturating_sub(1)
        };
        self.change_board(|s| drop(s.set_wip(state, next)), cx);
    }

    /// A card dropped on the column of `to`: the state changes along the table, or the reason is
    /// shown and nothing is written (v3 behaviour 49).
    pub fn drop_card(&mut self, id: &str, to: State, cx: &mut Context<Self>) {
        self.move_card(id, to, Vec::new(), cx);
    }

    /// [`Self::drop_card`] that also writes `ranks` once the state changed (v7 behaviour 96).
    pub(crate) fn move_card(
        &mut self,
        id: &str,
        to: State,
        ranks: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        self.drag_from = None;
        if self.pull(id, to, cx) {
            return;
        }
        match self.model.drop_target(id, to) {
            None => {}
            Some(Err(why)) if why.is_empty() => {}
            Some(Err(why)) => {
                self.note = Some(why);
                cx.notify();
            }
            Some(Ok(to)) => {
                self.model.select_id(id.to_owned());
                let id = id.to_owned();
                let edit = if ranks.is_empty() {
                    Edit::Move { id, to }
                } else {
                    Edit::MoveRanked { id, to, ranks }
                };
                self.send(edit, cx);
            }
        }
    }

    /// Why the last change was not written.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// Shows `note` under the window, or clears it.
    pub fn set_note(&mut self, note: Option<String>, cx: &mut Context<Self>) {
        self.note = note;
        cx.notify();
    }

    /// Whether the New or Edit form is open.
    pub fn form_open(&self) -> bool {
        self.form.is_some()
    }

    /// Asks the workbench to write `edit` unless a write runs or the project is remote
    /// (behaviour 44).
    fn send(&mut self, edit: Edit, cx: &mut Context<Self>) {
        if self.busy || self.model.remote {
            return;
        }
        self.busy = true;
        self.note = None;
        cx.emit(TicketsEvent::Write(Box::new(edit)));
        cx.notify();
    }

    /// The answer of a write: the item's id, or why nothing was written. A written change closes
    /// the form and empties the comment field; the selection goes to the item (behaviour 44).
    pub fn written(&mut self, result: Result<String, String>, cx: &mut Context<Self>) {
        self.busy = false;
        match result {
            Ok(id) => {
                self.form = None;
                self.iter_form = None;
                self.note = self.after_write.take();
                self.comment.update(cx, |f, cx| f.set_text("", cx));
                self.todo_add.update(cx, |f, cx| f.set_text("", cx));
                if !id.is_empty() {
                    self.model.select_id(id);
                }
            }
            Err(e) => {
                self.after_write = None;
                self.note = Some(e);
            }
        }
        cx.notify();
    }

    fn open_form(
        &mut self,
        id: Option<String>,
        draft: Draft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let texts = [
            draft.title.clone(),
            draft.assignee.clone(),
            draft.labels.clone(),
            draft.description.clone(),
            draft.estimate.clone(),
            draft.iteration.clone(),
            draft.start.clone(),
            draft.due.clone(),
            draft.duration.clone(),
        ];
        let fields = texts.map(|t| {
            let f = cx.new(EditorView::field);
            f.update(cx, |f, cx| f.set_text(&t, cx));
            f
        });
        window.focus(&fields[0].read(cx).focus(), cx);
        self.iter_form = None;
        self.form = Some(Form {
            id,
            kind: draft.kind,
            priority: draft.priority,
            urgent: draft.urgent,
            before: draft,
            fields,
        });
        self.note = None;
        cx.notify();
    }

    /// New: an empty form (behaviour 39).
    pub fn new_ticket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.model.remote && self.model.read() {
            self.open_form(None, Draft::default(), window, cx);
        }
    }

    /// Edit: the form filled with the selected item (behaviour 40).
    pub fn edit_ticket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.remote {
            return;
        }
        if let Some(t) = self.model.selected() {
            let (id, draft) = (t.item.id.clone(), Draft::of(t));
            self.open_form(Some(id), draft, window, cx);
        }
    }

    /// Puts `text` in a field of the open form.
    pub fn set_form_text(&mut self, field: FormField, text: &str, cx: &mut Context<Self>) {
        if let Some(form) = &self.form {
            let i = FormField::ALL.iter().position(|f| *f == field).unwrap_or(0);
            form.fields[i].update(cx, |f, cx| f.set_text(text, cx));
        }
    }

    /// Chooses the kind in the open form.
    pub fn set_form_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.form {
            form.kind = kind;
            cx.notify();
        }
    }

    /// Chooses the priority in the open form.
    pub fn set_form_priority(&mut self, priority: Priority, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.form {
            form.priority = priority;
            cx.notify();
        }
    }

    /// Urgent in the open form (v4 behaviour 57).
    pub fn set_form_urgent(&mut self, urgent: bool, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.form {
            form.urgent = urgent;
            cx.notify();
        }
    }

    /// Create or Save: asks for the write of the form (behaviours 39, 40).
    pub fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let [
            title,
            assignee,
            labels,
            description,
            estimate,
            iteration,
            start,
            due,
            duration,
        ] = form.fields.clone().map(|f| f.read(cx).state.buffer.text());
        let after = Draft {
            kind: form.kind,
            priority: form.priority,
            title,
            assignee,
            labels,
            description,
            estimate,
            iteration,
            start,
            due,
            duration,
            urgent: form.urgent,
        };
        let edit = match &form.id {
            None => Edit::Create(after),
            Some(id) => Edit::Update {
                id: id.clone(),
                before: form.before.clone(),
                after,
            },
        };
        self.send(edit, cx);
    }

    /// Cancel: closes the form without writing.
    pub fn cancel_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form = None;
        self.note = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Puts `text` in the comment field (behaviour 42).
    pub fn set_comment_input(&mut self, text: &str, cx: &mut Context<Self>) {
        self.comment.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Adds the comment field's text to the selected item; an empty field writes nothing.
    pub fn send_comment(&mut self, cx: &mut Context<Self>) {
        let text = self.comment.read(cx).state.buffer.text();
        if text.trim().is_empty() {
            return;
        }
        if let Some(t) = self.model.selected() {
            let id = t.item.id.clone();
            self.send(Edit::Comment { id, text }, cx);
        }
    }

    /// Move to: the selected item goes to `to` along the table (behaviour 43).
    pub fn move_to(&mut self, to: State, cx: &mut Context<Self>) {
        if let Some(t) = self.model.selected() {
            let id = t.item.id.clone();
            self.send(Edit::Move { id, to }, cx);
        }
    }

    /// Focus handle of the window.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// What the window shows.
    pub fn model(&self) -> &TicketsModel {
        &self.model
    }

    /// Sets what a read of the store found (behaviour 31).
    pub fn set_loaded(
        &mut self,
        loaded: Loaded,
        store: StoreKind,
        problem: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.model.set_loaded(loaded, store, problem);
        cx.notify();
    }

    /// The selected item's id, whose extras the next read looks up (v8).
    pub fn selected_id(&self) -> Option<String> {
        self.model.selected().map(|t| t.item.id.clone())
    }

    /// Sets the selected item's files, costs and test runs as read (v8 behaviours 120, 124).
    pub fn set_extras(&mut self, extras: Option<crate::tickets_model::ItemExtras>) {
        self.model.set_extras(extras);
    }

    /// The store's baselines as read in the background (v7 behaviour 113).
    pub fn set_baselines(&mut self, baselines: Vec<ferris_idea_core::tickets::baseline::Baseline>) {
        self.model.set_baselines(baselines);
    }

    /// Attaches the file at `path` to the selected item as the person (v8 behaviour 117).
    pub fn attach(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_id() {
            self.send(Edit::Attach { id, path }, cx);
        }
    }

    /// Attach File…: the system's open dialog, then [`TicketsToolView::attach`].
    fn choose_attachment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("tickets-attach").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.attach(path, cx));
            }
        })
        .detach();
    }

    /// Lists closed items too, or not (behaviour 32).
    pub fn set_show_closed(&mut self, on: bool, cx: &mut Context<Self>) {
        self.model.set_show_closed(on);
        cx.notify();
    }

    /// Selects the row at `index` (behaviour 34).
    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.model.select(index);
        if let Some(i) = self.model.selected_index() {
            self.scroll.scroll_to_item(i, gpui::ScrollStrategy::Center);
        }
        // The selected item's files, costs and test runs come with the next read (v8).
        cx.emit(TicketsEvent::Refresh);
        cx.notify();
    }

    /// Takes text the platform's text input committed: the filter grows (behaviour 33).
    pub fn take_committed(&mut self, committed: &str, cx: &mut Context<Self>) {
        self.model.type_text(committed);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let command = k.modifiers.platform || k.modifiers.control;
        if self.iter_form.is_some() {
            match k.key.as_str() {
                "escape" => self.cancel_iteration_form(window, cx),
                "enter" => self.save_iteration_form(cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if let Some(form) = &self.form {
            let in_description = form.fields[3].read(cx).focus().is_focused(window);
            match k.key.as_str() {
                "escape" => self.cancel_form(window, cx),
                "enter" if command || (!in_description && !k.modifiers.shift) => self.save_form(cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if let Some(f) = self.baseline_field()
            && f.read(cx).focus().is_focused(window)
        {
            match k.key.as_str() {
                "enter" => self.save_baseline(cx),
                "escape" => self.cancel_baseline(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.todo_add.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" => self.add_todo(cx),
                "escape" => window.focus(&self.focus, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.comment.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" if !k.modifiers.shift && !k.modifiers.alt => self.send_comment(cx),
                "escape" => window.focus(&self.focus, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        let rows = self.model.rows().len();
        if let Some(to) = crate::list_nav::edge(k, rows) {
            self.select(to, cx);
            cx.stop_propagation();
            return;
        }
        let command = k.modifiers.platform || k.modifiers.control || k.modifiers.alt;
        // Typed text arrives through the text input (`SPEC-0004` v8 behaviour 17b).
        if crate::committed_text::leave_to_text_input(k.key_char.as_deref(), command) {
            return;
        }
        if command || k.modifiers.shift {
            return;
        }
        let at = self.model.selected_index().unwrap_or(0);
        let handled = match k.key.as_str() {
            "down" => {
                self.select(at + 1, cx);
                true
            }
            "up" => {
                self.select(at.saturating_sub(1), cx);
                true
            }
            "backspace" => self.model.backspace(),
            "escape" => self.model.clear_query(),
            _ => false,
        };
        if handled {
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn tool(
        &self,
        control: &'static Control,
        on: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = Palette::current();
        let name = control.name;
        let title = crate::tips::title(control);
        div()
            .id(name)
            .tip(control)
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(title.clone())
            .semantics(
                Semantics::new(Role::Button)
                    .name(title)
                    .test_id(name)
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                if name == REFRESH.name {
                    cx.emit(TicketsEvent::Refresh);
                } else if let Some(at) = VIEWS.iter().position(|v| v.name == name) {
                    this.set_view(View::ALL[at], cx);
                } else if name == STAGES.name {
                    if this.stages_open() {
                        this.cancel_stages(cx);
                    } else {
                        this.open_stages(window, cx);
                    }
                } else if name == LANES.name {
                    let now = this.model.board_settings().lanes;
                    let at = Lanes::ALL.iter().position(|l| *l == now).unwrap_or(0);
                    this.set_lanes(Lanes::ALL[(at + 1) % Lanes::ALL.len()], cx);
                } else if name == NEW.name {
                    this.new_ticket(window, cx);
                } else if name == EDIT.name {
                    this.edit_ticket(window, cx);
                } else if name == EXPORT.name {
                    let on = !this.exporting;
                    this.set_exporting(on, cx);
                } else {
                    let on = !this.model.show_closed();
                    this.set_show_closed(on, cx);
                }
            }))
    }

    /// The selected item's detail: key and title, fields, description and comments, all as
    /// plain text (behaviour 34).
    fn detail(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let m = &self.model;
        let Some(t) = m.selected() else {
            return div().id("tickets-detail");
        };
        let edit = !m.remote;
        let moves: Vec<gpui::AnyElement> = t
            .item
            .state
            .next()
            .iter()
            .map(|&to| {
                Self::button(
                    format!("tickets-move-{}", to.name()),
                    words::spaced(to),
                    false,
                    Effect::Write,
                    cx,
                    move |this, _, cx| this.move_to(to, cx),
                )
            })
            .collect();
        let heading = |text: String| div().pt_2().text_color(c(p.ui_dim)).child(text);
        let body = |text: String| div().whitespace_normal().child(text);
        div()
            .id("tickets-detail")
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .overflow_y_scroll()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(format!("{}  {}", t.key, t.item.title)),
            )
            .children(m.fields().into_iter().map(|(label, value)| {
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .w(px(90.))
                            .flex_none()
                            .text_color(c(p.ui_dim))
                            .child(words::field(label)),
                    )
                    .child(div().flex_1().min_w_0().child(value))
            }))
            .when(!t.description.is_empty(), |d| {
                d.child(heading(t!("tickets-field-description")))
                    .child(body(t.description.clone()))
            })
            .children(
                m.comments()
                    .into_iter()
                    .map(move |(who, text)| div().child(heading(who)).child(body(text))),
            )
            .child(self.extras_view(edit, cx))
            .when(edit, |d| {
                d.child(
                    div()
                        .pt_2()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .items_center()
                        .child(div().text_color(c(p.ui_dim)).child(t!("tickets-move-to")))
                        .children(moves),
                )
                .children(self.plan_into(t, cx))
                .children(self.epic_children(t))
                .child(
                    div()
                        .id("tickets-comment")
                        .pt_2()
                        .child(crate::metrics::field_frame().child(self.comment.clone()))
                        .semantics(
                            Semantics::new(Role::TextInput)
                                .name(t!("tickets-comment"))
                                .test_id("tickets-comment"),
                        ),
                )
            })
            .semantics(
                Semantics::new(Role::Group)
                    .name(format!("{} {}", t.key, t.item.title))
                    .test_id("tickets-detail"),
            )
    }
}

impl TicketsToolView {
    /// The detail's Attachments and Cost and tests sections (v8 behaviours 117, 120, 124): each
    /// attachment with Reveal and Copy Path, never opened; Attach File… for a person.
    fn extras_view(&self, edit: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let heading = |text: String| div().pt_2().text_color(c(p.ui_dim)).child(text);
        let Some(x) = self.model.extras().cloned() else {
            return div().into_any_element();
        };
        let rows: Vec<gpui::AnyElement> = x
            .attachments
            .iter()
            .enumerate()
            .map(|(n, a)| {
                let file = x.folder.join(&a.name);
                let copy = file.clone();
                let line = crate::tickets_model::ItemExtras::attachment_line(a);
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(line.clone()))
                    .child(Self::button(
                        format!("tickets-attachment-reveal-{n}"),
                        t!("tickets-reveal"),
                        false,
                        Effect::None,
                        cx,
                        move |_, _, cx| cx.reveal_path(&file),
                    ))
                    .child(Self::button(
                        format!("tickets-attachment-copy-{n}"),
                        t!("tickets-copy-path"),
                        false,
                        Effect::None,
                        cx,
                        move |_, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                copy.display().to_string(),
                            ));
                        },
                    ))
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(line)
                            .test_id(format!("tickets-attachment-{n}")),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .when(!rows.is_empty() || edit, |d| {
                d.child(heading(t!("tickets-attachments"))).children(rows)
            })
            .when(edit, |d| {
                d.child(div().flex().child(Self::button(
                    "tickets-attach".into(),
                    t!("tickets-attach-file"),
                    false,
                    Effect::Write,
                    cx,
                    |this, window, cx| this.choose_attachment(window, cx),
                )))
            })
            .when(!x.references.is_empty(), |d| {
                let warn = c(p.status_text(Status::Warning));
                d.child(heading(t!("tickets-other-projects"))).children(
                    x.references.iter().enumerate().map(|(n, (line, open))| {
                        div()
                            .when(*open, |d| d.text_color(warn))
                            .child(line.clone())
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(line.clone())
                                    .test_id(format!("tickets-reference-{n}")),
                            )
                    }),
                )
            })
            .when(!x.cost_lines.is_empty(), |d| {
                d.child(heading(t!("tickets-cost-tests"))).children(
                    x.cost_lines.iter().enumerate().map(|(n, l)| {
                        div().child(l.clone()).semantics(
                            Semantics::new(Role::Label)
                                .name(l.clone())
                                .test_id(format!("tickets-cost-{n}")),
                        )
                    }),
                )
            })
            .into_any_element()
    }

    /// A small button of the window: a choice of the form, Move to, Create, Save, Cancel.
    fn button(
        id: String,
        label: String,
        on: bool,
        effect: Effect,
        cx: &mut Context<Self>,
        handler: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        div()
            .id(gpui::SharedString::from(id.clone()))
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(c(p.separator))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(label.clone())
            .semantics(
                Semantics::new(Role::Button)
                    .name(label)
                    .test_id(id)
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[effect]),
            )
            .on_click(
                cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    handler(this, window, cx)
                }),
            )
            .into_any_element()
    }

    /// The New or Edit form in place of the detail (behaviours 39–41).
    fn form_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let Some(form) = &self.form else {
            return div().into_any_element();
        };
        let row = |label: String| {
            div().flex().gap_2().items_center().child(
                div()
                    .w(px(90.))
                    .flex_none()
                    .text_color(c(p.ui_dim))
                    .child(label),
            )
        };
        let kinds: Vec<gpui::AnyElement> = Kind::ALL
            .iter()
            .map(|&k| {
                Self::button(
                    format!("tickets-form-kind-{}", k.name()),
                    words::kind(k),
                    form.kind == k,
                    Effect::None,
                    cx,
                    move |this, _, cx| this.set_form_kind(k, cx),
                )
            })
            .collect();
        let priorities: Vec<gpui::AnyElement> = Priority::ALL
            .iter()
            .map(|&pr| {
                Self::button(
                    format!("tickets-form-priority-{}", pr.name()),
                    words::priority(pr),
                    form.priority == pr,
                    Effect::None,
                    cx,
                    move |this, _, cx| this.set_form_priority(pr, cx),
                )
            })
            .collect();
        let fields = FormField::ALL.iter().zip(form.fields.iter()).map(|(f, e)| {
            let frame = crate::metrics::field_frame().flex_1().child(e.clone());
            let frame = if *f == FormField::Description {
                frame.h(px(96.)).items_start()
            } else {
                frame
            };
            row(words::field(f.name())).child(
                frame.semantics(
                    Semantics::new(Role::TextInput)
                        .name(words::field(f.name()))
                        .test_id(format!("tickets-form-{}", f.name().to_lowercase())),
                ),
            )
        });
        let (save, title) = if form.id.is_some() {
            (t!("tickets-save"), t!("tickets-edit"))
        } else {
            (t!("tickets-create"), t!("tickets-new"))
        };
        div()
            .id("tickets-form")
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .overflow_y_scroll()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title.clone()),
            )
            .child(row(t!("tickets-field-kind")).flex_wrap().children(kinds))
            .child(row(t!("tickets-field-priority")).children(priorities))
            .children(fields)
            .child(row(t!("tickets-field-urgent")).child(Self::button(
                "tickets-form-urgent".into(),
                if form.urgent {
                    t!("tickets-urgent")
                } else {
                    t!("tickets-not-urgent")
                },
                form.urgent,
                Effect::None,
                cx,
                |this, _, cx| {
                    let on = this.form.as_ref().is_some_and(|f| !f.urgent);
                    this.set_form_urgent(on, cx)
                },
            )))
            .child(
                div()
                    .pt_2()
                    .flex()
                    .gap_1()
                    .child(Self::button(
                        "tickets-form-save".into(),
                        save,
                        false,
                        Effect::Write,
                        cx,
                        |this, _, cx| this.save_form(cx),
                    ))
                    .child(Self::button(
                        "tickets-form-cancel".into(),
                        t!("common-cancel"),
                        false,
                        Effect::None,
                        cx,
                        |this, window, cx| this.cancel_form(window, cx),
                    )),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(title)
                    .test_id("tickets-form"),
            )
            .into_any_element()
    }
}

impl TicketsToolView {
    /// The Kanban board in place of the list (v3 behaviours 47–51, 54).
    fn board_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        match self.model.board() {
            Some(board) => self.columns_view(&board, None, cx),
            None => div().into_any_element(),
        }
    }

    /// The Kanban columns of `board`; `trigger` names the column holding `ready` that is below
    /// Scrumban's planning trigger (v7 behaviour 100).
    fn columns_view(
        &self,
        board: &Board<'_>,
        trigger: Option<Trigger>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let selected = self.model.selected().map(|t| t.item.id.clone());
        let dragging = self.drag_from.filter(|_| cx.has_active_drag());
        const WIDTH: f32 = 190.;
        let headers: Vec<gpui::AnyElement> = board
            .columns
            .iter()
            .map(|col| {
                let state = col.state;
                let over = col.over_limit();
                // A stage shows its name and states (v7 behaviour 92).
                let name = match &col.stage {
                    Some(stage) => format!(
                        "{stage} ({})",
                        (col.states.iter().map(|&s| words::spaced(s)))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    ),
                    None => words::spaced(state),
                };
                let mut title = format!("{name}  {}", col.count());
                if let Some(n) = over {
                    title.push_str(&format!("  {}", t!("tickets-over-limit", n = n)));
                }
                if col.hidden > 0 {
                    title.push_str(&format!("  {}", t!("tickets-hidden", n = col.hidden)));
                }
                let due = trigger.filter(|_| col.states.contains(&State::Ready));
                if let Some(t) = due {
                    let due = t!("tickets-planning-due", ready = t.ready, trigger = t.trigger);
                    title.push_str(&format!("  {due}"));
                }
                div()
                    .id(gpui::SharedString::from(format!(
                        "tickets-column-{}",
                        state.name()
                    )))
                    .w(px(WIDTH))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .text_color(c(if over.is_some() {
                        p.error_text
                    } else if due.is_some() {
                        p.status_text(crate::palette::Status::Warning)
                    } else {
                        p.ui_muted
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(title.clone()),
                    )
                    .when(state.is_open() && col.stage.is_none(), |d| {
                        d.child(Self::button(
                            format!("tickets-wip-down-{}", state.name()),
                            "−".into(),
                            false,
                            Effect::None,
                            cx,
                            move |this, _, cx| this.step_wip(state, false, cx),
                        ))
                        .child(Self::button(
                            format!("tickets-wip-up-{}", state.name()),
                            "+".into(),
                            false,
                            Effect::None,
                            cx,
                            move |this, _, cx| this.step_wip(state, true, cx),
                        ))
                    })
                    .semantics(
                        Semantics::new(Role::Heading)
                            .name(title)
                            .test_id(format!("tickets-column-{}", state.name())),
                    )
                    .into_any_element()
            })
            .collect();
        let mut lanes: Vec<gpui::AnyElement> = Vec::new();
        for (li, lane) in board.lanes.iter().enumerate() {
            if board.grouping != Lanes::None {
                lanes.push(
                    div()
                        .px_2()
                        .pt_2()
                        .text_color(c(p.ui_dim))
                        .child(lane.clone())
                        .into_any_element(),
                );
            }
            let cells = board.columns.iter().map(|col| {
                let state = col.state;
                let allowed = dragging.map(|from| from == state || from.may_go_to(state));
                let cards = col
                    .cards
                    .iter()
                    .filter(|t| board.grouping.lane_of(t) == *lane)
                    .map(|t| {
                        let on = selected.as_deref() == Some(t.item.id.as_str());
                        let mut line = format!("{} {}", t.key, t.item.kind);
                        if t.item.priority != Priority::Normal {
                            line.push_str(&format!(" {}", t.item.priority));
                        }
                        if !t.state_verified {
                            line.push_str(" unverified");
                        }
                        let id = t.item.id.clone();
                        let drag = CardDrag {
                            id: id.clone(),
                            title: format!("{} {}", t.key, t.item.title),
                        };
                        let from = t.item.state;
                        let onto = id.clone();
                        div()
                            .id(gpui::SharedString::from(format!("tickets-card-{}", t.key)))
                            .on_drop(cx.listener(move |this, d: &CardDrag, _, cx| {
                                cx.stop_propagation();
                                this.drop_on_card(&d.id, &onto, cx)
                            }))
                            .w_full()
                            .p_2()
                            .flex()
                            .flex_col()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c(p.separator))
                            .bg(c(if on { p.tree_selection } else { p.island }))
                            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(div().text_color(c(p.ui_dim)).child(line))
                            .child(div().whitespace_normal().child(t.item.title.clone()))
                            .when_some(t.item.assignee.as_ref(), |d, a| {
                                d.child(div().text_color(c(p.ui_dim)).child(a.to_string()))
                            })
                            .semantics(
                                Semantics::new(Role::ListItem)
                                    .name(format!("{} {} [{}]", t.key, t.item.title, from))
                                    .test_id(format!("tickets-card-{}", t.key))
                                    .selected(on)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |this, _, _, _| this.drag_from = Some(from)),
                            )
                            .on_drag(drag, |d, _, _, cx| {
                                cx.new(|_| crate::remote_view::DragGhost(d.title.clone()))
                            })
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                                window.focus(&this.focus, cx);
                                this.drag_from = None;
                                this.model.select_id(id.clone());
                                cx.notify();
                            }))
                    });
                div()
                    .id(gpui::SharedString::from(format!(
                        "tickets-cell-{li}-{}",
                        state.name()
                    )))
                    .w(px(WIDTH))
                    .flex_none()
                    .min_h(px(48.))
                    .p_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .rounded(px(6.))
                    .when(allowed == Some(true), |d| d.bg(c(p.tree_hover)))
                    .when(allowed == Some(false), |d| d.opacity(0.4))
                    .drag_over::<CardDrag>(move |s, _, _, _| {
                        s.border_1().border_color(c(p.separator))
                    })
                    .on_drop(cx.listener(move |this, d: &CardDrag, _, cx| {
                        this.drop_card(&d.id, state, cx)
                    }))
                    .children(cards)
            });
            lanes.push(div().flex().gap_1().children(cells).into_any_element());
        }
        div()
            .id("tickets-board")
            .size_full()
            .overflow_scroll()
            .p_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().flex().gap_1().h(px(26.)).children(headers))
                    .children(lanes),
            )
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("tickets-board"))
                    .test_id("tickets-board"),
            )
            .into_any_element()
    }
}

crate::committed_text::committed_text_input!(TicketsToolView, take_committed);

impl Render for TicketsToolView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let rows: Vec<Row> = self.model.rows().to_vec();
        let selected = self.model.selected_index();
        let message = if self.model.read() || self.model.remote {
            self.model.message()
        } else {
            Some(t!("tickets-reading"))
        };
        let query = self.model.query().to_owned();
        let list = uniform_list(
            "tickets-list",
            rows.len(),
            cx.processor(move |_this, range: Range<usize>, _window, cx| {
                range
                    .map(|i| {
                        let row = &rows[i];
                        let on = selected == Some(i);
                        let dim =
                            |text: String| div().flex_none().text_color(c(p.ui_dim)).child(text);
                        div()
                            .id(("tickets-row", i))
                            .w_full()
                            .h(px(24.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded(px(4.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .when(on, |d| d.bg(c(p.tree_selection)))
                            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(dim(row.key.clone()))
                            .child(dim(words::kind(row.kind)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(row.title.clone()),
                            )
                            .child(dim(row.state_text()))
                            .when_some(row.priority, |d, pr| d.child(dim(words::priority(pr))))
                            .when_some(row.assignee.clone(), |d, a| d.child(dim(a)))
                            .semantics(
                                Semantics::new(Role::ListItem)
                                    .name(row.label())
                                    .test_id(format!("tickets-row-{}", row.key))
                                    .selected(on)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                                window.focus(&this.focus, cx);
                                this.select(i, cx);
                            }))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .px_1()
        .size_full();
        let show_closed = self.model.show_closed();
        let view = self.model.board_settings().view;
        let on_board = matches!(view, View::Board | View::Scrumban);
        let lanes = self.model.board_settings().lanes;
        let side = if self.stages_form.is_some() {
            self.stages_view(cx)
        } else if self.iter_form.is_some() {
            self.iter_form_view(cx)
        } else if self.form.is_some() {
            self.form_view(cx)
        } else {
            self.detail(cx).into_any_element()
        };
        let note = self.note.clone();
        let board = match view {
            View::List => div().into_any_element(),
            View::Board => self.board_view(cx),
            View::Scrum => self.scrum_view(cx),
            View::Gantt => self.gantt_view(cx),
            View::Eisenhower => self.matrix_view(cx),
            View::Flow => self.flow_view(cx),
            View::Todo => self.todo_view(cx),
            View::Scrumban => self.scrumban_view(cx),
            View::Lean => self.lean_view(cx),
            View::Roadmap => self.roadmap_view(cx),
        };
        let on_list = view == View::List;
        let views: Vec<gpui::AnyElement> = VIEWS
            .iter()
            .zip(View::ALL)
            .map(|(control, v)| self.tool(control, v == view, cx).into_any_element())
            .collect();
        div()
            .id("tickets-tool-window")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .child(crate::committed_text::input_area(&self.focus, cx.entity()))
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
                    // The views and actions take a second line where the language needs it.
                    .flex_wrap()
                    .gap_1()
                    .items_center()
                    .child(self.tool(&REFRESH, false, cx))
                    .child(self.tool(&SHOW_CLOSED, show_closed, cx))
                    .children(views)
                    .when(view == View::Board && !self.model.remote, |d| {
                        d.child(self.tool(&STAGES, self.stages_form.is_some(), cx))
                    })
                    .when(on_board, |d| {
                        d.child(self.tool(&LANES, lanes != Lanes::None, cx)).child(
                            div().text_color(c(p.ui_dim)).child(match lanes {
                                Lanes::None => t!("tickets-lanes-none"),
                                Lanes::Assignee => t!("tickets-lanes-assignee"),
                                Lanes::Kind => t!("tickets-lanes-kind"),
                            }),
                        )
                    })
                    .when(!self.model.remote && self.model.read(), |d| {
                        d.child(self.tool(&EXPORT, self.exporting, cx))
                            .child(self.tool(&NEW, false, cx))
                            .when(self.model.selected().is_some(), |d| {
                                d.child(self.tool(&EDIT, false, cx))
                            })
                    })
                    .when(!query.is_empty(), |d| {
                        d.child(
                            div()
                                .id("tickets-filter")
                                .ml_2()
                                .text_color(c(p.ui_muted))
                                .child(t!("tickets-filter", query = query)),
                        )
                    }),
            )
            .when(self.exporting, |d| d.child(self.export_row(cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when_some(message.clone(), |d, text| {
                        d.child(
                            div()
                                .id("tickets-message")
                                .flex_1()
                                .px_3()
                                .py_2()
                                .text_color(c(p.ui_dim))
                                .child(text),
                        )
                    })
                    .when(message.is_none() && on_list, |d| {
                        d.child(div().flex_1().min_w_0().h_full().py_1().child(list))
                    })
                    .when(message.is_none() && !on_list, |d| {
                        d.child(div().flex_1().min_w_0().h_full().child(board))
                    })
                    .when(
                        message.is_none() || self.form.is_some() || self.iter_form.is_some(),
                        |d| {
                            d.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .border_l_1()
                                    .border_color(c(p.separator))
                                    .child(side),
                            )
                        },
                    ),
            )
            .when_some(note, |d, line| {
                let line = crate::crate_words::said(&line);
                d.child(
                    div()
                        .id("tickets-note")
                        .flex_none()
                        .px_3()
                        .py(px(2.))
                        .text_color(c(p.error_text))
                        .child(line.clone())
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(line)
                                .test_id("tickets-note"),
                        ),
                )
            })
            .when_some(self.info.clone(), |d, line| {
                let line = crate::crate_words::said(&line);
                d.child(
                    div()
                        .id("tickets-info")
                        .flex_none()
                        .px_3()
                        .py(px(2.))
                        .text_color(c(p.ui_dim))
                        .child(line.clone())
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(line)
                                .test_id("tickets-info"),
                        ),
                )
            })
            .children(self.model.notes().into_iter().map(|line| {
                div()
                    .flex_none()
                    .px_3()
                    .py(px(2.))
                    .text_color(c(p.ui_dim))
                    .child(line)
            }))
    }
}
