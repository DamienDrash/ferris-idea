//! The overview of all projects and tasks (`SPEC-0392`): in one tab, every project with what its
//! agents do, changed, were checked with and cost, the most urgent first, and the way to each.
//!
//! The rows come from [`crate::overview_feed`]; this view decides nothing about a state and
//! starts nothing. What waits for the person stands on top, with its answer ([`waiting`]).

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ferris_idea_core::ai_sessions as sessions;
use ferris_idea_core::overview::kept::GroupBy;
use ferris_idea_core::overview::{
    Checks, ComputerId, Known, Overview, ProjectKey, ProjectRow, State, Task, TaskKey, Trust,
    WorkingCopy,
};
use ferris_idea_i18n::t;
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, ScrollHandle,
    SharedString, Window, div, prelude::*, px,
};

use crate::agents_unseen::{RESUME, STOP_ALL};
use crate::overview_feed::OverviewFeed;
use crate::overview_model::{
    At, Row, RowKey, Rows, age_words, changes_words, checks_words, known_words, message_words,
    number_words, state_icon, state_word,
};
use crate::overview_waiting_model::{WaitKey, WaitRow};
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::{c, does};

#[path = "overview_choice.rs"]
mod choice;
#[path = "overview_stop.rs"]
mod stop;
#[path = "overview_waiting.rs"]
mod waiting;

/// The keys of the lists.
const LIST_KEYS: &[&str] = &[
    "up", "down", "left", "right", "home", "end", "enter", "tab", "escape",
];

/// The widths of the columns; the task's own takes the rest.
const STATE: f32 = 184.;
const CHANGES: f32 = 116.;
const CHECKS: f32 = 148.;
const COST: f32 = 104.;
/// Below this width the columns go under the task's words, so that none is cut.
const COLUMNS_FROM: f32 = 880.;

/// What the overview asks of the workbench.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverviewEvent {
    /// Go back to what was there before; the tab stays.
    Leave,
    /// Bring this project's window to the front or open one.
    OpenProject(PathBuf),
    /// Show this session in its project's window.
    OpenTask {
        /// The project's root.
        root: PathBuf,
        /// The session's id.
        session: String,
    },
}

/// The view of the tab "Overview".
pub struct OverviewView {
    overview: Arc<Overview>,
    read_once: bool,
    /// The person stopped all agents and has not resumed them.
    stopped: bool,
    /// What came of the last press of that button.
    stop_said: Option<String>,
    /// The project of this window, by its canonical root.
    own: Option<PathBuf>,
    rows: Rows,
    selected: Option<RowKey>,
    /// The pointer is in the list.
    pointer: bool,
    list_focus: FocusHandle,
    /// The button of the selected row: a project's Go to, a task's Stop.
    button_focus: FocusHandle,
    /// It has the keys, as this frame is drawn.
    button_focused: bool,
    /// Stop All Agents, or Resume Agents.
    stop_focus: FocusHandle,
    scroll: ScrollHandle,
    waiting: waiting::Waiting,
    choice: choice::Choice,
    /// The tasks whose agents the person stopped here and that have not ended yet.
    stopping: Vec<TaskKey>,
    /// Changes, checks and cost stand under a task's message: no room for their columns.
    narrow: bool,
    /// So it is in every width: the Welcome window's.
    always_narrow: bool,
    /// The rows as last drawn: those that wait, then projects and tasks.
    shown: Vec<RowKey>,
    drawn_at: Rc<Cell<u64>>,
    _feed: gpui::Subscription,
}

impl EventEmitter<OverviewEvent> for OverviewView {}

