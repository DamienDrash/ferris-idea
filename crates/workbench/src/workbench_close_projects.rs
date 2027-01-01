//! Close Project, Close All Projects and Close Other Projects (`SPEC-0094` v3 behaviours 6 to 9,
//! `SPEC-0261` v6 behaviour 19). The decisions without a window are in [`crate::close_model`].

use std::path::{Path, PathBuf};

use ferris_idea_core::AgentsWhenWindowCloses;
use ferris_idea_core::agent_host::running_time;
use ferris_idea_core::agent_keeper::AtClose;
use ferris_idea_i18n::protected;
use gpui::{App, Context, Entity};

use super::{DrawnFor, WorkbenchView};
use crate::close_model::{CloseScope, project_name, unsaved_in};
use crate::dialogs::{DrawnQuestion, Tick};
use crate::quit_model::QuitChoice;

/// What closing would close and lose: the project roots (current last), their unsaved files named
/// as the question names them, and their running work.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClosePlan {
    pub projects: Vec<PathBuf>,
    pub unsaved: Vec<String>,
    /// Ends with the windows.
    pub running: Vec<String>,
    /// Agents at work, which can go on without them (`SPEC-0393` behaviour 5).
    pub agents: Vec<String>,
}

impl WorkbenchView {
    /// The open project windows' workbenches with their roots, oldest first.
    fn open_benches(cx: &App) -> Vec<(PathBuf, Entity<WorkbenchView>)> {
        Self::read_benches(None, cx, |b, _| b.root.clone())
    }

    /// `read` of every open workbench, oldest first. `me` is the workbench being updated: it is
    /// read directly, never through its entity, which gpui refuses while the update runs (the
    /// crash of 2026-11-14 when the project popup opened).
    pub(super) fn read_benches<T>(
        me: Option<(gpui::EntityId, &WorkbenchView)>,
        cx: &App,
        read: impl Fn(&WorkbenchView, &App) -> T,
    ) -> Vec<(T, Entity<WorkbenchView>)> {
        crate::project_windows::workbenches(cx)
            .into_iter()
            .map(|b| {
                let value = match me {
                    Some((id, me)) if id == b.entity_id() => read(me, cx),
                    _ => read(b.read(cx), cx),
                };
                (value, b)
            })
            .collect()
    }

    /// What `scope` would close when used in the window of `current` (behaviours 6 to 8).
    pub fn close_plan(scope: CloseScope, current: &Path, cx: &App) -> ClosePlan {
        Self::close_plan_with(scope, current, None, cx)
    }

    /// [`Self::close_plan`] from inside the update of workbench `me`.
    fn close_plan_with(
        scope: CloseScope,
        current: &Path,
        me: Option<(gpui::EntityId, &WorkbenchView)>,
        cx: &App,
    ) -> ClosePlan {
        let benches = Self::read_benches(me, cx, |b, cx| {
            let work = (b.work_of_the_window(cx), b.agents_at_work());
            (b.root.clone(), b.unsaved_held(cx), work)
        });
        let open: Vec<PathBuf> = benches.iter().map(|((r, _, _), _)| r.clone()).collect();
        let projects = scope.targets(&open, current);
        let mut held = Vec::new();
        let mut running = Vec::new();
        let mut agents = Vec::new();
        for ((root, unsaved, (work, at_work)), _) in benches {
            if projects.contains(&root) {
                held.push(unsaved);
                running.extend(work);
                agents.extend(at_work);
            }
        }
        let unsaved = Self::closing_loses(held, &projects, &open);
        ClosePlan {
            projects,
            unsaved,
            running,
            agents,
        }
    }

    /// The unsaved files closing `projects` would lose, each named once: those in their folders and
    /// those `held` by their windows' editors, wherever they lie (behaviour 7).
    fn closing_loses(
        held: Vec<(Vec<PathBuf>, Vec<String>)>,
        projects: &[PathBuf],
        open: &[PathBuf],
    ) -> Vec<String> {
        let mut files = unsaved_in(&Self::modified_documents(), projects);
        let mut elsewhere = Vec::new();
        for (here, names) in held {
            files.extend(here);
            elsewhere.extend(names);
        }
        let mut names = crate::quit_model::left_after_save(&files, &[], open);
        names.extend(elsewhere);
        names
    }

