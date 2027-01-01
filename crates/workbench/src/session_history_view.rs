//! The Session History tool window (`SPEC-0344` v2 behaviours 17–21): the project's agent sessions
//! newest first on the left, the selected session's summary and timeline on the right. It reads
//! the record beside the person's grant file off the window's thread and changes nothing; every
//! node's effect is `none` (behaviour 20). Play, Pause, Step and Speed replay the timeline at the
//! pace it was recorded (behaviour 22). The recording switch and Delete change the person's own
//! record, effect `write` (v6 behaviour 34). The model is [`crate::session_history_model`].

use ferris_idea_i18n::{protected, t};
use std::ops::Range;
use std::path::PathBuf;

use ferris_idea_core::session_history::{SessionList, SessionPage, SessionSummary};
use gpui::{
    Context, FocusHandle, ScrollStrategy, UniformListScrollHandle, Window, div, prelude::*, px,
    uniform_list,
};

use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::session_history_model::{self as model, Replay, TimelineRow};
use crate::workbench_view::c;

/// The height of a timeline row: two lines (behaviour 19).
const ROW: f32 = 36.;

/// What one round of reading answered.
struct Read {
    list: SessionList,
    selected: Option<String>,
    summary: Vec<(&'static str, String)>,
    timeline: Vec<TimelineRow>,
    page: Option<SessionPage>,
    error: Option<String>,
    recording: bool,
}

fn read(dir: Option<PathBuf>, root: PathBuf, kept: Option<String>) -> Read {
    let mut r = Read {
        list: SessionList::default(),
        selected: None,
        summary: Vec::new(),
        page: None,
        timeline: Vec::new(),
        error: None,
        recording: true,
    };
    let Some(dir) = dir else {
        r.error = Some(t!("b2-history-no-folder"));
        return r;
    };
    r.recording = ferris_idea_core::session_history::recording_on(&dir, &root);
    r.list = model::list(&dir, &root);
    r.selected = model::selection(&r.list, kept.as_deref());
    if let Some(id) = &r.selected {
        match model::read(&dir, &root, id) {
            Ok(page) => {
                r.summary = model::summary(&page, &jiff::tz::TimeZone::system());
                r.timeline = model::timeline(&page.lines);
                r.page = Some(page);
            }
            Err(e) => r.error = Some(e),
        }
    }
    r
}

/// The Session History tool window.
pub struct SessionHistoryToolView {
    root: PathBuf,
    /// The history folder (beside the grant file).
    dir: Option<PathBuf>,
    focus: FocusHandle,
    list: SessionList,
    selected: Option<String>,
    summary: Vec<(&'static str, String)>,
    timeline: Vec<TimelineRow>,
    busy: bool,
    loaded: bool,
    error: Option<String>,
    remote: bool,
    /// The running replay (behaviour 22).
    replay: Option<Replay>,
    /// The speed of the next replay.
    speed: u32,
    /// Raised whenever a waiting step of the replay no longer applies.
    generation: u64,
    /// Whether the project's sessions are recorded (v6 behaviour 31).
    recording: bool,
    /// Delete was clicked once and asks to be clicked again (v6 behaviour 34).
    confirm_delete: bool,
    /// The session read and the language its lines were worded in (SPEC-0369 behaviour 3).
    page: Option<SessionPage>,
    language: u64,
    scroll: UniformListScrollHandle,
}

impl SessionHistoryToolView {
    /// The window of the project at `root`, reading the history folder `dir`.
    pub fn new(root: PathBuf, dir: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        Self {
            root,
            dir,
            focus: cx.focus_handle(),
            list: SessionList::default(),
            selected: None,
            summary: Vec::new(),
            page: None,
            timeline: Vec::new(),
            busy: false,
            loaded: false,
            error: None,
            remote: false,
            replay: None,
            speed: model::SPEEDS[0],
            generation: 0,
            recording: true,
            confirm_delete: false,
            language: ferris_idea_i18n::revision(),
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// The running replay.
    pub fn replay(&self) -> Option<Replay> {
        self.replay
    }

    /// The speed of the replay.
    pub fn speed(&self) -> u32 {
        self.speed
    }

    /// Focus handle of the window.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The sessions, newest first.
    pub fn sessions(&self) -> &[SessionSummary] {
        &self.list.sessions
    }

    /// The selected session's id.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// The selected session's summary lines.
    pub fn summary(&self) -> &[(&'static str, String)] {
        &self.summary
    }

    /// The selected session's timeline.
    pub fn timeline(&self) -> &[TimelineRow] {
        &self.timeline
    }

    /// A read runs.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Whether the project's sessions are recorded (v6 behaviour 31).
    pub fn recording(&self) -> bool {
        self.recording
    }

    /// Switches recording of the project on or off (v6 behaviours 31 and 34), then reads again.
    pub fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.dir.clone() else { return };
        let on = !self.recording;
        if let Err(e) = ferris_idea_core::session_history::set_recording(&dir, &self.root, on) {
            self.error = Some(String::from(protected!(
                "b2-history-asks-unchanged",
                why = e.to_string()
            )));
            cx.notify();
            return;
        }
        self.recording = on;
        self.refresh(cx);
    }

    /// Deletes the selected session on the second click (v6 behaviours 33 and 34), then reads
    /// again.
    pub fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let (Some(dir), Some(id)) = (self.dir.clone(), self.selected.clone()) else {
            return;
        };
        if !self.confirm_delete {
            self.confirm_delete = true;
            cx.notify();
            return;
        }
        self.confirm_delete = false;
        match ferris_idea_core::session_history::delete_session(&dir, &self.root, &id) {
            Ok(()) => {
                self.selected = None;
                self.refresh(cx);
            }
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }

    /// The sessions were read at least once.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// Reads the history folder `dir` from now on.
    pub fn set_dir(&mut self, dir: Option<PathBuf>) {
        self.dir = dir;
    }

    /// Marks the project as one on another machine (behaviour 17).
    pub fn set_remote(&mut self, remote: bool, cx: &mut Context<Self>) {
        self.remote = remote;
        cx.notify();
    }

    /// Reads the sessions and the selected one again in the background (behaviour 17).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.remote || self.busy {
            return;
        }
        self.busy = true;
        let (dir, root, kept) = (self.dir.clone(), self.root.clone(), self.selected.clone());
        let task = cx
            .background_executor()
            .spawn(async move { read(dir, root, kept) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.loaded = true;
                this.list = r.list;
                this.selected = r.selected;
                this.summary = r.summary;
                this.timeline = r.timeline;
                this.page = r.page;
                this.language = ferris_idea_i18n::revision();
                this.error = r.error;
                this.recording = r.recording;
                this.confirm_delete = false;
                // A new read ends the replay and shows the whole timeline (behaviour 22).
                this.replay = None;
                this.generation += 1;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Shows session `id` (behaviour 18).
    pub fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.selected.as_deref() != Some(id) {
            self.selected = Some(id.to_owned());
            self.confirm_delete = false;
            self.refresh(cx);
        }
    }

    /// Plays the timeline from its first line, or on from a paused one (behaviour 22).
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.timeline.is_empty() {
            return;
        }
        let rows = self.timeline.len();
        match &mut self.replay {
            Some(r) if r.cursor + 1 < rows => r.playing = true,
            _ => self.replay = Some(Replay::start(self.speed)),
        }
        self.generation += 1;
        self.show_current(cx);
        self.schedule(cx);
    }

    /// Stops the replay where it is.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if let Some(r) = &mut self.replay {
            r.playing = false;
        }
        self.generation += 1;
        cx.notify();
    }