impl OverviewView {
    /// The overview in the window of the project at `own`, if its files are here.
    pub(crate) fn new(
        feed: Entity<OverviewFeed>,
        own: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let follow = cx.observe(&feed, |this, feed, cx| {
            this.take(&feed, cx);
            // Also without a change: the ages go on.
            cx.notify();
        });
        let mut view = Self {
            overview: feed.read(cx).overview().clone(),
            read_once: false,
            stopped: false,
            stop_said: None,
            own,
            rows: Rows::default(),
            selected: None,
            pointer: false,
            list_focus: cx.focus_handle().tab_index(3).tab_stop(true),
            button_focus: cx.focus_handle().tab_index(4).tab_stop(true),
            button_focused: false,
            stop_focus: cx.focus_handle().tab_index(5).tab_stop(true),
            scroll: ScrollHandle::new(),
            waiting: waiting::Waiting::new(cx),
            choice: choice::Choice::new(cx),
            stopping: Vec::new(),
            narrow: false,
            always_narrow: false,
            shown: Vec::new(),
            drawn_at: feed.read(cx).drawn_at(),
            _feed: follow,
        };
        view.take(&feed, cx);
        view
    }

    /// The same in a window without room for the columns, the Welcome window.
    pub(crate) fn narrow(mut self) -> Self {
        self.narrow = true;
        self.always_narrow = true;
        self
    }

    fn take(&mut self, feed: &Entity<OverviewFeed>, cx: &Context<Self>) {
        let feed = feed.read(cx);
        self.overview = feed.overview().clone();
        self.read_once = feed.read_once();
        self.stopped = feed.stopped();
        self.forget_ended();
    }

    /// Its focus: the list.
    pub fn focus(&self) -> FocusHandle {
        self.list_focus.clone()
    }

    /// Where the keys go when the tab opens: to what waits, when anything does.
    pub(crate) fn first_focus(&self) -> FocusHandle {
        if self.overview.waiting.is_empty() {
            self.focus()
        } else {
            self.waiting.focus.clone()
        }
    }

    /// The overview as drawn.
    pub fn overview(&self) -> &Arc<Overview> {
        &self.overview
    }

    /// The tab comes to the front: the rows stand by urgency again.
    pub(crate) fn comes_to_front(&mut self) {
        self.pointer = false;
        self.rows.settle();
        self.waiting.settle();
        self.selected = None;
    }

    /// The rows: those that wait, then projects and tasks. While someone is in the lists none of
    /// them moves.
    fn put_rows(&mut self, window: &Window) -> (Vec<WaitRow>, Vec<Row>) {
        let held = self.pointer
            || self.list_focus.is_focused(window)
            || self.button_focus.is_focused(window)
            || self.waiting.has_focus(window);
        let waits = self.update_waiting(held);
        let rows = self.rows.of(&self.overview, held, &self.choice.words);
        self.shown = (waits.iter().map(|w| RowKey::Wait(w.key.clone())))
            .chain(rows.iter().map(|r| r.key.clone()))
            .collect();
        (waits, rows)
    }

    fn is_own(&self, key: &ProjectKey) -> bool {
        key.computer == ComputerId::This && self.own.as_ref() == Some(&key.root)
    }

    /// Opens what a row stands for (behaviour 20). It answers no request (behaviour 23).
    fn open(&mut self, key: &RowKey, cx: &mut Context<Self>) {
        let project = match key {
            // A group is no place to go to; Return folds it.
            RowKey::Group(_) => {
                self.fold(key, !self.is_group_folded(key), cx);
                return;
            }
            RowKey::Project(p) => p,
            RowKey::Task(t) => &t.project,
            RowKey::Wait(w) => &w.task.project,
        };
        // Another computer's projects are opened over its connection (M26.3).
        if project.computer != ComputerId::This {
            return;
        }
        cx.emit(match key {
            RowKey::Group(_) => return,
            RowKey::Project(p) if self.is_own(p) => OverviewEvent::Leave,
            RowKey::Project(p) => OverviewEvent::OpenProject(p.root.clone()),
            RowKey::Task(t) | RowKey::Wait(WaitKey { task: t, .. }) => OverviewEvent::OpenTask {
                root: t.project.root.clone(),
                session: t.session.clone(),
            },
        });
    }

