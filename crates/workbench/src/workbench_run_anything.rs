//! Run Anything (`SPEC-0087` v12 behaviour 20): Control tapped twice, or `RunAnything` from Find
//! Action, opens a popup that runs a typed command line, a run configuration or a command run
//! before, in the Run tool window.

use gpui::{AppContext as _, Context, Window};

use super::WorkbenchView;
use crate::run_anything_model::{RunRow, remember};

/// The status text when a typed command line cannot be split (behaviour 20).
pub fn unsplittable(reason: &str) -> String {
    format!("Run Anything: {reason}")
}

/// The status text for a typed command in a remote project (behaviour 20).
pub const REMOTE_COMMAND: &str =
    "Run Anything runs typed commands on this machine only; in a remote project use the Terminal";

/// The temporary configuration that runs the typed `line` as given: split as a shell would,
/// nothing expanded, in the project folder, several at once allowed (behaviour 20).
pub fn command_config(line: &str) -> Result<ferris_idea_core::RunConfig, String> {
    let command = ferris_idea_core::split_command_line(line)?;
    if command.is_empty() {
        return Err("the command is empty".into());
    }
    Ok(ferris_idea_core::RunConfig {
        name: line.to_owned(),
        command,
        cwd: None,
        env: Default::default(),
        kind: ferris_idea_core::RunKind::Run,
        report: None,
        report_file: None,
        before: Vec::new(),
        timeout: None,
        url: None,
        verbatim: true,
        http: None,
        folder: None,
        allow_multiple: true,
        before_launch: Vec::new(),
    })
}

impl WorkbenchView {
    /// Whether the keymap in use gives `RunAnything` the double Control gesture (behaviour 20).
    pub(super) fn run_anything_on_double_control(&self) -> bool {
        crate::keymaps::current()
            .shortcuts("RunAnything")
            .iter()
            .any(|s| matches!(s, ferris_idea_ui::keymap::Shortcut::Gesture { .. }))
    }

    /// Opens Run Anything over the run configurations and the commands run before.
    pub fn open_run_anything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reload_run_configs();
        let configs = self
            .run_configs
            .configs
            .iter()
            .map(|c| c.name.clone())
            .collect();
        let recent = self.run_anything_recent.clone();
        let view = cx.new(|cx| crate::GotoView::run_anything(configs, recent, cx));
        self.show_goto(view, window, cx);
    }

    /// Runs what the chosen row names (behaviour 20).
    pub(super) fn run_anything_row(
        &mut self,
        row: &RunRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match row {
            RunRow::Config(name) => {
                self.run_selected = Some(name.clone());
                self.run_current_file = false;
                self.run_selected(window, cx);
            }
            RunRow::Command(line) | RunRow::Recent(line) => {
                if self.remote_project.is_some() {
                    self.status = Some(REMOTE_COMMAND.into());
                    cx.notify();
                    return;
                }
                match command_config(line) {
                    Ok(config) => {
                        remember(&mut self.run_anything_recent, line);
                        self.run_temporary_config(config, window, cx);
                    }
                    Err(e) => {
                        self.status = Some(unsplittable(&e));
                        cx.notify();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0087 v12 AK-14 (behaviour 20): a typed line becomes a temporary configuration run as
    /// given; an empty or broken line is refused with its reason.
    #[test]
    fn a_typed_line_runs_as_given() {
        let c = command_config("cargo test -p 'my crate' $HOME").expect("a command");
        assert_eq!(c.command, ["cargo", "test", "-p", "my crate", "$HOME"]);
        assert!(c.verbatim, "nothing is expanded");
        assert!(c.allow_multiple);
        assert_eq!(c.name, "cargo test -p 'my crate' $HOME");
        assert!(command_config("   ").is_err());
        let broken = command_config("echo 'open").unwrap_err();
        assert!(unsplittable(&broken).starts_with("Run Anything: "));
    }
}
