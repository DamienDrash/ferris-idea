//! The Cockpit tool window in the workbench (`SPEC-0351` v2 behaviours 21–24): showing and
//! hiding it, computing the tiles in the background with the registered source and saving the
//! choice of Customize beside the grant file.
//!
//! The model is [`crate::cockpit_model`]; the view is [`crate::cockpit_view`].

use std::path::PathBuf;

use ferris_idea_core::cockpit_settings::{self, CockpitSettings};
use gpui::{AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::cockpit_model::{CockpitRequest, compute};
use crate::cockpit_view::{CockpitEvent, CockpitToolView};

/// The state of the Cockpit tool window in the workbench.
#[derive(Default)]
pub(super) struct CockpitState {
    /// The window's view, made when it is first shown.
    pub(super) tool: Option<Entity<CockpitToolView>>,
    /// Whether the window is shown.
    pub(super) shown: bool,
    _events: Option<gpui::Subscription>,
    /// A computation runs.
    computing: bool,
    /// The settings folder used instead of the user's (checks).
    settings: Option<PathBuf>,
}

impl WorkbenchView {
    /// The view of the Cockpit tool window, once it was shown.
    pub fn cockpit_tool(&self) -> Option<Entity<CockpitToolView>> {
        self.cockpit.tool.clone()
    }

    /// Reads and writes the cockpit choice in `dir` instead of the user's settings folder.
    pub fn use_cockpit_settings(&mut self, dir: PathBuf) {
        self.cockpit.settings = Some(dir);
    }

    fn cockpit_settings_dir(&self) -> Option<PathBuf> {
        self.cockpit
            .settings
            .clone()
            .or_else(ferris_idea_core::user_config_dir)
    }

    fn cockpit_file(&self) -> Option<PathBuf> {
        let dir = self.cockpit_settings_dir()?;
        Some(cockpit_settings::cockpit_file(
            &dir.join(ferris_idea_core::GRANT_FILE),
        ))
    }

    /// Shows or hides the Cockpit window (`FerrisIDEA.Cockpit`, behaviour 21).
    pub(super) fn toggle_cockpit_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cockpit.shown {
            self.cockpit.shown = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let tool = match self.cockpit.tool.clone() {
            Some(tool) => tool,
            None => {
                let saved = self
                    .cockpit_file()
                    .map(|f| cockpit_settings::load(&f, &self.root).0)
                    .unwrap_or_default();
                let tool = cx.new(|cx| CockpitToolView::new(saved, cx));
                self.cockpit._events = Some(cx.subscribe(
                    &tool,
                    |this, _, event: &CockpitEvent, cx| match event {
                        CockpitEvent::Refresh(refresh) => this.compute_cockpit(*refresh, cx),
                        CockpitEvent::Save(settings) => this.save_cockpit(settings, cx),
                        CockpitEvent::Portfolio => this.compute_portfolio(cx),
                        CockpitEvent::AddThisProject => {
                            let root = this.root.clone();
                            this.change_portfolio(|list| list.push(root), cx);
                        }
                        CockpitEvent::RemoveProject(project) => {
                            let project = project.clone();
                            this.change_portfolio(|list| list.retain(|p| p != &project), cx);
                        }
                        CockpitEvent::Register => this.compute_register(cx),
                    },
                ));
                self.cockpit.tool = Some(tool.clone());
                tool
            }
        };
        self.cockpit.shown = true;
        self.compute_cockpit(false, cx);
        window.focus(&tool.read(cx).focus());
        cx.notify();
    }

    /// Saves the choice of Customize, then computes again (behaviour 17).
    fn save_cockpit(&mut self, settings: &CockpitSettings, cx: &mut Context<Self>) {
        let Some(file) = self.cockpit_file() else {
            return;
        };
        // The choice is kept beside the grant file, never inside the workspace (ADR-0031).
        if let Err(why) = cockpit_settings::save(&file, &self.root, settings) {
            if let Some(tool) = self.cockpit.tool.clone() {
                let answer = serde_json::json!({"tiles": [], "hints": [], "error": why});
                tool.update(cx, |v, cx| v.set_answer(&answer, cx));
            }
            return;
        }
        self.compute_cockpit(false, cx);
    }

    /// Changes the portfolio and saves it at once, then computes its rows (v6 behaviour 39).
    fn change_portfolio(&mut self, change: impl FnOnce(&mut Vec<PathBuf>), cx: &mut Context<Self>) {
        let Some(file) = self.cockpit_file() else {
            return;
        };
        let mut list = cockpit_settings::load_portfolio(&file);
        change(&mut list);
        let mut kept: Vec<PathBuf> = Vec::new();
        for p in list {
            if !kept.contains(&p) {
                kept.push(p);
            }
        }
        if let Err(why) = cockpit_settings::save_portfolio(&file, &kept) {
            if let Some(tool) = self.cockpit.tool.clone() {
                tool.update(cx, |v, cx| v.set_portfolio_info(why, cx));
            }
            return;
        }
        self.compute_portfolio(cx);
    }

    /// Computes the portfolio's rows one after another in the background, each shown as it comes
    /// and all as of the same time (v6 behaviours 38, 42).
    /// Computes the agent register of this project in the background (`SPEC-0374` v2 behaviour
    /// 10): the session history beside the grant file and the project's change sets.
    fn compute_register(&mut self, cx: &mut Context<Self>) {
        let Some(tool) = self.cockpit.tool.clone() else {
            return;
        };
        let query = ferris_idea_vcs::agent_register::Query {
            root: self.root.clone(),
            history: self.cockpit_settings_dir().map(|d| {
                ferris_idea_core::session_history::history_dir(
                    &d.join(ferris_idea_core::GRANT_FILE),
                )
            }),
            as_of: ferris_idea_core::session_history::now_ms() / 1000,
            days: 30,
            agent: None,
        };
        cx.spawn(async move |_, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { ferris_idea_vcs::agent_register::register(&query) })
                .await;
            let _ = tool.update(cx, |v, cx| v.set_register(answer, cx));
        })
        .detach();
    }

    fn compute_portfolio(&mut self, cx: &mut Context<Self>) {
        let (Some(tool), Some(settings), Some(file)) = (
            self.cockpit.tool.clone(),
            self.cockpit_settings_dir(),
            self.cockpit_file(),
        ) else {
            return;
        };
        let projects = cockpit_settings::load_portfolio(&file);
        let generation = tool.update(cx, |v, cx| v.set_portfolio_projects(projects.clone(), cx));
        let as_of = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        cx.spawn(async move |_, cx| {
            for (i, root) in projects.into_iter().enumerate() {
                let request = CockpitRequest {
                    root,
                    settings: settings.clone(),
                    refresh: false,
                    portfolio_as_of: Some(as_of),
                };
                let row = cx
                    .background_executor()
                    .spawn(async move { compute(&request) })
                    .await;
                if tool
                    .update(cx, |v, cx| v.set_portfolio_row(generation, i, row, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// Computes the cockpit in the background and hands it to the window; nothing while the
    /// window is hidden or while a computation runs (behaviour 24); a project whose files are on
    /// another machine gets a message (a `local://` window's are this machine's, `SPEC-0317`
    /// v15.2 detail 5).
    pub(super) fn compute_cockpit(&mut self, refresh: bool, cx: &mut Context<Self>) {
        if !self.cockpit.shown || self.cockpit.computing {
            return;
        }
        if self.files_elsewhere() {
            if let Some(tool) = self.cockpit.tool.clone() {
                let answer = serde_json::json!({"tiles": [], "hints": [],
                    "error": "the cockpit is computed for projects on this machine only"});
                tool.update(cx, |v, cx| v.set_answer(&answer, cx));
            }
            return;
        }
        let Some(settings) = self.cockpit_settings_dir() else {
            return;
        };
        self.cockpit.computing = true;
        // Waiting approvals come from the session registry the source reads (v4 behaviour 26).
        let request = CockpitRequest {
            root: self.root.clone(),
            settings,
            refresh,
            portfolio_as_of: None,
        };
        let task = cx
            .background_executor()
            .spawn(async move { compute(&request) });
        cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.cockpit.computing = false;
                if let Some(tool) = this.cockpit.tool.clone() {
                    tool.update(cx, |v, cx| v.set_answer(&answer, cx));
                }
            });
        })
        .detach();
    }
}