    /// Hides or shows the tasks under the row of `key`; while a filter is set all are shown.
    fn fold(&mut self, key: &RowKey, folded: bool, cx: &mut Context<Self>) {
        let Some(name) = key.kept_name().filter(|_| self.choice.words.is_empty()) else {
            return;
        };
        if folded {
            // The selection never stands on a row that is not there.
            if self.head_of_selected().as_ref() == Some(key) {
                self.selected = Some(key.clone());
            }
            self.rows.kept.folded.insert(name);
        } else {
            self.rows.kept.folded.remove(&name);
        }
        self.keep_choice(cx);
        cx.notify();
    }

    /// The row over the selected task.
    fn head_of_selected(&self) -> Option<RowKey> {
        let task = (self.selected.as_ref()).filter(|k| matches!(k, RowKey::Task(_)))?;
        let at = self.shown.iter().position(|k| k == task)?;
        let mut above = self.shown[..at].iter().rev();
        above
            .find(|k| matches!(k, RowKey::Project(_) | RowKey::Group(_)))
            .cloned()
    }

    /// Selects a row and gives its list the keys.
    fn select(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.shown.get(at).cloned() else {
            return;
        };
        self.show_row(&key);
        let list = match key {
            RowKey::Wait(_) => &self.waiting.focus,
            _ => &self.list_focus,
        };
        window.focus(list, cx);
        self.selected = Some(key);
    }