    /// Shows the next line at once and pauses; the first step starts at the first line.
    pub fn step(&mut self, cx: &mut Context<Self>) {
        if self.timeline.is_empty() {
            return;
        }
        match &mut self.replay {
            Some(r) => {
                r.playing = false;
                r.step(&self.timeline);
            }
            None => {
                self.replay = Some(Replay {
                    playing: false,
                    ..Replay::start(self.speed)
                })
            }
        }
        self.generation += 1;
        self.show_current(cx);
    }

    /// Takes the next speed: 1×, 2×, 4×, 10× (behaviour 22).
    pub fn cycle_speed(&mut self, cx: &mut Context<Self>) {
        self.speed = model::next_speed(self.speed);
        if let Some(r) = &mut self.replay {
            r.speed = self.speed;
            if r.playing {
                self.generation += 1;
                self.schedule(cx);
            }
        }
        cx.notify();
    }

    fn show_current(&mut self, cx: &mut Context<Self>) {
        if let Some(r) = self.replay {
            self.scroll.scroll_to_item(r.cursor, ScrollStrategy::Center);
        }
        cx.notify();
    }

    /// Waits for the next line's time, then shows it.
    fn schedule(&mut self, cx: &mut Context<Self>) {
        let Some(wait) = self.replay.and_then(|r| r.wait(&self.timeline)) else {
            return;
        };
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                let Some(r) = &mut this.replay else { return };
                if !r.playing {
                    return;
                }
                let more = r.step(&this.timeline);
                this.show_current(cx);
                if more {
                    this.schedule(cx);
                }
            });
        })
        .detach();
    }

    fn button(
        &self,
        id: &'static str,
        title: String,
        effect: Effect,
        run: fn(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = Palette::current();
        div()
            .id(id)
            .h(px(22.))
            .px(px(6.))
            .flex()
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
                    .effects(&[effect]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                run(this, cx);
            }))
    }

    fn session_row(
        &self,
        i: usize,
        s: &SessionSummary,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        let on = self.selected.as_deref() == Some(s.id.as_str());
        let started = crate::history_model::stamp(s.started, &jiff::tz::TimeZone::system());
        let first = format!("{started} · {}", model::mask(&s.client));
        let second = model::row_text(s);
        let id = s.id.clone();
        div()
            .id(("session-history-row", i))
            .px_2()
            .py_1()
            .flex()
            .flex_col()
            .rounded(px(4.))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .child(div().text_color(c(p.ui_text)).child(first.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(second.clone()),
            )
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(format!("{first} — {second}"))
                    .test_id(format!("session-history-session-{}", s.id))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.select(&id, cx);
            }))
    }

    fn timeline_row(r: &TimelineRow, current: bool) -> gpui::AnyElement {
        let p = Palette::current();
        let color = c(if r.failed {
            p.status_text(Status::Error)
        } else {
            p.ui_text
        });
        div()
            .h(px(ROW))
            .px_2()
            .flex()
            .flex_col()
            .justify_center()
            .overflow_hidden()
            .when(current, |d| d.bg(c(p.tree_selection)))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_color(color)
                    .child(r.title.clone()),
            )
            .child(
                div()
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .font_family(crate::fonts::editor_family())
                    .child(r.detail.clone()),
            )
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(r.title.clone())
                    .value(r.detail.clone())
                    .test_id(format!("session-history-line-{}", r.seq))
                    .selected(current)
                    .effects(&[Effect::None]),
            )
            .into_any_element()
    }

    fn detail_pane(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let rows = self.timeline.clone();
        // While a replay runs, the lines up to the current one (behaviour 22).
        let (count, current) = match self.replay {
            Some(r) => (r.cursor + 1, Some(r.cursor)),
            None => (rows.len(), None),
        };
        let playing = self.replay.is_some_and(|r| r.playing);
        let controls = div()
            .flex()
            .gap_1()
            .mt_1()
            .child(if playing {
                self.button(
                    "session-history-pause",
                    t!("b2-history-pause"),
                    Effect::None,
                    Self::pause,
                    cx,
                )
                .into_any_element()
            } else {
                self.button(
                    "session-history-play",
                    t!("b2-history-play"),
                    Effect::None,
                    Self::play,
                    cx,
                )
                .into_any_element()
            })
            .child(self.button(
                "session-history-step",
                t!("b2-history-step"),
                Effect::None,
                Self::step,
                cx,
            ))
            .child(self.button(
                "session-history-speed",
                t!("b2-history-speed", speed = self.speed.to_string()),
                Effect::None,
                Self::cycle_speed,
                cx,
            ))
            .child(self.button(
                "session-history-delete",
                if self.confirm_delete {
                    String::from(protected!("b2-history-asks-confirm"))
                } else {
                    String::from(protected!("b2-history-asks-delete"))
                },
                Effect::Write,
                Self::delete_selected,
                cx,
            ));
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .py_2()
                    .children(self.summary.iter().map(|(label, value)| {
                        let line = t!(
                            "b2-history-line",
                            label = model::label_words(label),
                            value = value.as_str()
                        );
                        div()
                            .text_color(c(p.ui_muted))
                            .child(line.clone())
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(line.clone())
                                    .test_id(format!("session-history-summary-{label}")),
                            )
                    }))
                    .when(!self.timeline.is_empty(), |d| {
                        d.child(
                            div()
                                .mt_1()
                                .text_xs()
                                .text_color(c(p.ui_dim))
                                .child(String::from(protected!("b2-history-asks-data"))),
                        )
                        .child(controls)
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        uniform_list(
                            "session-history-timeline",
                            count,
                            cx.processor(move |_, range: Range<usize>, _, _| {
                                range
                                    .map(|i| Self::timeline_row(&rows[i], current == Some(i)))
                                    .collect()
                            }),
                        )
                        .track_scroll(&self.scroll)
                        .flex_1(),
                    )
                    .semantics(
                        Semantics::new(Role::List)
                            .name(t!("b2-history-timeline"))
                            .test_id("session-history-timeline"),
                    ),
            )
    }
}

