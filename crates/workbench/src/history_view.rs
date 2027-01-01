//! The local history view (`SPEC-0085`): the changes of a file on the left, the state before the
//! chosen one against the current text on the right; Revert brings that state back. And the
//! deleted files of a folder, one of which Restore puts back (behaviours 19 to 22).

use ferris_idea_i18n::t;
use std::ops::Range;

use ferris_idea_core::{DeletedFiles, MAX_DELETED_LISTED, Revision};
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, ScrollStrategy,
    UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};

use crate::DiffView;
use crate::history_model::{before_of, label, matching, patch, stamp};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// What the view asks the workbench to do.
pub enum HistoryEvent {
    /// Replace the current text with this text (the state before the chosen change).
    Revert(String),
    /// Put this patch on the clipboard (`SPEC-0085` v2 behaviour 11); empty without differences.
    Patch(String),
    /// Close the view.
    Close,
}

/// The local history of one file.
pub struct HistoryView {
    /// The file's path in the workspace.
    title: String,
    revisions: Vec<Revision>,
    /// Content of each revision (`None` for a deletion).
    contents: Vec<Option<String>>,
    current: String,
    selected: usize,
    /// The search text (behaviour 10).
    query: String,
    /// The entries the search lets through, newest first.
    shown: Vec<usize>,
    zone: jiff::tz::TimeZone,
    diff: Entity<DiffView>,
    focus: FocusHandle,
}

impl EventEmitter<HistoryEvent> for HistoryView {}

impl HistoryView {
    /// A view of `revisions` (newest first) with their `contents` against the `current` text.
    pub fn new(
        title: String,
        revisions: Vec<Revision>,
        contents: Vec<Option<String>>,
        current: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let zone = jiff::tz::TimeZone::system();
        let diff = Self::diff_of(&title, &revisions, &contents, &current, 0, &zone, cx);
        let shown = (0..revisions.len()).collect();
        Self {
            title,
            revisions,
            contents,
            current,
            selected: 0,
            query: String::new(),
            shown,
            zone,
            diff,
            focus: cx.focus_handle(),
        }
    }

    fn diff_of(
        title: &str,
        revisions: &[Revision],
        contents: &[Option<String>],
        current: &str,
        i: usize,
        zone: &jiff::tz::TimeZone,
        cx: &mut Context<Self>,
    ) -> Entity<DiffView> {
        let before = before_of(contents, i);
        let rows = ferris_idea_vcs::side_by_side(&before, current);
        let left = revisions
            .get(i)
            .map(|r| ferris_idea_i18n::t!("diff-before", time = stamp(r.time, zone)))
            .unwrap_or_default();
        let title = title.to_owned();
        cx.new(|cx| {
            DiffView::new(title, rows, cx)
                .with_sides(&left, &ferris_idea_i18n::t!("diff-current"))
                .with_filler_marks()
                .with_stepping()
        })
    }

    /// The view's title: "Local History: <file name>" (behaviour 7).
    pub fn heading(&self) -> String {
        let name = self.title.rsplit('/').next().unwrap_or(&self.title);
        t!("popups-history", name = name)
    }

    /// Focus handle of the view.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Number of revisions listed.
    pub fn revision_count(&self) -> usize {
        self.revisions.len()
    }

    /// The rows the list shows, as their text (behaviour 8).
    pub fn rows(&self) -> Vec<String> {
        self.shown
            .iter()
            .map(|&i| label(&self.revisions[i], &self.zone))
            .collect()
    }

    /// The search text.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The chosen entry (an index into the revisions, newest first).
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The comparison of the chosen entry.
    pub fn diff(&self) -> Entity<DiffView> {
        self.diff.clone()
    }