    /// The files the registry of open documents marks as modified.
    pub(super) fn modified_documents() -> Vec<PathBuf> {
        ferris_idea_editor::documents::DocumentRegistry::global()
            .list()
            .into_iter()
            .filter(|d| d.modified)
            .map(|d| d.path)
            .collect()
    }

    /// What `scope` (`this`, `all`, `others`) would close seen from the project window of
    /// `workspace`, for the MCP tool `close_project` (behaviour 10).
    pub fn close_plan_in(workspace: &Path, scope: &str, cx: &App) -> Result<ClosePlan, String> {
        let scope = CloseScope::of_name(scope).ok_or(format!("unknown scope `{scope}`"))?; // not-shown: for the MCP tool
        let wanted = workspace.canonicalize().unwrap_or(workspace.to_path_buf());
        let root = Self::open_benches(cx)
            .into_iter()
            .map(|(r, _)| r)
            .find(|r| r.canonicalize().unwrap_or(r.clone()) == wanted)
            .ok_or("no project window is open for this workspace")?; // not-shown: for the MCP tool
        Ok(Self::close_plan(scope, &root, cx))
    }

    /// `CloseProject`, `CloseAllProjects`, `CloseOtherProjects` used in this window: closes at
    /// once when nothing is pending, else asks in this window (behaviour 7). False when the
    /// action is not offered now (behaviour 6).
    pub(super) fn close_projects(&mut self, scope: CloseScope, cx: &mut Context<Self>) -> bool {
        let root = self.root.clone();
        let plan = Self::close_plan_with(scope, &root, Some((cx.entity_id(), self)), cx);
        if plan.projects.is_empty() {
            return false;
        }
        let names: Vec<String> = plan.projects.iter().map(|p| project_name(p)).collect();
        match crate::close_model::question(&names, &plan.unsaved, &plan.running) {
            None => {
                // After this action: the windows are not closed from inside this one's update.
                let me = cx.entity();
                cx.defer(move |cx| {
                    me.update(cx, |b, cx| b.ask_about_agents(plan.projects, vec![], cx))
                });
            }
            Some(q) => {
                let choices = q.answers.iter().map(|(_, c)| *c).collect();
                let me = Some((cx.entity_id(), &*self));
                let asked = Self::read_benches(me, cx, |b, cx| {
                    let closes = plan.projects.contains(&b.root);
                    closes.then(|| b.remote_unsaved_paths(cx))
                })
                .into_iter()
                .flat_map(|(paths, _)| paths.unwrap_or_default())
                .collect();
                self.drawn_question = Some((
                    crate::dialogs::DrawnQuestion::quit(&q),
                    DrawnFor::Close(plan.projects, choices, asked),
                ));
                cx.notify();
            }
        }
        true
    }

    /// The window's close button (`SPEC-0094` v4 behaviour 11): Close Project, so the window goes
    /// through [`Self::close_now`] or stays after Cancel. Returns whether the platform may close
    /// the window itself: only when it is no registered project window.
    pub fn close_button(&mut self, cx: &mut Context<Self>) -> bool {
        !self.close_projects(CloseScope::of_close_button(), cx)
    }

    /// An answer to the question of [`Self::close_projects`].
    pub(super) fn answer_close(
        &mut self,
        projects: Vec<PathBuf>,
        choice: Option<QuitChoice>,
        asked: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let Some(choice) = choice else {
            return;
        };
        let me = cx.entity();
        // The save step updates the workbenches that close, this one too, so it runs after this
        // update.
        cx.defer(move |cx| match Self::prepare_close(&projects, choice, cx) {
            Ok(()) => {
                let not_saved = if choice == QuitChoice::Discard {
                    asked
                } else {
                    Vec::new()
                };
                me.update(cx, |b, cx| b.ask_about_agents(projects, not_saved, cx));
            }
            Err(why) => me.update(cx, |b, cx| {
                b.drawn_question = Some((
                    crate::dialogs::DrawnQuestion::notice(
                        String::from(ferris_idea_i18n::protected!("f3-nothing-closed")),
                        why,
                    ),
                    DrawnFor::Notice,
                ));
                cx.notify();
            }),
        });
    }

