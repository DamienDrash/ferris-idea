//! Runs, terminals and debugging of the person at the computer while the project is shared from
//! its window (`SPEC-0323` v29 behaviour 111): what they start then runs through the window's own
//! backend, so that the room knows it and the rules for the members hold. The window plans it as it
//! always does; only who starts it differs. What ran before stays the window's alone.

use std::path::Path;

use ferris_idea_remote::RunTarget;
use gpui::{Context, Window};

use super::{RunStart, WorkbenchView};
use crate::debug_model::{Kind, Launch};
use crate::debug_remote::{RemoteLaunch, host_attach, host_attach_refusal};

/// `command` as `sh -c` runs it from any folder with the environment of the launch: the backend
/// builds in the project folder and knows neither.
fn build_in(cwd: &Path, env: &std::collections::BTreeMap<String, String>, command: &str) -> String {
    let quoted = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let mut line = format!("cd {} && ", quoted(&cwd.to_string_lossy()));
    for (key, value) in env {
        line.push_str(&format!("export {key}={} && ", quoted(value)));
    }
    line + command
}

impl WorkbenchView {
    /// Whether what the person starts now belongs to the room of this window's shared project.
    pub(super) fn starts_in_room(&self) -> bool {
        self.shares_locally() && self.remote_access_state().is_some_and(|a| a.shared)
    }

    /// Starts configuration `name` through the backend and shows it in the Run tool window as a run
    /// of the window's own.
    pub(super) fn start_run_in_room(
        &mut self,
        name: &str,
        how: RunStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.remote_live() else {
            return;
        };
        let view = self.ensure_run_view(window, cx);
        self.show_run = true;
        let target = RunTarget::Planned {
            name: name.to_owned(),
            configs: self.run_configs.configs.clone(),
        };
        let name = name.to_owned();
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_remote::start_host_run(&live, &target) });
        cx.spawn(async move |this, cx| {
            let started = task.await;
            let _ = this.update(cx, |this, cx| {
                let mut refused = None;
                view.update(cx, |v, cx| match started {
                    Ok(run) => {
                        let title = match how {
                            RunStart::NewInstance => v.free_title(&name),
                            RunStart::InTab(title) => title,
                            RunStart::ByRule | RunStart::Replace => name.clone(),
                        };
                        v.show_run_as(&title, &name, run.handle, cx);
                    }
                    Err(e) => {
                        v.refuse(&name, &e.message, cx);
                        refused = Some(crate::run_model::cannot_start(&name, &e.message));
                    }
                });
                if let Some(why) = refused {
                    this.set_answer(crate::status_note_model::StatusAnswer::failure(why), cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Lets the backend start `launch` while the project is shared, and the window itself otherwise,
    /// also for one that was started the other way before. A page in the browser and what the backend
    /// does not attach to stay the window's alone.
    pub(super) fn debug_in_room(&self, launch: &mut Launch) {
        if !self.shares_locally() {
            return;
        }
        launch.remote = None;
        let live = self.remote_live().filter(|_| self.starts_in_room());
        let Some(live) = live.filter(|_| launch.kind != Kind::Browser) else {
            return;
        };
        let attach = launch.attach.as_ref().map(host_attach);
        if let Some(attach) = &attach {
            let runtime = launch.kind.runtime();
            if runtime.is_none_or(|r| host_attach_refusal(r, attach).is_some()) {
                return;
            }
        }
        if !launch.prepare.is_empty() {
            launch.prepare = build_in(&launch.cwd, &launch.env, &launch.prepare);
        }
        launch.remote = Some(RemoteLaunch {
            live,
            stand_in: self.root.clone(),
            root: self.root.display().to_string(),
            attach,
            target_root: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::build_in;
    use std::path::Path;

    #[cfg(unix)]
    #[test]
    fn a_build_through_the_backend_has_its_folder_and_environment() {
        let dir = std::env::temp_dir().join(format!("ferris-idea it's {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let env = [("GREETING".to_owned(), "it's $HOME".to_owned())].into();
        let line = build_in(&dir, &env, "pwd && printf %s \"$GREETING\"");
        let out = std::process::Command::new("sh")
            .args(["-c", &line])
            .output();
        std::fs::remove_dir_all(&dir).unwrap();
        let said = String::from_utf8(out.unwrap().stdout).unwrap();
        assert_eq!(said, format!("{}\nit's $HOME", Path::new(&dir).display()));
    }
}