    /// Differences between the state before the chosen change and the current text.
    pub fn differences(&self, cx: &gpui::App) -> usize {
        self.diff.read(cx).differences()
    }

    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.revisions.len() {
            return;
        }
        self.selected = i;
        self.diff = Self::diff_of(
            &self.title,
            &self.revisions,
            &self.contents,
            &self.current,
            i,
            &self.zone,
            cx,
        );
    }

    /// Chooses the entry `by` rows below (above) the chosen one in the shown list.
    fn move_by(&mut self, down: bool, cx: &mut Context<Self>) {
        let at = self.shown.iter().position(|&i| i == self.selected);
        let to = match at {
            Some(at) if down => self.shown.get(at + 1),
            Some(at) => at.checked_sub(1).and_then(|a| self.shown.get(a)),
            None => self.shown.first(),
        };
        if let Some(&to) = to {
            self.select(to, cx);
        }
    }

    /// Narrows the list to the entries whose state before contains `query` (behaviour 10).
    fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.query = query;
        self.shown = matching(&self.contents, &self.query);
        if !self.shown.contains(&self.selected)
            && let Some(&first) = self.shown.first()
        {
            self.select(first, cx);
        }
        cx.notify();
    }

    /// Takes text the platform's text input committed: it extends the search (behaviour 10).
    fn take_committed(&mut self, text: &str, cx: &mut Context<Self>) {
        let query = format!("{}{text}", self.query);
        self.set_query(query, cx);
    }

    /// Asks the workbench to put the state before the chosen change back (behaviour 9); nothing
    /// for a deletion.
    pub fn revert(&mut self, cx: &mut Context<Self>) {
        let at = (self.selected + 1).min(self.contents.len().saturating_sub(1));
        if let Some(Some(text)) = self.contents.get(at) {
            cx.emit(HistoryEvent::Revert(text.clone()));
        }
    }

    /// Asks the workbench to put a patch from the state before the chosen change to the current
    /// text on the clipboard (behaviour 11).
    pub fn create_patch(&mut self, cx: &mut Context<Self>) {
        let before = before_of(&self.contents, self.selected);
        cx.emit(HistoryEvent::Patch(patch(
            &self.title,
            &before,
            &self.current,
        )));
    }

    /// Up/Down choose an entry, F7/⇧F7 step through its differences, typed text searches, ⌫
    /// shortens the search, Escape clears it and then closes (behaviours 3 and 10).
    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        // The first and the last entry (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge(k, self.shown.len()) {
            if let Some(&to) = self.shown.get(to) {
                self.select(to, cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return;
        }
        // Typed text arrives through the platform's text input (`SPEC-0004` v6 behaviour 17).
        if crate::committed_text::leave_to_text_input(k.key_char.as_deref(), false) {
            return;
        }
        match (k.key.as_str(), k.modifiers.shift) {
            ("down", false) => self.move_by(true, cx),
            ("up", false) => self.move_by(false, cx),
            ("f7", shift) => {
                self.diff.update(cx, |d, _| d.step(!shift));
            }
            ("backspace", _) if !self.query.is_empty() => {
                let mut query = self.query.clone();
                query.pop();
                self.set_query(query, cx);
            }
            ("escape", false) if !self.query.is_empty() => self.set_query(String::new(), cx),
            ("escape", false) => cx.emit(HistoryEvent::Close),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

crate::committed_text::committed_text_input!(HistoryView, take_committed);

impl Render for HistoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let rows: Vec<(usize, String, bool)> = self
            .shown
            .iter()
            .map(|&i| {
                let r = &self.revisions[i];
                (i, label(r, &self.zone), r.deleted)
            })
            .collect();
        let selected = self.selected;
        let empty = rows.is_empty();
        let list = uniform_list(
            "history-revisions",
            rows.len(),
            cx.processor(move |_this, range: Range<usize>, _window, cx| {
                range
                    .map(|k| {
                        let (i, text, deleted) = rows[k].clone();
                        div()
                            .id(("history-row", i))
                            .w_full()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .px_2()
                            .rounded(px(4.))
                            .overflow_hidden()
                            .when(i == selected, |d| d.bg(c(p.tree_selection)))
                            .when(i != selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .when(deleted, |d| d.text_color(c(p.ui_dim)))
                            .child(text.clone())
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.select(i, cx);
                                cx.notify();
                            }))
                            .semantics(
                                Semantics::new(Role::ListItem)
                                    .name(text)
                                    .test_id(format!("history-row-{i}"))
                                    .selected(i == selected)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .px_1()
        .flex_1();
        let button = |id: &'static str, label: String, effect: Effect, primary: bool| {
            div()
                .id(id)
                .px_2()
                .py(px(2.))
                .rounded(px(4.))
                .cursor_pointer()
                .when(primary, |d| d.bg(c(p.accent)).text_color(c(p.accent_text)))
                .when(!primary, |d| d.hover(|s| s.bg(c(p.toolbar_hover))))
                .child(label.clone())
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[effect]),
                )
        };
        div()
            .id("history-view")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .child(crate::committed_text::input_area(&self.focus, cx.entity()))
            .size_full()
            .flex()
            .child(
                div()
                    .w(px(280.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(c(p.separator))
                    .child(
                        div()
                            .h(px(36.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px_3()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(self.heading())
                            .semantics(
                                Semantics::new(Role::Status)
                                    .name(self.heading())
                                    .test_id("history-title"),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .pb_1()
                            .child(
                                button("history-revert", t!("popups-revert"), Effect::Write, true)
                                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                        this.revert(cx)
                                    })),
                            )
                            .child(
                                button("history-patch", t!("popups-patch"), Effect::None, false)
                                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                        this.create_patch(cx)
                                    })),
                            ),
                    )
                    .when(!self.query.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_none()
                                .mx_2()
                                .mb_1()
                                .px_2()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(c(p.accent))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(t!("popups-search-query", query = &self.query))
                                .semantics(
                                    Semantics::new(Role::TextInput)
                                        .name(t!("popups-search"))
                                        .value(self.query.clone())
                                        .test_id("history-search"),
                                ),
                        )
                    })
                    .when(empty, |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_color(c(p.ui_muted))
                                .child(t!("popups-no-entry", query = &self.query))
                                .semantics(
                                    Semantics::new(Role::Status)
                                        .name(t!("popups-no-entry", query = &self.query))
                                        .test_id("history-none"),
                                ),
                        )
                    })
                    .child(div().flex_1().min_h_0().flex().flex_col().child(list)),
            )
            .child(div().flex_1().min_w_0().child(self.diff.clone()))
    }
}

