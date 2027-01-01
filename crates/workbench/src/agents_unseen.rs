//! What Ferris IDEA shows and offers for agents that run without a window (`SPEC-0393` behaviours 8
//! to 10), also while it has no window at all: the sign on its icon, the menu of its icon, and the
//! two entries of the menu bar that need no window, and the notices of [`crate::agents_notices`]. The signs at the overview's button come from the
//! same [`OverviewFeed`].

use std::cell::Cell;
use std::rc::Rc;

use ferris_idea_core::{agent_keeper, ai_notify};
use ferris_idea_i18n::{protected, t};
use gpui::{App, Entity, Global, MenuItem, Subscription, Window};

use crate::agents_notices::{Notices, NoticesThrough};
use crate::overview_feed::{self, OverviewFeed, WithoutWindow};
use crate::welcome_model::Section;
use crate::{WorkbenchView, welcome_view};

/// The keymap action of the emergency stop.
pub(crate) const STOP_ALL: &str = "FerrisIDEA.StopAllAgents";
/// The keymap action that lifts it.
pub(crate) const RESUME: &str = "FerrisIDEA.ResumeAgents";

/// Shows the overview in the window in front, or in the Welcome window.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = ferris_idea, no_json)]
pub struct ShowRunningAgents;

/// Stops every agent (`SPEC-0367` behaviour 4), with a window or without.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = ferris_idea, no_json)]
pub struct StopAllAgents;

/// Lifts the emergency stop.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = ferris_idea, no_json)]
pub struct ResumeAgents;

/// Puts a sign on the program's icon, `None` takes it away. Set by the program where the system has
/// such a sign.
pub struct IconSign(pub Rc<SetSign>);

/// Shows the text on the icon, `None` nothing.
pub type SetSign = dyn Fn(Option<&str>);

impl Global for IconSign {}

/// Set by tests of the systems whose programs do not stay without a window; counts how often the
/// Welcome window was minimised, which a test's window cannot be.
#[derive(Clone, Default)]
pub struct WithoutDock(pub Rc<Cell<usize>>);

impl Global for WithoutDock {}

/// Whether the program stays without a window and shows there that agents run (behaviour 8).
pub(crate) fn has_dock(cx: &App) -> bool {
    cfg!(target_os = "macos") && !cx.has_global::<WithoutDock>()
}

/// Leaves the Welcome window as a button of the task bar (behaviour 8).
pub(crate) fn minimise(window: &Window, cx: &App) {
    match cx.try_global::<WithoutDock>() {
        Some(tested) => tested.0.set(tested.0.get() + 1),
        None => window.minimize_window(),
    }
}

/// The title of the Welcome window while agents run without a window: where the program has no Dock,
/// the button of the task bar shows it, also while the window is minimised (behaviour 8).
pub(crate) fn window_title(agents: WithoutWindow, cx: &App) -> Option<String> {
    (agents.agents > 0 && !has_dock(cx)).then(|| t!("agents-window-title", count = agents.agents))
}

/// Keeps the overview read while no window holds it.
struct Following {
    _feed: Entity<OverviewFeed>,
    _follow: Subscription,
}

impl Global for Following {}

/// What stands on the icon (behaviour 8): "!" while an agent without a window waits for the person,
/// else how many run.
pub fn on_icon(agents: WithoutWindow) -> Option<String> {
    match agents {
        WithoutWindow { waiting: 1.., .. } => Some("!".into()),
        WithoutWindow { agents: 0, .. } => None,
        WithoutWindow { agents, .. } => Some(agents.to_string()),
    }
}

/// From now on the icon follows the agents without a window, and the entries that need no window
/// work.
pub fn install(cx: &mut App) {
    let feed = overview_feed::shared(cx);
    let mut shown = None;
    let mut notices = Notices::default();
    let follow = cx.observe(&feed, move |feed, cx| {
        let now = on_icon(feed.read(cx).without_window());
        if now != shown {
            if let Some(sign) = cx.try_global::<IconSign>() {
                (sign.0)(now.as_deref());
            }
            shown = now;
        }
        if feed.read(cx).read_once() {
            let notifier = match cx.try_global::<NoticesThrough>() {
                Some(tested) => tested.0.clone(),
                None => ai_notify::system(),
            };
            let set = crate::appearance::ide_settings(cx).ai.sessions;
            let settings = ai_notify::Settings {
                needs_me: set.notify_needs_me,
                turn_end: set.notify_turn_end,
            };
            notices.update(feed.read(cx).overview(), settings, notifier.as_ref());
        }
        // A minimised window is not drawn again by itself.
        if let Some(welcome) = welcome_view::welcome_window(cx) {
            let _ = welcome.update(cx, |w, window, cx| w.follow_title(window, cx));
        }
    });
    cx.set_global(Following {
        _feed: feed,
        _follow: follow,
    });
    cx.on_action(|_: &ShowRunningAgents, cx| cx.defer(show));
    cx.on_action(|_: &StopAllAgents, cx| cx.defer(|cx| set_stop(true, cx)));
    cx.on_action(|_: &ResumeAgents, cx| cx.defer(|cx| set_stop(false, cx)));
}

