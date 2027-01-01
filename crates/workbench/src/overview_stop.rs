//! Stop at a task's row (`SPEC-0393` behaviour 10): the button ends this one agent and what it
//! started, with a window of its project or without; pressed by a click, or with Tab from the
//! selected row and Space or Return.

use ferris_idea_core::agent_host;
use ferris_idea_core::overview::{ComputerId, Task, TaskKey};
use ferris_idea_i18n::t;
use gpui::{Context, SharedString, div, prelude::*, px};

use super::{COLUMNS_FROM, OverviewView, RowKey};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The width of its place, so that the columns of all rows stand under each other.
const STOP: f32 = 96.;

impl OverviewView {
    /// Whether the row of the task has the button. Claude Code in a terminal has none: its
    /// terminal belongs to the window and is stopped there.
    fn can_stop(t: &Task) -> bool {
        t.runs && t.key.project.computer == ComputerId::This
    }

    fn task(&self, key: &TaskKey) -> Option<&Task> {
        let mut all = (self.overview.projects.iter()).flat_map(|p| &p.project.tasks);
        all.find(|t| t.key == *key)
    }

    /// Whether the selected row has the button that Tab leads to.
    pub(super) fn selected_has_button(&self) -> bool {
        match &self.selected {
            Some(RowKey::Project(p)) => self.has_button(p),
            Some(RowKey::Task(t)) => self.task(t).is_some_and(Self::can_stop),
            _ => false,
        }
    }

    /// Agents that ended are not ending any more.
    pub(super) fn forget_ended(&mut self) {
        let mut stopping = std::mem::take(&mut self.stopping);
        stopping.retain(|k| self.task(k).is_some_and(Self::can_stop));
        self.stopping = stopping;
    }

    /// Ends the agent of the task. It is asked to end and killed after three seconds: that waits in
    /// the background.
    fn stop_task(&mut self, key: &TaskKey, cx: &mut Context<Self>) {
        if self.stopping.contains(key) {
            return;
        }
        self.stopping.push(key.clone());
        self.stop_said = None;
        cx.notify();
        let ended = key.clone();
        let task = cx.background_executor().spawn(async move {
            let host = agent_host::shared(&ended.project.root);
            host.stop(&ended.session)
        });
        let key = key.clone();
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                let why = match done {
                    Ok(s) if s.exited => None,
                    // It says itself which process is left.
                    Ok(_) => Some(t!("overview-stop-still-runs")),
                    Err(why) => Some(why),
                };
                if let Some(why) = why {
                    this.stopping.retain(|k| *k != key);
                    this.stop_said = Some(t!("overview-stop-failed", error = why));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The place of the button at the end of a task's row; empty when its agent has ended.
    pub(super) fn stop_place(&self, t: &Task, selected: bool, cx: &mut Context<Self>) -> gpui::Div {
        let place = div().w(px(STOP)).flex_none().flex().justify_end();
        if !Self::can_stop(t) {
            return place;
        }
        let ending = self.stopping.contains(&t.key);
        let label = if ending {
            t!("overview-stopping")
        } else {
            t!("overview-stop")
        };
        let title = t.title.clone().unwrap_or_else(|| t!("overview-no-title"));
        let id = format!(
            "overview-stop-{}-{}",
            t.key.project.root.display(),
            t.key.session
        );
        let key = t.key.clone();
        place.child(
            crate::metrics::button(SharedString::from(id.clone()), label.clone(), false)
                .when(selected, |b| {
                    b.track_focus(&self.button_focus)
                        .focus(|s| s.border_color(c(Palette::current().focus_outline())))
                })
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(format!("{label}: {}, {title}", t.agent_name))
                        .test_id(id)
                        .focused(selected && self.button_focused)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    // Not also a click on the row, which opens the task.
                    cx.stop_propagation();
                    this.stop_task(&key, cx);
                })),
        )
    }

    /// Whether the columns have room, by the width of the list as last drawn.
    pub(super) fn fit_columns(&mut self, cx: &mut Context<Self>) {
        let width = f32::from(self.scroll.bounds().size.width);
        if width > 0. {
            self.narrow = self.always_narrow || width < COLUMNS_FROM;
        }
        // The first frame and the one after a change of the width know only the old one.
        let (view, scroll) = (cx.weak_entity(), self.scroll.clone());
        cx.defer(move |cx| {
            if scroll.bounds().size.width != px(width) {
                let _ = view.update(cx, |_, cx| cx.notify());
            }
        });
    }
}