/// What the view of deleted files asks the workbench to do.
pub enum DeletedEvent {
    /// Put this file (workspace-relative) back.
    Restore(String),
    /// Close the view.
    Close,
}

/// The deleted files below a folder (`SPEC-0085` v4 behaviour 21).
pub struct DeletedView {
    heading: String,
    /// Each file's workspace-relative path and the text of its row, newest deletion first.
    files: Vec<(String, String)>,
    more: bool,
    selected: usize,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<DeletedEvent> for DeletedView {}

impl DeletedView {
    /// The `deleted` files below `folder` (workspace-relative, empty for the project) named `name`.
    pub fn new(name: &str, folder: &str, deleted: DeletedFiles, cx: &mut Context<Self>) -> Self {
        let zone = jiff::tz::TimeZone::system();
        let files = deleted
            .files
            .into_iter()
            .map(|f| {
                let below = f.path.strip_prefix(folder).unwrap_or(&f.path);
                let row = format!(
                    "{} · {}",
                    below.trim_start_matches('/'),
                    stamp(f.time, &zone)
                );
                (f.path, row)
            })
            .collect();
        Self {
            heading: t!("popups-deleted-files", name = name),
            files,
            more: deleted.more,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    /// The view's title.
    pub fn heading(&self) -> &str {
        &self.heading
    }

    /// Focus handle of the view.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The rows the list shows.
    pub fn rows(&self) -> Vec<String> {
        self.files.iter().map(|(_, row)| row.clone()).collect()
    }

    fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.files.len() {
            self.selected = i;
            self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        if let Some((path, _)) = self.files.get(self.selected) {
            cx.emit(DeletedEvent::Restore(path.clone()));
        }
    }

    /// Up, Down, Home and End choose, Enter restores, Escape closes.
    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if let Some(to) = crate::list_nav::edge(k, self.files.len()) {
            self.select(to, cx);
        } else if k.modifiers.modified() {
            return;
        } else {
            match k.key.as_str() {
                "down" => self.select(self.selected + 1, cx),
                "up" => self.select(self.selected.saturating_sub(1), cx),
                "enter" => self.restore(cx),
                "escape" => cx.emit(DeletedEvent::Close),
                _ => return,
            }
        }
        cx.stop_propagation();
    }
}

impl Render for DeletedView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let files = self.files.clone();
        let selected = self.selected;
        let list = uniform_list(
            "deleted-files",
            files.len(),
            cx.processor(move |_this, range: Range<usize>, _window, cx| {
                range
                    .map(|i| {
                        let text = files[i].1.clone();
                        div()
                            .id(("deleted-row", i))
                            .w_full()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .px_2()
                            .rounded(px(4.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .when(i == selected, |d| d.bg(c(p.tree_selection)))
                            .when(i != selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(text.clone())
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                                window.focus(&this.focus, cx);
                                this.select(i, cx);
                            }))
                            .semantics(
                                Semantics::new(Role::ListItem)
                                    .name(text)
                                    .test_id(format!("deleted-row-{i}"))
                                    .selected(i == selected)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .px_1()
        .flex_1();
        let button = |id: &'static str, label: String, effect: Effect, primary: bool| {
            div()
                .id(id)
                .px_2()
                .py(px(2.))
                .rounded(px(4.))
                .cursor_pointer()
                .when(primary, |d| d.bg(c(p.accent)).text_color(c(p.accent_text)))
                .when(!primary, |d| d.hover(|s| s.bg(c(p.toolbar_hover))))
                .child(label.clone())
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[effect]),
                )
        };
        let note = |id: &'static str, text: String| {
            div()
                .px_3()
                .py_1()
                .text_color(c(p.ui_muted))
                .child(text.clone())
                .semantics(Semantics::new(Role::Status).name(text).test_id(id))
        };
        div()
            .id("deleted-view")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .flex()
            .flex_col()
            .child(note("deleted-title", self.heading.clone()))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .px_2()
                    .pb_1()
                    .child(
                        button("deleted-restore", t!("popups-restore"), Effect::Write, true)
                            .on_click(
                                cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.restore(cx)),
                            ),
                    )
                    .child(
                        button("deleted-close", t!("popups-close"), Effect::None, false).on_click(
                            cx.listener(|_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(DeletedEvent::Close)
                            }),
                        ),
                    ),
            )
            .when(self.more, |d| {
                d.child(note(
                    "deleted-more",
                    t!("popups-newest", max = MAX_DELETED_LISTED),
                ))
            })
            .child(div().flex_1().min_h_0().flex().flex_col().child(list))
    }
}