/// The menu bar's entry of action `id` when it works without a window.
pub(crate) fn menu_items(id: &str) -> Option<Vec<MenuItem>> {
    match id {
        STOP_ALL => Some(vec![
            MenuItem::action(t!("agents-show-running"), ShowRunningAgents),
            MenuItem::action(stop_label(true), StopAllAgents),
        ]),
        RESUME => Some(vec![MenuItem::action(stop_label(false), ResumeAgents)]),
        _ => None,
    }
}

/// The name of the entry and of the button that stops all agents, or resumes them.
pub(crate) fn stop_label(stop: bool) -> String {
    if stop {
        protected!("overview-ask-stop-all").into()
    } else {
        protected!("overview-ask-resume").into()
    }
}

/// The menu of the program's icon.
pub fn icon_menu() -> Vec<MenuItem> {
    menu_items(STOP_ALL).unwrap_or_default()
}

/// A click on the icon while no window is open: the Welcome window, with the overview when agents
/// run.
pub fn reopened(cx: &mut App) {
    cx.defer(|cx| {
        if agent_keeper::kept().is_empty() {
            welcome_view::show(cx);
        } else {
            show(cx);
        }
    });
}

/// The overview in the window in front, else in the Welcome window, which opens for it.
fn show(cx: &mut App) {
    cx.activate(true);
    if let Some((bench, Some(window))) = WorkbenchView::front_workbench(cx) {
        let _ = window.update(cx, |_, window, cx| {
            window.activate_window();
            bench.update(cx, |b, cx| b.show_overview(window, cx));
        });
        return;
    }
    welcome_view::show(cx);
    if let Some(welcome) = welcome_view::welcome_window(cx) {
        let _ = welcome.update(cx, |w, window, cx| {
            w.go_to_section(Section::Overview, window, cx)
        });
    }
}

/// Sets or lifts the emergency stop and says so where the person looks; without a window only what
/// went wrong opens one.
fn set_stop(stop: bool, cx: &mut App) {
    if let Some((bench, _)) = WorkbenchView::front_workbench(cx) {
        bench.update(cx, |b, cx| b.set_agents_stop(stop, cx));
        return;
    }
    let said = change_stop(stop, cx);
    if said.is_err() {
        welcome_view::show(cx);
    }
    if let Some(welcome) = welcome_view::welcome_window(cx) {
        let (Ok(said) | Err(said)) = said;
        let _ = welcome.update(cx, |w, _, cx| w.say(said, cx));
    }
}

/// Sets (`stop`) or lifts the emergency stop in the settings folder; what is to be said of it.
/// Every host of every project follows the file and stops its agents within half a second, also one
/// without a window.
pub(crate) fn change_stop(stop: bool, cx: &App) -> Result<String, String> {
    let Some(grant) = crate::inbox_view::grant_file(cx) else {
        return Err(t!("agents-stop-no-folder"));
    };
    let now = ferris_idea_core::ai_sessions::unix_now();
    let done = if stop {
        ferris_idea_core::agent_stop::set(&grant, "window", now)
    } else {
        ferris_idea_core::agent_stop::lift(&grant, "window", now)
    };
    match (stop, done) {
        (true, Ok(())) => Ok(t!("agents-stopped-all")),
        (false, Ok(())) => Ok(t!("agents-resumed")),
        (_, Err(e)) => Err(t!("agents-stop-failed", error = e)),
    }
}

/// Whether an agent without a window works or waits for the person: the program does not end
/// without a question then.
pub(crate) fn at_work() -> bool {
    agent_keeper::kept()
        .iter()
        .any(|k| k.working() + k.waiting() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0393 behaviour 8: one that waits is never hidden behind a number.
    #[test]
    fn the_icon_says_how_many_run_or_that_one_waits() {
        let on = |agents, waiting| on_icon(WithoutWindow { agents, waiting });
        assert_eq!(on(0, 0), None);
        assert_eq!(on(2, 0).as_deref(), Some("2"));
        assert_eq!(on(2, 1).as_deref(), Some("!"));
    }
}