impl Render for SessionHistoryToolView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        if self.language != ferris_idea_i18n::revision() {
            self.language = ferris_idea_i18n::revision();
            if let Some(page) = &self.page {
                self.summary = model::summary(page, &jiff::tz::TimeZone::system());
                self.timeline = model::timeline(&page.lines);
            }
        }
        let message = if self.remote {
            Some((t!("b2-history-remote"), false))
        } else if let Some(e) = &self.error {
            Some((e.clone(), true))
        } else if self.loaded && self.list.sessions.is_empty() {
            Some((t!("b2-history-empty"), false))
        } else {
            None
        };
        let refresh = div()
            .id("session-history-refresh")
            .h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(t!("b2-history-refresh"))
            .semantics(
                Semantics::new(Role::Button)
                    .name(t!("b2-history-refresh"))
                    .test_id("session-history-refresh")
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.refresh(cx);
            }));
        let switch = self.button(
            "session-history-recording",
            if self.recording {
                String::from(protected!("b2-history-asks-on-button"))
            } else {
                String::from(protected!("b2-history-asks-off-button"))
            },
            Effect::Write,
            Self::toggle_recording,
            cx,
        );
        let off = (!self.recording && !self.remote).then(|| {
            div()
                .text_color(c(p.ui_dim))
                .child(String::from(protected!("b2-history-asks-off")))
                .semantics(
                    Semantics::new(Role::Status)
                        .name(String::from(protected!("b2-history-asks-off")))
                        .test_id("session-history-off"),
                )
        });
        let sessions = self.list.sessions.clone();
        let rows: Vec<_> = sessions
            .iter()
            .enumerate()
            .map(|(i, s)| self.session_row(i, s, cx))
            .collect();
        div()
            .id("session-history-tool-window")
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
                    .when(!self.remote && self.dir.is_some(), |d| d.child(switch))
                    .children(off)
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
                                        .test_id("session-history-message"),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .id("session-history-list")
                            .w(px(280.))
                            .flex_none()
                            .h_full()
                            .p_1()
                            .border_r_1()
                            .border_color(c(p.separator))
                            .overflow_y_scroll()
                            .children(rows)
                            .semantics(
                                Semantics::new(Role::List)
                                    .name(t!("b2-history-sessions"))
                                    .test_id("session-history-list"),
                            ),
                    )
                    .child(self.detail_pane(cx)),
            )
    }
}
