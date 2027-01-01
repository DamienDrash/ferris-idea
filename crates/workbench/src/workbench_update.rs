//! Update Project (`SPEC-0144`), here and in a project on another computer: fetch first, then look at
//! changes and at text that is not saved, and only then join the upstream (v7 behaviour 11).

use ferris_idea_core::UpdateMethod;
use ferris_idea_i18n::t;
use ferris_idea_vcs::{
    Act, GitError, HERE, PullOutcome, REMOTE_TIMEOUT, Repo, ResetMode, SwitchTo, Update,
};
use gpui::{AppContext as _, Context, Window};
use serde_json::json;

use super::WorkbenchView;
use super::remote_git::typed;
use crate::vault_git::VaultTarget;
use crate::vcs_ops_model::{pull_report, reset_report};

/// What the question of a held update puts the changes aside for: the upstream is fetched already.
fn onto_upstream(how: Update, upstream: &str) -> SwitchTo {
    let rev = upstream.to_owned();
    match how {
        Update::Merge => SwitchTo::Here {
            act: Act::Merge,
            rev,
        },
        Update::Rebase => SwitchTo::Rebase {
            branch: HERE.into(),
            onto: rev,
        },
        Update::Reset => SwitchTo::Here {
            act: Act::Reset(ResetMode::Hard),
            rev,
        },
    }
}

impl WorkbenchView {
    /// Fetches and merges or rebases the current branch's upstream in the background.
    pub fn update_project(
        &mut self,
        method: UpdateMethod,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let how = match method {
            UpdateMethod::Merge => Update::Merge,
            UpdateMethod::Rebase => Update::Rebase,
        };
        self.update_from_upstream(how, window, cx);
    }

    /// Update Project with the reset to the upstream (`SPEC-0144` v4 behaviour 9); the choice is
    /// never remembered (IMP-0322).
    pub fn reset_to_upstream(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.update_from_upstream(Update::Reset, window, cx);
    }

    fn update_from_upstream(&mut self, how: Update, window: &mut Window, cx: &mut Context<Self>) {
        let label = crate::git_ops_model::GitOp::new(if how == Update::Reset {
            "reset-upstream"
        } else {
            "update"
        });
        self.status = Some(label.running());
        cx.notify();
        let handle = window.window_handle();
        if self.files_elsewhere() {
            let Some(host) = self.remote_git_call() else {
                return;
            };
            // The host looks itself, after the fetch, at what its sessions have not saved.
            let unsaved: Vec<String> = self.unsaved_text(cx).into_keys().collect();
            let (method, params) = match how {
                Update::Reset => ("git.reset_upstream", json!({ "unsaved": unsaved })),
                _ => (
                    "git.pull",
                    json!({ "rebase": how == Update::Rebase, "unsaved": unsaved }),
                ),
            };
            let asked = cx.background_executor();
            let task = asked.spawn(async move { typed(host(method, params)) });
            cx.spawn(async move |this, cx| {
                let done = task.await;
                let _ = cx.update_window(handle, |_, window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        // A credential the host lacks is the host's to set up.
                        let host = this.remote_host_label();
                        let theirs = t!("git-why-credentials-host", host = host);
                        let note = |text: String| text.replace(&t!("git-why-credentials"), &theirs);
                        this.updated(how, done, note, window, cx);
                    });
                });
            })
            .detach();
            return;
        }
        let root = self.root.clone();
        cx.spawn(async move |this, cx| {
            // A fitting vault entry is offered first (`SPEC-0353` v6 behaviour 12e).
            let (target, name) = (VaultTarget::Upstream, label);
            let (lease, note) = crate::vault_git::lease(root.clone(), target, name, cx).await;
            let (folder, auth) = (root.clone(), lease.as_ref().map(|l| l.auth.clone()));
            let fetched = cx.background_executor().spawn(async move {
                let mut repo = Repo::discover(&folder)?;
                if let Some(auth) = auth {
                    repo = repo.with_network_auth(auth);
                }
                repo.update_fetch(REMOTE_TIMEOUT)
            });
            let fetched: Result<PullOutcome, GitError> = fetched.await;
            // What was typed during the fetch counts too.
            let unsaved = this.update(cx, |this, cx| this.unsaved_text(cx).into_keys().collect());
            let Ok(unsaved): Result<Vec<String>, _> = unsaved else {
                return;
            };
            let join = cx.background_executor().spawn(async move {
                let fetched = fetched?;
                Repo::discover(&root)?.update_from(fetched, how, false, &unsaved)
            });
            let done = join.await;
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let note = |text| crate::vault_git::with_note(text, lease.as_ref(), note);
                    this.updated(how, done, note, window, cx);
                });
            });
        })
        .detach();
    }

    /// Says what an update did, or asks when changes kept it from starting; what came in opens in the
    /// Update Info popup (`SPEC-0144` v4 behaviour 8).
    fn updated(
        &mut self,
        how: Update,
        done: Result<PullOutcome, GitError>,
        note: impl FnOnce(String) -> String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &done {
            Ok(p) if !p.held.is_empty() => {
                let (to, branch) = (onto_upstream(how, &p.upstream), p.branch.clone());
                self.held_back(to, branch, p.held.clone(), window, cx);
            }
            _ => {
                self.status = Some(note(match how {
                    Update::Reset => reset_report(&done),
                    _ => pull_report(&done),
                }));
                let info = done.ok().and_then(|p| p.info);
                if let Some(info) = info.filter(|i| !i.commits.is_empty() || !i.files.is_empty()) {
                    self.git_ui.last_update_info = Some(info.clone());
                    self.git_ui.update_info_next = Some(info);
                }
            }
        }
        if self.files_elsewhere() {
            if let Some(r) = self.remote_project.as_mut() {
                r.host.branch_asked = false;
            }
            self.remote_git_moved(cx);
        } else {
            self.close_merge_next = self.merge.is_some();
            self.refresh_branch();
            self.reload_git_log(cx);
            for editor in self.editors.values() {
                editor.update(cx, |e, cx| e.check_disk(cx));
            }
        }
        cx.notify();
    }
}
