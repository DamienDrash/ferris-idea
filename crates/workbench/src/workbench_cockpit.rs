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

    /// Computes the cockpit in the background and hands it to the window; nothing while the
    /// window is hidden or while a computation runs (behaviour 24); a remote project
    /// gets a message.
    pub(super) fn compute_cockpit(&mut self, refresh: bool, cx: &mut Context<Self>) {
        if !self.cockpit.shown || self.cockpit.computing {
            return;
        }
        if self.remote_project.is_some() {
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
        // The window has no cheap count of the open questions yet (behaviour 14).
        let request = CockpitRequest {
            root: self.root.clone(),
            settings,
            refresh,
            waiting_approvals: None,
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