    /// Scrolls the row of `key` into view.
    fn show_row(&self, key: &RowKey) {
        if let Some(at) = self.shown.iter().position(|k| k == key) {
            // Over the rows that wait stands their heading.
            let heading = usize::from(matches!(self.shown.first(), Some(RowKey::Wait(_))));
            // Over the projects the grouping.
            let grouping = usize::from(!matches!(key, RowKey::Wait(_)));
            self.scroll.scroll_to_item(at + heading + grouping);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Before anything else: Allow Once judges every key pressed on it.
        if self.allow_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let k = &event.keystroke;
        let m = &k.modifiers;
        // The filter and the grouping have their own keys; Tab and Escape lead on from both.
        if self.choice.has_focus(window, cx) && !matches!(k.key.as_str(), "tab" | "escape") {
            return;
        }
        if m.control || m.alt || m.platform {
            return;
        }
        let on_button = self.button_focus.is_focused(window)
            || self.stop_focus.is_focused(window)
            || self.waiting.on_button(window);
        // Return and Space on a button are its own press.
        if on_button && matches!(k.key.as_str(), "enter" | "space") {
            return;
        }
        self.put_rows(window);
        let last = self.shown.len().saturating_sub(1);
        let at = (self.shown.iter()).position(|key| Some(key) == self.selected.as_ref());
        let row = at.map(|i| self.shown[i].clone());
        match (k.key.as_str(), row) {
            ("escape", _) => cx.emit(OverviewEvent::Leave),
            // On through the lists, the row's buttons and what comes after the overview.
            ("tab", _) if m.shift => window.focus_prev(cx),
            ("tab", _) => window.focus_next(cx),
            ("down", _) => self.select(at.map_or(0, |i| (i + 1).min(last)), window, cx),
            ("up", _) => self.select(at.unwrap_or(0).saturating_sub(1), window, cx),
            ("home", _) => self.select(0, window, cx),
            ("end", _) => self.select(last, window, cx),
            ("left", Some(key @ (RowKey::Project(_) | RowKey::Group(_)))) => {
                self.fold(&key, true, cx)
            }
            ("left", Some(RowKey::Task(_))) => {
                let head = self.head_of_selected();
                let mut rows = self.shown.iter();
                if let Some(i) = head.and_then(|head| rows.position(|key| *key == head)) {
                    self.select(i, window, cx);
                }
            }
            ("right", Some(key @ (RowKey::Project(_) | RowKey::Group(_)))) => {
                self.fold(&key, false, cx)
            }
            ("enter", Some(key)) if !event.is_held => self.open(&key, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Whether the row of the project has a button; the window's own has none.
    fn has_button(&self, key: &ProjectKey) -> bool {
        key.computer == ComputerId::This && !self.is_own(key)
    }

    fn header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let mut words = number_words(&self.overview.now, true);
        words.extend(self.overview.now.cost.words());
        let summary = words.join(" · ");
        div()
            .flex_none()
            .min_h(px(40.))
            .px_4()
            .py_1()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(c(p.separator))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .relative()
                    .semantics(
                        Semantics::new(Role::Heading)
                            .name(t!("overview-title"))
                            .test_id("overview-heading"),
                    )
                    .child(t!("overview-title")),
            )
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(summary.clone())
                            .test_id("overview-numbers"),
                    )
                    .child(summary),
            )
            .children(self.stop_button(window, cx))
            .children(self.stop_said.clone().map(|said| {
                div()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(said.clone())
                            .test_id("overview-stop-said"),
                    )
                    .child(said)
            }))
    }

    /// Whether an agent runs that can be stopped, or the stop holds.
    fn offers_stop(&self) -> bool {
        let now = &self.overview.now;
        self.stopped || now.running + now.waiting > 0
    }

    /// Stop All Agents while one runs, Resume Agents while the stop holds (`SPEC-0393` behaviour
    /// 10): both work here without a project window.
    fn stop_button(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !self.offers_stop() {
            return None;
        }
        let stop = !self.stopped;
        let id = if stop { STOP_ALL } else { RESUME };
        let label = crate::agents_unseen::stop_label(stop);
        let focused = self.stop_focus.is_focused(window);
        let said = Semantics::new(Role::Button)
            .name(label.clone())
            .test_id("overview-stop-all")
            .action(AxAction::Click)
            .focused(focused);
        Some(
            crate::metrics::button("overview-stop-all", label, false)
                .relative()
                .track_focus(&self.stop_focus)
                .when(focused, |d| d.border_color(c(Palette::current().focus)))
                .semantics(does(said, id))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    let (Ok(said) | Err(said)) = crate::agents_unseen::change_stop(stop, cx);
                    this.stop_said = Some(said);
                    cx.notify();
                })),
        )
    }

    fn project_row(
        &self,
        r: &ProjectRow,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let key = r.project.key.clone();
        let folded = self.is_group_folded(&RowKey::Project(key.clone()));
        let own = self.is_own(&key);
        let root = key.root.display().to_string();
        let path = shown_root(&key.root);
        let safe = r.project.trust != Trust::Trusted;
        let mut numbers = number_words(&r.numbers, false);
        if !r.project.tasks.is_empty() {
            numbers.extend(r.numbers.cost.words());
        }
        let state = r.state.map(state_word);
        let mut said = vec![r.project.name.clone(), path.clone()];
        said.extend(state.clone());
        said.extend(safe.then(|| t!("overview-safe-mode")));
        said.extend(numbers.iter().cloned());
        said.extend(own.then(|| t!("overview-this-window")));
        let id = format!("overview-project-{root}");
        let row_key = RowKey::Project(key.clone());
        let fold_key = row_key.clone();
        let chevron = if folded {
            "general/chevronRight"
        } else {
            "general/chevronDown"
        };
        let label = if r.project.window {
            t!("overview-go-to-project")
        } else {
            t!("overview-open-project")
        };
        row_frame(&id, selected, true)
            .semantics(
                Semantics::new(Role::TreeItem)
                    .name(said.join(", "))
                    .test_id(id.clone())
                    .selected(selected)
                    .expanded(!folded)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .child(
                div()
                    .id(SharedString::from(format!("overview-fold-{root}")))
                    .flex_none()
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(if folded {
                                t!("overview-unfold", project = &r.project.name)
                            } else {
                                t!("overview-fold", project = &r.project.name)
                            })
                            .test_id(format!("overview-fold-{root}"))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(crate::icon_images::icon(chevron))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.fold(&fold_key, !folded, cx);
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(r.project.name.clone()),
            )
            .child(
                div()
                    .id(SharedString::from(format!("overview-path-{root}")))
                    .relative()
                    .min_w_0()
                    .truncate()
                    .text_color(c(p.ui_muted))
                    .tip_text(
                        format!("overview-path-{root}"),
                        ferris_idea_ui::tooltip::Tip::plain(root.clone()),
                    )
                    .child(path),
            )
            .when(safe, |d| d.child(chip(t!("overview-safe-mode"))))
            .when_some(r.state.zip(state), |d, (state, word)| {
                d.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(crate::icon_images::icon(state_icon(state)))
                        .child(coloured(word, state)),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .text_color(c(p.ui_muted))
                    .child(numbers.join(" · ")),
            )
            .when(own, |d| d.child(chip(t!("overview-this-window"))))
            .when(self.has_button(&key), |d| {
                let id = format!("overview-open-{root}");
                let press = row_key.clone();
                d.child(
                    crate::metrics::button(SharedString::from(id.clone()), label.clone(), false)
                        .flex_none()
                        .when(selected, |b| {
                            b.track_focus(&self.button_focus)
                                .focus(|s| s.border_color(c(p.focus_outline())))
                        })
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(format!("{label}: {}", r.project.name))
                                .test_id(id)
                                .focused(selected && self.button_focused)
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.open(&press, cx);
                        })),
                )
            })
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                this.selected = Some(row_key.clone());
                window.focus(&this.list_focus, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    fn task_row(
        &self,
        project: &ProjectRow,
        t: &Task,
        selected: bool,
        now: u64,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let offset = crate::git_log_model::local_offset_cached();
        let state = state_word(t.state);
        let age = age_words(t.since, now, offset);
        let title = t.title.clone().unwrap_or_else(|| t!("overview-no-title"));
        let message = message_words(t);
        // Under another heading each row names its project (behaviour 21).
        let place =
            (self.rows.kept.group_by != GroupBy::Project).then(|| project.project.name.clone());
        let changes = changes_words(&t.changes);
        let checks = checks_words(&t.checks, now, offset);
        let cost = known_words(&t.cost, |c| c.words());
        let copy = match &t.copy {
            WorkingCopy::ProjectFolder => None,
            WorkingCopy::Own { name, .. } => Some(t!("overview-own-copy", name = name)),
        };
        // One name for a screen reader (behaviour 24).
        let mut said = vec![
            state.clone(),
            title.clone(),
            t.agent_name.clone(),
            project.project.name.clone(),
            age.clone(),
        ];
        said.extend(changes.iter().cloned());
        said.extend(checks.iter().cloned());
        said.extend(cost.iter().cloned());
        let id = format!(
            "overview-task-{}-{}",
            t.key.project.root.display(),
            t.key.session
        );
        let key = RowKey::Task(t.key.clone());
        let whole = [Some(title.clone()), Some(message.clone()), copy]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        let failed = matches!(t.checks, Known::Is(Checks::Failed { .. }));
        let passed = matches!(t.checks, Known::Is(Checks::Passed { .. }));
        let below = self.narrow.then(|| {
            let values = [&changes, &checks, &cost].map(|v| v.join(", "));
            let values: Vec<String> = values.into_iter().filter(|v| !v.is_empty()).collect();
            div()
                .text_xs()
                .text_color(c(Palette::current().ui_muted))
                .child(values.join(" · "))
        });
        row_frame(&id, selected, false)
            .cursor_pointer()
            .semantics(
                Semantics::new(Role::TreeItem)
                    .name(said.join(", "))
                    .test_id(id.clone())
                    .selected(selected)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .child(
                div()
                    .w(px(STATE))
                    .flex_none()
                    .flex()
                    .gap_2()
                    .child(crate::icon_images::icon(state_icon(t.state)))
                    .child(two_lines(coloured(state, t.state), vec![age])),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id}-words")))
                    .relative()
                    .flex_1()
                    .min_w(px(120.))
                    .tip_text(
                        format!("{id}-words"),
                        ferris_idea_ui::tooltip::Tip::plain(whole.join("\n")),
                    )
                    .child(two_lines(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .children(place.map(chip)),
                        vec![message],
                    ))
                    .children(below),
            )
            .when(!self.narrow, |d| {
                d.child(column(CHANGES, changes, None))
                    .child(column(
                        CHECKS,
                        checks,
                        match (failed, passed) {
                            (true, _) => Some(Tone::Error),
                            (_, true) => Some(Tone::Success),
                            _ => None,
                        },
                    ))
                    .child(column(COST, cost, None).text_right())
            })
            .child(self.stop_place(t, selected, cx))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                this.selected = Some(key.clone());
                this.open(&key, cx);
                cx.notify();
            }))
            .into_any_element()
    }
}