    /// The last step before `projects` close (`SPEC-0393` behaviours 5 and 6): asks in this window
    /// what becomes of the agents at work there. Agents that only wait for their next message are
    /// kept without a question. Until the answer nothing closes and no document of `not_saved` is
    /// given up.
    pub(super) fn ask_about_agents(
        &mut self,
        projects: Vec<PathBuf>,
        not_saved: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let me = Some((cx.entity_id(), &*self));
        let mut at_work = Vec::new();
        let mut names = Vec::new();
        for ((root, agents), _) in
            Self::read_benches(me, cx, |b, _| (b.root.clone(), b.agents_at_work()))
        {
            if projects.contains(&root) && !agents.is_empty() {
                names.push(project_name(&root));
                at_work.extend(agents);
            }
        }
        let decided = crate::appearance::ide_settings(cx)
            .system
            .agents_when_window_closes;
        if let Some(agents) = crate::close_model::agents_from_now_on(decided)
            && !at_work.is_empty()
        {
            cx.defer(move |cx| Self::close_decided(&projects, agents, &not_saved, cx));
            return;
        }
        match crate::close_model::agents_question(&names, &at_work) {
            None => cx.defer(move |cx| {
                Self::close_decided(&projects, AtClose::KeepWaiting, &not_saved, cx)
            }),
            Some(q) => {
                let q = Self::offering_a_cap(q, cx);
                self.drawn_question = Some((q, DrawnFor::CloseAgents(projects, not_saved)));
                cx.notify();
            }
        }
    }

    /// The agent host's configuration beside the settings file.
    fn host_file(cx: &App) -> Option<PathBuf> {
        let settings = crate::appearance::ide_settings_file(cx)?;
        Some(settings.with_file_name(ferris_idea_core::agent_host::HOST_FILE))
    }

    /// `q` with four hours of running time offered, until the person kept agents once or has a cap
    /// (`SPEC-0393` behaviour 22, open point 2). Offered only: nothing sets it but their tick.
    pub(super) fn offering_a_cap(q: DrawnQuestion, cx: &App) -> DrawnQuestion {
        let asked = crate::appearance::ide_settings(cx)
            .system
            .agents_time_cap_offered;
        match Self::host_file(cx) {
            Some(file) if !asked && running_time::cap(&file) == Ok(None) => {
                q.offering(Tick::FourHours)
            }
            _ => q,
        }
    }

    /// Sets the cap offered in `q` for agents of `projects` if it was ticked, and notes that it was
    /// offered. False, with a notice, when a cap the person wants cannot be set: nothing closes then.
    pub(super) fn capped_as_answered(
        &mut self,
        q: &DrawnQuestion,
        projects: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(wanted) = q.ticked(Tick::FourHours) else {
            return true;
        };
        if wanted {
            let set = Self::host_file(cx)
                .ok_or_else(|| String::from(protected!("close-agents-no-folder")))
                .and_then(|f| running_time::set_cap(&f, &projects, running_time::OFFERED));
            if let Err(why) = set {
                let title = String::from(protected!("close-agents-no-limit"));
                self.drawn_question = Some((DrawnQuestion::notice(title, why), DrawnFor::Notice));
                cx.notify();
                return false;
            }
        }
        let mut s = crate::appearance::ide_settings(cx);
        s.system.agents_time_cap_offered = true;
        if let Err(e) = crate::appearance::set_ide_settings(s, cx) {
            // It is offered again the next time.
            eprintln!("error: that the time limit was offered was not kept: {e}");
        }
        true
    }

    /// Keeps the person's answer for every later time: their setting, which only they change.
    pub(super) fn close_like_this_from_now_on(&mut self, agents: AtClose, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.system.agents_when_window_closes = match agents {
            AtClose::Keep => AgentsWhenWindowCloses::Keep,
            _ => AgentsWhenWindowCloses::Stop,
        };
        if let Err(e) = crate::appearance::set_ide_settings(s, cx) {
            // It asks again the next time.
            eprintln!("error: the answer was not kept for later: {e}");
        }
    }

