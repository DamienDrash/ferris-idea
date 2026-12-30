//! The person's choice in the overview (`SPEC-0392` behaviour 21): what the tasks are grouped by,
//! which groups are folded, both kept in the settings folder, and the words of the filter, which
//! last as long as the tab.

use std::path::PathBuf;

use ferris_idea_core::overview::Task;
use ferris_idea_core::overview::kept::{self, GroupBy, Kept};
use ferris_idea_i18n::t;
use gpui::{Context, Div, Entity, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use super::{OverviewView, row_frame};
use crate::editor_view::EditorView;
use crate::overview_model::{GroupKey, RowKey, filter_words, state_icon, state_word};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The width of the filter's field.
const FIELD: f32 = 240.;

/// The choice's controls.
pub(super) struct Choice {
    /// The file the choice is kept in.
    file: Option<PathBuf>,
    /// The person chose something here: what was kept no longer comes in.
    changed: bool,
    writing: bool,
    /// Something was chosen while the file was written.
    again: bool,
    groups: Vec<FocusHandle>,
    pub(super) field: Entity<EditorView>,
    /// The field's stop of Tab, which hands the keys on to the field.
    stop: FocusHandle,
    pub(super) words: Vec<String>,
    _typed: gpui::Subscription,
}

fn group_word(by: GroupBy) -> String {
    match by {
        GroupBy::Project => t!("overview-group-project"),
        GroupBy::State => t!("overview-group-state"),
        GroupBy::Computer => t!("overview-group-computer"),
        GroupBy::Agent => t!("overview-group-agent"),
    }
}

fn group_id(by: GroupBy) -> &'static str {
    match by {
        GroupBy::Project => "overview-group-project",
        GroupBy::State => "overview-group-state",
        GroupBy::Computer => "overview-group-computer",
        GroupBy::Agent => "overview-group-agent",
    }
}