/// A row's frame: `head` is a project's, over its tasks.
fn row_frame(id: &str, selected: bool, head: bool) -> gpui::Stateful<gpui::Div> {
    let p = Palette::current();
    div()
        .id(SharedString::from(id.to_owned()))
        .w_full()
        .flex_none()
        .min_h(px(if head { 36. } else { 48. }))
        .px_3()
        .py_1()
        .flex()
        .items_center()
        .gap_2()
        .border_b_1()
        .border_color(c(p.separator))
        .when(head, |d| d.mt_2().border_t_1())
        .when(!head, |d| d.pl_6())
        .when(selected, |d| d.bg(c(p.tree_selection)))
        .when(!selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
        .relative()
}

fn chip(text: String) -> gpui::Div {
    let p = Palette::current();
    div()
        .flex_none()
        .px_2()
        .rounded_full()
        .border_1()
        .border_color(c(p.separator))
        .text_xs()
        .text_color(c(p.ui_muted))
        .child(text)
}

fn two_lines(first: gpui::Div, rest: Vec<String>) -> gpui::Div {
    let p = Palette::current();
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .child(first)
        .children(rest.into_iter().map(|line| {
            div()
                .truncate()
                .text_xs()
                .text_color(c(p.ui_muted))
                .child(line)
        }))
}

/// A column of fixed width; its words wrap, so that none is cut (behaviour 25).
fn column(width: f32, lines: Vec<String>, tone: Option<Tone>) -> gpui::Div {
    let p = Palette::current();
    let mut lines = lines.into_iter();
    let first = lines.next().unwrap_or_default();
    div()
        .w(px(width))
        .flex_none()
        .child(
            div()
                .when_some(tone, |d, tone| d.text_color(c(p.status_text(tone))))
                .child(first),
        )
        .children(lines.map(|line| div().text_xs().text_color(c(p.ui_muted)).child(line)))
}

fn coloured(word: String, state: State) -> gpui::Div {
    let p = Palette::current();
    let tone = match state {
        State::Error => Some(Tone::Error),
        s if s.waits() || s == State::NoSignOfLife => Some(Tone::Warning),
        _ => None,
    };
    div()
        .when_some(tone, |d, tone| d.text_color(c(p.status_text(tone))))
        .child(word)
}

/// The path of a project as shown, with `~` for the home folder.
fn shown_root(root: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    crate::chrome::tilde(root, home.as_deref())
}

impl OverviewView {
    /// Keeps the selection on a row that is there, in the list that has the keys.
    fn settle_selection(&mut self, waits: &[WaitRow], window: &mut Window, cx: &mut Context<Self>) {
        // The keys never stay on something that is gone.
        let stop_gone = self.stop_focus.is_focused(window) && !self.offers_stop()
            || self.button_focus.is_focused(window) && !self.selected_has_button();
        if stop_gone || self.waiting.has_focus(window) && waits.is_empty() {
            window.focus(&self.list_focus, cx);
        }
        let in_waits = self.waiting.has_focus(window);
        let in_projects =
            self.list_focus.is_focused(window) || self.button_focus.is_focused(window);
        let first = |wait: bool| {
            let mut keys = self.shown.iter();
            keys.find(|k| matches!(k, RowKey::Wait(_)) == wait).cloned()
        };
        let there = (self.selected.as_ref()).is_some_and(|s| self.shown.contains(s));
        let waits_on = matches!(self.selected, Some(RowKey::Wait(_)));
        self.selected = match self.selected.take() {
            _ if in_waits && !(there && waits_on) => first(true),
            // Its project's row when a task went, else the first.
            Some(RowKey::Task(t)) if !there => {
                let head = RowKey::Project(t.project);
                (self.shown.contains(&head).then_some(head)).or_else(|| first(false))
            }
            was if there && !(in_projects && waits_on) => was,
            _ if in_projects => first(false),
            _ => self.shown.first().cloned(),
        };
        // The buttons of a row that ended are gone.
        let ended = |key: &WaitKey| waits.iter().any(|w| w.key == *key && w.end.is_some());
        if self.waiting.on_button(window)
            && matches!(&self.selected, Some(RowKey::Wait(key)) if ended(key))
        {
            window.focus(&self.waiting.focus, cx);
        }
    }
}

impl Render for OverviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let now = sessions::unix_now();
        self.drawn_at.set(now);
        let (waits, rows) = self.put_rows(window);
        self.settle_selection(&waits, window, cx);
        self.button_focused = self.button_focus.is_focused(window);
        self.waiting_frame(window);
        self.fit_columns(cx);
        let overview = self.overview.clone();
        let mut drawn: Vec<gpui::AnyElement> = Vec::new();
        if !waits.is_empty() {
            let open = waits.iter().filter(|w| w.end.is_none()).count();
            drawn.push(self.waiting_heading(open, window).into_any_element());
        }
        for w in &waits {
            let on = matches!(&self.selected, Some(RowKey::Wait(key)) if *key == w.key);
            drawn.push(self.waiting_row(w, on, now, cx));
        }
        let nothing = waits.is_empty() && rows.is_empty();
        let none_left = rows.is_empty() && !self.choice.words.is_empty();
        if !rows.is_empty() || none_left {
            // Over what it is about, and scrolled with it: a request keeps all the room.
            drawn.push(self.choice_row(window, cx).into_any_element());
        }
        drawn.extend(rows.iter().map(|r| {
            let on = self.selected.as_ref() == Some(&r.key);
            let task = |p: usize, t: usize| &overview.projects[p].project.tasks[t];
            match (r.at, &r.key) {
                (At::Group(count, (p, t)), RowKey::Group(key)) => {
                    self.group_row(key, count, task(p, t), on, cx)
                }
                (At::Task(p, t), _) => {
                    self.task_row(&overview.projects[p], task(p, t), on, now, cx)
                }
                (At::Project(p) | At::Group(_, (p, _)), _) => {
                    self.project_row(&overview.projects[p], on, cx)
                }
            }
        }));
        let empty = (nothing || none_left).then(|| {
            let text = if none_left {
                t!("overview-filter-none")
            } else if self.read_once {
                t!("overview-empty")
            } else {
                t!("overview-reading")
            };
            div()
                .p_4()
                .text_color(c(p.ui_muted))
                .relative()
                .semantics(
                    Semantics::new(Role::Status)
                        .name(text.clone())
                        .test_id("overview-empty"),
                )
                .child(text)
        });
        let outline = self.list_focus.is_focused(window);
        div()
            .id("overview")
            .key_context("Overview")
            // What waits, its buttons, grouping and filter, the projects, their button, Stop All: Tab goes in this order.
            .tab_group()
            .on_key_down(cx.listener(Self::on_key))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(c(p.island))
            .child(self.header(window, cx))
            .child(
                div()
                    .id("overview-list")
                    .track_focus(&self.list_focus)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px_2()
                    .pb_2()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_1()
                    .border_color(if outline {
                        c(p.focus_outline())
                    } else {
                        gpui::transparent_black()
                    })
                    .on_hover(cx.listener(|this, over: &bool, _, _| this.pointer = *over))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Tree)
                            .name(t!("overview-list"))
                            .test_id("overview-list")
                            .focused(outline)
                            .handles_keys(LIST_KEYS),
                    )
                    .children(drawn)
                    .children(empty)
                    // The last line of the list, not a bar under it: a request keeps the room.
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("overview-footer")),
                    ),
            )
    }
}