    /// Closes `projects` after every question is answered.
    pub(super) fn close_decided(
        projects: &[PathBuf],
        agents: AtClose,
        not_saved: &[PathBuf],
        cx: &mut App,
    ) {
        Self::discard_asked(QuitChoice::Discard, not_saved, cx);
        Self::close_now(projects, agents, cx);
    }

    /// Removes the recovery copies of the documents `asked` after a person answered not to save them
    /// (`SPEC-0317` v30 detail 37); nothing for another answer. Agents and the command line do not
    /// come here: what they discard stays on offer.
    pub(super) fn discard_asked(choice: QuitChoice, asked: &[PathBuf], cx: &mut App) {
        if choice != QuitChoice::Discard || asked.is_empty() {
            return;
        }
        for bench in crate::project_windows::workbenches(cx) {
            bench.update(cx, |b, _| b.remote_discard_asked(asked));
        }
    }

    /// The step before the `projects` close, as [`Self::prepare_quit`] for quitting: `Ok` closes
    /// them, `Err` names what keeps them open (behaviour 7).
    pub fn prepare_close(
        projects: &[PathBuf],
        choice: QuitChoice,
        cx: &mut App,
    ) -> Result<(), String> {
        let benches: Vec<_> = Self::open_benches(cx)
            .into_iter()
            .filter(|(r, _)| projects.contains(r))
            .collect();
        let pending = |cx: &App| {
            let open: Vec<PathBuf> = Self::open_benches(cx).into_iter().map(|(r, _)| r).collect();
            let held = benches.iter().map(|(_, b)| b.read(cx).unsaved_held(cx));
            Self::closing_loses(held.collect(), projects, &open)
        };
        match choice {
            QuitChoice::Discard => Ok(()),
            QuitChoice::IfNothingPending | QuitChoice::StopAgents => {
                let mut left = pending(cx);
                for (_, b) in &benches {
                    let b = b.read(cx);
                    left.extend(match choice {
                        QuitChoice::StopAgents => b.work_of_the_window(cx),
                        _ => b.running_work(cx),
                    });
                }
                if left.is_empty() {
                    Ok(())
                } else {
                    Err(String::from(ferris_idea_i18n::protected!(
                        "f3-pending",
                        what = left.join(", ")
                    )))
                }
            }
            QuitChoice::SaveAll => {
                for (_, b) in &benches {
                    b.update(cx, |b, cx| b.save_all_editors(cx));
                }
                let left = pending(cx);
                if left.is_empty() {
                    Ok(())
                } else {
                    Err(String::from(ferris_idea_i18n::protected!(
                        "f3-not-saved",
                        what = left.join(", ")
                    )))
                }
            }
        }
    }

    /// Closes the windows of `projects` in that order (the current one last, behaviour 8): stops
    /// their runs and debug sessions, notes them closed and removes the windows. When no project
    /// window is left the app shows its Welcome window (behaviour 9, `SPEC-0355`). `agents`: what
    /// becomes of the agents hosted there.
    pub fn close_now(projects: &[PathBuf], agents: AtClose, cx: &mut App) {
        let benches = Self::open_benches(cx);
        let mut windows = Vec::new();
        for root in projects {
            if let Some((_, bench)) = benches.iter().find(|(r, _)| r == root) {
                bench.update(cx, |b, cx| b.stop_everything(cx));
            }
            windows.extend(crate::project_windows::unregister_window(root, agents, cx));
        }
        crate::project_windows::welcome_before_the_last_goes(&windows, cx);
        for window in windows {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    }

    /// Stops the runs, tests and debug session of this window (behaviour 7).
    fn stop_everything(&mut self, cx: &mut Context<Self>) {
        self.debug_command(crate::debug_model::Command::Stop, cx);
        if let Some(v) = &self.run_view {
            v.update(cx, |v, cx| {
                v.stop_all();
                cx.notify();
            });
        }
    }
}
