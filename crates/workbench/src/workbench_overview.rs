//! The tab "Overview" in the workbench (`SPEC-0392` behaviours 20 and 22): its button in the
//! header, its tab beside the files' tabs, and the ways from it to a project and a task.

use std::path::Path;
use std::sync::Arc;

use ferris_idea_core::ai_inbox::Target;
use ferris_idea_core::overview::{Overview, canonical_root};
use ferris_idea_i18n::t;
use gpui::{App, AppContext, Context, Div, Entity, Stateful, Window, div, prelude::*, px};

use super::answer::does;
use super::bars::with_word;
use super::{WorkbenchView, c};
use crate::overview_feed::{self, OverviewFeed, WithoutWindow};
use crate::overview_view::{OverviewEvent, OverviewView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::{Tipped, declared};

/// The action of the button and the key.
pub(crate) const OVERVIEW: &str = "FerrisIDEA.Overview";
/// The space before the number in the button and beside its digits.
const COUNT_SPACE: f32 = 6.;
const COUNT_PADDING: f32 = 6.;

/// The overview of one window.
pub(super) struct OverviewState {
    feed: Entity<OverviewFeed>,
    /// Its tab, while it is open.
    view: Option<Entity<OverviewView>>,
    /// The tab is the one in front.
    shown: bool,
    /// How many tasks wait, as the header shows it.
    waiting: usize,
    /// The agents without a window, whose sign stands beside that number (`SPEC-0393` behaviour 8).
    without_window: WithoutWindow,
    _feed: gpui::Subscription,
    _events: Option<gpui::Subscription>,
}

impl OverviewState {
    /// The state of a new window: its header counts what waits in every project.
    pub(super) fn new(cx: &mut Context<WorkbenchView>) -> Self {
        let feed = overview_feed::shared(cx);
        let follow = cx.observe(&feed, |this, feed, cx| {
            let feed = feed.read(cx);
            let now = (feed.overview().now.waiting, feed.without_window());
            let state = &mut this.overview;
            if (state.waiting, state.without_window) != now {
                (state.waiting, state.without_window) = now;
                cx.notify();
            }
        });
        Self {
            waiting: feed.read(cx).overview().now.waiting,
            without_window: feed.read(cx).without_window(),
            feed,
            view: None,
            shown: false,
            _feed: follow,
            _events: None,
        }
    }
}

impl WorkbenchView {
    /// The root of the window's project, when its files are on this computer.
    pub(crate) fn local_root(&self) -> Option<&Path> {
        (!self.files_elsewhere()).then_some(self.root.as_path())
    }

    /// The overview's view, while its tab is open.
    pub fn overview_view(&self) -> Option<Entity<OverviewView>> {
        self.overview.view.clone()
    }

    /// The overview as last read.
    pub fn overview_read(&self, cx: &App) -> Option<Arc<Overview>> {
        let feed = self.overview.feed.read(cx);
        feed.read_once().then(|| feed.overview().clone())
    }

    /// The overview when it is what the editor area shows.
    pub(super) fn overview_in_front(&self) -> Option<&Entity<OverviewView>> {
        let covered = self.diff.is_some()
            || self.history.is_some()
            || self.deleted.is_some()
            || self.merge.is_some()
            || self.er.is_some()
            || self.inbox.is_some();
        self.overview
            .view
            .as_ref()
            .filter(|_| self.overview.shown && !covered)
    }

    /// Whether the overview is what the editor area shows.
    pub fn overview_shown(&self) -> bool {
        self.overview_in_front().is_some()
    }

    /// The button and the key: to the overview, and back from it (behaviour 22).
    pub(super) fn toggle_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview_shown() {
            self.leave_overview(window, cx);
        } else {
            self.show_overview(window, cx);
        }
    }

    pub(crate) fn show_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.merge.is_some() {
            // The merge holds answers not saved yet: it is ended by the person, not by this.
            self.status = Some(t!("overview-merge-first"));
            cx.notify();
            return;
        }
        let view = match self.overview.view.clone() {
            Some(view) => view,
            None => {
                let own = self.local_root().map(canonical_root);
                let feed = self.overview.feed.clone();
                let view = cx.new(|cx| OverviewView::new(feed, own, cx));
                self.overview._events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &OverviewEvent, window, cx| match event {
                        OverviewEvent::Leave => this.leave_overview(window, cx),
                        OverviewEvent::OpenProject(root) => {
                            this.go_to_project(root, None, window, cx)
                        }
                        OverviewEvent::OpenTask { root, session } => {
                            this.go_to_project(root, Some(session.clone()), window, cx)
                        }
                    },
                ));
                self.overview.view = Some(view.clone());
                view
            }
        };
        // What else covers the editors gives way, as to a file's tab.
        self.close_diff_for_file_tab();
        self.history = None;
        self.deleted = None;
        self.er = None;
        self.inbox = None;
        self._inbox_events = None;
        self.focused_group = crate::editor_layout::MAIN;
        self.overview.shown = true;
        view.update(cx, |v, _| v.comes_to_front());
        window.focus(&view.read(cx).first_focus(), cx);
        cx.notify();
    }

    /// Another tab comes to the front; the overview's tab stays.
    pub(super) fn hide_overview(&mut self) {
        self.overview.shown = false;
    }

    fn leave_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_overview();
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Closes the overview's tab.
    pub(super) fn close_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.overview_shown();
        self.hide_overview();
        self.overview.view = None;
        self.overview._events = None;
        if front {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Brings the project at `root` to the front, in its window or a new one, and shows `session`
    /// there. Nothing of another project ends by it (behaviour 20).
    fn go_to_project(
        &mut self,
        root: &Path,
        session: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.local_root().is_some_and(|r| canonical_root(r) == root) {
            match session {
                Some(id) => self.open_inbox_target(Target::Session { id }, window, cx),
                None => self.leave_overview(window, cx),
            }
            return;
        }
        let root = root.to_path_buf();
        let this = cx.weak_entity();
        // After this update: the other window may ask this one, which is being updated.
        cx.defer(move |cx| {
            if let Err(why) = crate::project_windows::open_project(&root, cx) {
                let _ = this.update(cx, |this, cx| {
                    this.status = Some(why);
                    cx.notify();
                });
                return;
            }
            if let Some(session) = session {
                show_session_of(&root, session, cx);
            }
        });
    }

    /// The tab at the head of the tab row, while the overview is open.
    pub(super) fn overview_tab(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.overview.view.as_ref()?;
        let front = self.overview_shown();
        let p = Palette::current();
        let close = t!("overview-close");
        Some(
            crate::metrics::tab("overview-tab", front, front)
                .flex_none()
                .pr(px(ferris_idea_ui::metrics::TAB_CLOSE_PADDING - 1.))
                .relative()
                .semantics(
                    Semantics::new(Role::Tab)
                        .name(t!("overview-title"))
                        .test_id("overview-tab")
                        .selected(front)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(crate::metrics::tab_content(
                    crate::icon_images::icon("ferris-idea/overview"),
                    div().whitespace_nowrap().child(t!("overview-title")),
                ))
                .child(crate::metrics::tab_close(
                    div()
                        .id("overview-tab-close")
                        .group("overview-tab-close")
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(close)
                                .test_id("overview-tab-close")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .child(
                            div()
                                .size(px(crate::metrics::TAB_CLOSE_SIZE))
                                .rounded(px(3.))
                                .group_hover("overview-tab-close", |s| s.bg(c(p.toolbar_hover)))
                                .child(crate::icon_images::icon("general/closeSmall")),
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.close_overview(window, cx);
                        })),
                ))
                .on_mouse_up(
                    gpui::MouseButton::Middle,
                    cx.listener(|this, _, window, cx| this.close_overview(window, cx)),
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                    this.show_overview(window, cx)
                })),
        )
    }

    /// Whether the tab row has the overview's tab.
    pub(super) fn overview_tab_open(&self) -> bool {
        self.overview.view.is_some()
    }

    /// How many tasks wait for the person in every project, as the header shows it.
    pub fn overview_waiting(&self) -> usize {
        self.overview.waiting
    }

    /// The agents without a window, as the header shows them (`SPEC-0393` behaviour 8).
    pub fn agents_without_window(&self) -> WithoutWindow {
        self.overview.without_window
    }

    /// What stands beside the icon of the header's button: the number that waits, and the agents
    /// without a window.
    fn overview_signs(&self) -> impl Iterator<Item = String> + use<> {
        let waiting = self.overview.waiting;
        let waiting = (waiting > 0).then(|| waiting.to_string());
        waiting
            .into_iter()
            .chain(self.overview.without_window.words())
    }

    /// The width of the signs in the header's button, with their gaps.
    pub(super) fn overview_count_width(&self, text: &impl Fn(&str) -> f32) -> f32 {
        let signs = self.overview_signs();
        let each = signs.map(|s| text(&s) + COUNT_SPACE + 2. * COUNT_PADDING + 2.);
        match each.sum::<f32>() {
            0. => 0.,
            signs => signs + 2. * COUNT_PADDING,
        }
    }

    /// The button of the header, left of the project's name (behaviour 22), with its `word` when
    /// there is room. Its signs always stand: an agent never runs without a window unnoticed.
    pub(super) fn overview_button(
        &self,
        word: Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = Palette::current();
        let m = &p.metrics.toolbar;
        let front = self.overview_shown();
        let signs: Vec<String> = self.overview_signs().collect();
        let button = div()
            .id("overview-button")
            .map(crate::welcome_view::stop)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(m.button))
            .min_w(px(m.button))
            .rounded(px(m.radius))
            .when(front, |d| d.bg(c(p.toolbar_hover)))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .children(crate::title_bar::control())
            .tip(declared!(MAIN_TOOLBAR, "overview-button"))
            .when(!signs.is_empty(), |d| d.px(px(COUNT_PADDING)))
            .child(crate::icon_images::icon_sized(
                "ferris-idea/overview",
                m.icon,
            ));
        with_word(button, word, true)
            .children(signs.into_iter().map(|sign| {
                div()
                    .ml(px(COUNT_SPACE))
                    .px(px(COUNT_PADDING))
                    .rounded_full()
                    .border_1()
                    .border_color(c(p.separator))
                    .whitespace_nowrap()
                    .text_color(c(p.ui_text))
                    .child(sign)
            }))
            .semantics(does(
                Semantics::new(Role::Button)
                    .name(self.overview_button_name())
                    .test_id("overview-button")
                    .selected(front)
                    .keyboard_shortcut(crate::keymaps::label(OVERVIEW))
                    .action(AxAction::Click),
                OVERVIEW,
            ))
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                this.toggle_overview(window, cx)
            }))
    }

    /// What the button in the header is called: with the number that waits and the agents without
    /// a window.
    pub(super) fn overview_button_name(&self) -> String {
        let without = self.overview.without_window;
        without.button_name(self.overview.waiting)
    }
}

/// Shows `session` in the window of the project at `root`, which was just opened or brought to
/// the front.
pub(crate) fn show_session_of(root: &Path, session: String, cx: &mut App) {
    let bench = crate::project_windows::workbenches(cx)
        .into_iter()
        .find(|b| (b.read(cx).local_root()).is_some_and(|r| canonical_root(r) == root));
    let window = crate::project_windows::project_window(root, cx);
    if let (Some(window), Some(bench)) = (window, bench) {
        let _ = window.update(cx, |_, window, cx| {
            bench.update(cx, |b, cx| {
                b.open_inbox_target(Target::Session { id: session }, window, cx)
            });
        });
    }
}