impl Choice {
    /// The controls; what was kept is read in the background.
    pub(super) fn new(cx: &mut Context<OverviewView>) -> Self {
        let file = crate::appearance::ide_settings_file(cx)
            .and_then(|f| f.parent().map(|dir| dir.join(kept::FILE)));
        if let Some(file) = file.clone() {
            let read = cx.background_spawn(async move { kept::load(&file) });
            cx.spawn(async move |this, cx| {
                let kept = read.await;
                this.update(cx, |this: &mut OverviewView, cx| {
                    if !this.choice.changed {
                        this.rows.kept = kept;
                        this.rows.settle();
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        let field = cx.new(EditorView::field);
        let typed = cx.observe(&field, |this, field, cx| {
            let words = filter_words(&field.read(cx).state.buffer.text());
            if words != this.choice.words {
                this.choice.words = words;
                // Another list: its rows stand by urgency.
                this.rows.settle();
                cx.notify();
            }
        });
        Self {
            file,
            changed: false,
            writing: false,
            again: false,
            groups: (GroupBy::ALL.iter())
                .map(|_| cx.focus_handle().tab_index(2).tab_stop(true))
                .collect(),
            field,
            stop: cx.focus_handle().tab_index(2).tab_stop(true),
            words: Vec::new(),
            _typed: typed,
        }
    }

    /// Whether one of its controls has the focus.
    pub(super) fn has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.groups.iter().any(|h| h.is_focused(window))
            || self.field.read(cx).focus().is_focused(window)
    }
}

impl OverviewView {
    /// Writes the choice, one write after the other.
    pub(super) fn keep_choice(&mut self, cx: &mut Context<Self>) {
        self.choice.changed = true;
        let Some(file) = self.choice.file.clone() else {
            return;
        };
        if std::mem::replace(&mut self.choice.writing, true) {
            self.choice.again = true;
            return;
        }
        let kept: Kept = self.rows.kept.clone();
        // A choice that cannot be written still holds in this tab.
        let write = cx.background_spawn(async move { kept::save(&file, &kept).ok() });
        cx.spawn(async move |this, cx| {
            write.await;
            this.update(cx, |this, cx| {
                this.choice.writing = false;
                if std::mem::take(&mut this.choice.again) {
                    this.keep_choice(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn group_by(&mut self, by: GroupBy, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.rows.kept.group_by, by) != by {
            self.rows.settle();
            self.keep_choice(cx);
            cx.notify();
        }
    }

    /// The keys of the filter's field that lead out of it; all others are typed.
    fn filter_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return;
        }
        match k.key.as_str() {
            "tab" => {
                window.focus(&self.choice.stop, cx);
                if k.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
            }
            "escape" if !self.choice.field.read(cx).state.buffer.text().is_empty() => {
                (self.choice.field).update(cx, |f, cx| f.set_text("", cx));
            }
            "escape" => cx.emit(super::OverviewEvent::Leave),
            "enter" | "down" => {
                self.put_rows(window);
                let first = self
                    .shown
                    .iter()
                    .position(|k| !matches!(k, RowKey::Wait(_)));
                if let Some(at) = first {
                    self.select(at, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// "Group by" and the filter, over the projects and tasks.
    pub(super) fn choice_row(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.choice.stop.is_focused(window) {
            window.focus(&self.choice.field.read(cx).focus(), cx);
        }
        let p = Palette::current();
        let mut row = div()
            .flex_none()
            .px_3()
            .pt_3()
            .pb_1()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(t!("overview-group-by")),
            );
        for (by, focus) in GroupBy::ALL.into_iter().zip(&self.choice.groups) {
            let chosen = self.rows.kept.group_by == by;
            let on = focus.is_focused(window);
            let word = group_word(by);
            row = row.child(
                div()
                    .id(group_id(by))
                    .track_focus(focus)
                    .flex_none()
                    .px_2()
                    .py(px(2.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(if on { p.focus_outline() } else { p.separator }))
                    .when(chosen, |d| d.bg(c(p.tree_selection)))
                    .when(!chosen, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .relative()
                    .semantics(
                        Semantics::new(Role::RadioButton)
                            .name(t!("overview-group-by-name", what = &word))
                            .test_id(group_id(by))
                            .selected(chosen)
                            .focused(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(word)
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.group_by(by, cx);
                    })),
            );
        }
        let field = self.choice.field.clone();
        let on = field.read(cx).focus().is_focused(window);
        row.child(div().flex_1()).child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .child(div().text_color(c(p.ui_muted)).child(t!("overview-filter")))
                .child(
                    div()
                        .id("overview-filter")
                        .w(px(FIELD))
                        .track_focus(&self.choice.stop)
                        .capture_key_down(cx.listener(Self::filter_key))
                        .child(
                            crate::metrics::field_frame()
                                .when(on, |d| d.border_color(c(p.focus_outline())))
                                .child(field),
                        )
                        .relative()
                        .semantics(
                            Semantics::new(Role::TextInput)
                                .name(t!("overview-filter-name"))
                                .test_id("overview-filter")
                                .focused(on),
                        ),
                ),
        )
    }

    /// The row over the `count` tasks of a group that is not a project.
    pub(super) fn group_row(
        &self,
        key: &GroupKey,
        count: usize,
        first: &Task,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let row_key = RowKey::Group(key.clone());
        let folded = self.is_group_folded(&row_key);
        let (name, icon) = match key {
            GroupKey::State(state) => (state_word(*state), Some(state_icon(*state))),
            GroupKey::Computer(id) => {
                let computer = self.overview.computers.get(id);
                (computer.map(|c| c.name.clone()).unwrap_or_default(), None)
            }
            GroupKey::Agent(_) => (first.agent_name.clone(), None),
        };
        let tasks = t!("overview-tasks", count = count);
        let id = format!("overview-{}", row_key.kept_name().unwrap_or_default());
        let id = id.replace(' ', "-");
        let press = row_key.clone();
        let p = Palette::current();
        row_frame(&id, selected, true)
            .cursor_pointer()
            .semantics(
                Semantics::new(Role::TreeItem)
                    .name(format!("{name}, {tasks}"))
                    .test_id(id.clone())
                    .selected(selected)
                    .expanded(!folded)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .child(crate::icon_images::icon(if folded {
                "general/chevronRight"
            } else {
                "general/chevronDown"
            }))
            .children(icon.map(crate::icon_images::icon))
            .child(
                div()
                    .flex_none()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(div().text_color(c(p.ui_muted)).child(tasks))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                this.selected = Some(press.clone());
                window.focus(&this.list_focus, cx);
                this.fold(&press, !folded, cx);
            }))
            .into_any_element()
    }

    /// Whether the tasks under `key` are hidden; the filter shows them all.
    pub(super) fn is_group_folded(&self, key: &RowKey) -> bool {
        self.choice.words.is_empty()
            && (key.kept_name()).is_some_and(|name| self.rows.kept.folded.contains(&name))
    }
}
