//! The workbench side of the Git log's commit menu and branches action bar (`SPEC-0086` v7
//! behaviours 13 and 16): copying, the Git operations behind the entries, Edit Commit Message
//! through the interactive rebase dialog, checking out and fetching from the branches pane.

use ferris_idea_i18n::t;
use ferris_idea_vcs::{Act, CommitAction, Repo, ResetMode, SwitchTo};
use gpui::{Context, Window};

use super::WorkbenchView;

impl WorkbenchView {
    /// Carries out an entry of the Git log's commit menu (`SPEC-0086` v7 behaviour 13).
    pub fn run_commit_action(
        &mut self,
        commit: String,
        action: CommitAction,
        mode: Option<ResetMode>,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let short = commit[..commit.len().min(7)].to_owned();
        // The host repository's actions run on the host (SPEC-0318 v5 behaviour 37).
        if self.files_elsewhere() && !matches!(action, CommitAction::CopyRevision) {
            self.remote_commit_action(commit, action, mode, name, window, cx);
            return;
        }
        let root = self.root.clone();
        let repo = || Repo::discover(&root);
        let here = |act: Act| SwitchTo::Here {
            act,
            rev: commit.clone(),
        };
        match action {
            CommitAction::CopyRevision => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(commit.clone()));
                self.status = Some(t!("git-copied-revision", short = short.to_string()));
            }
            CommitAction::CopyPatch => match repo().and_then(|r| r.commit_patch(&commit)) {
                Ok(patch) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(patch));
                    self.status = Some(t!("git-copied-patch", short = short.to_string()));
                }
                Err(e) => self.say_failure(t!("git-patch-failed", why = e.to_string())),
            },
            CommitAction::ShowDiff => match repo().and_then(|r| r.commit_details(&commit)) {
                Ok(d) => match d.changes.first() {
                    Some(change) => {
                        let path = change.path.clone();
                        self.show_commit_diff(&commit, &path, window, cx);
                    }
                    None => {
                        let short = short.to_string();
                        self.status = Some(t!("git-no-file-changed", short = short));
                    }
                },
                Err(e) => self.say_failure(t!("git-show-diff-failed", why = e.to_string())),
            },
            CommitAction::CherryPick => self.switch_to(here(Act::CherryPick), window, cx),
            CommitAction::Checkout => self.switch_to(SwitchTo::Revision(commit), window, cx),
            CommitAction::Reset => {
                let act = Act::Reset(mode.unwrap_or(ResetMode::Mixed));
                self.switch_to(here(act), window, cx)
            }
            CommitAction::Revert => self.switch_to(here(Act::Revert), window, cx),
            CommitAction::Undo => {
                let label = crate::git_ops_model::GitOp::of("undo", short.to_string());
                self.git_operation(label, move |r| r.undo_commit(&commit), cx);
            }
            CommitAction::Drop => self.switch_to(here(Act::Drop), window, cx),
            CommitAction::EditMessage => {
                // The interactive rebase dialog from the commit's parent with this commit set to
                // reword and its message field open.
                self.open_rebase(&format!("{commit}^"), window, cx);
                if let Some(dialog) = self.rebase.clone() {
                    dialog.update(cx, |d, cx| d.preset_reword(&commit, window, cx));
                }
            }
            CommitAction::RebaseFromHere => self.open_rebase(&format!("{commit}^"), window, cx),
            CommitAction::NewBranch | CommitAction::NewTag => {
                let name = name.unwrap_or_default();
                let tag = action == CommitAction::NewTag;
                let done = repo().and_then(|r| {
                    if tag {
                        r.create_tag(&name, &commit)
                    } else {
                        r.create_branch(&name, Some(&commit)).map(|_| ())
                    }
                });
                // i18n-id: git-created-tag git-created-branch git-new-tag-failed git-new-branch-failed
                let (created, failed) = if tag {
                    ("git-created-tag", "git-new-tag-failed")
                } else {
                    ("git-created-branch", "git-new-branch-failed")
                };
                match done {
                    Ok(()) => {
                        let short = short.to_string();
                        self.status = Some(t!(created, name = &name, short = short));
                    }
                    Err(e) => self.say_failure(t!(failed, why = e.to_string())),
                }
                self.refresh_branch();
                self.reload_git_log(cx);
            }
            // v8 (SPEC-0086 behaviour 17).
            CommitAction::ShowRepository => self.show_repository_at(&commit, window, cx),
            CommitAction::CompareLocal => self.revision_changes(&commit, &short, window, cx),
            CommitAction::Fixup | CommitAction::SquashInto => {
                let squash = action == CommitAction::SquashInto;
                match repo().and_then(|r| r.fixup_message(&commit, squash)) {
                    Ok(message) => {
                        // ⌘K's way: shows the Commit window and never hides it.
                        self.run_action("CheckinProject", window, cx);
                        if let Some(view) = self.commit.clone() {
                            view.update(cx, |v, cx| v.set_message(&message, cx));
                        }
                        self.status = Some(t!("git-commit-choose", message = &message));
                    }
                    Err(e) => {
                        // i18n-id: git-squash-failed git-fixup-failed
                        let id = if squash {
                            "git-squash-failed"
                        } else {
                            "git-fixup-failed"
                        };
                        self.say_failure(t!(id, why = e.to_string()));
                    }
                }
            }
            CommitAction::PushUpTo => self.open_push_of(None, Some(commit.clone()), window, cx),
            // The log window selects child and parent itself.
            CommitAction::GoToChild | CommitAction::GoToParent => {}
        }
        cx.notify();
    }

    /// Checks out a local branch from the Git log's branches pane; local changes in the way lead
    /// to the question of the branch popup (`SPEC-0086` v7 behaviour 16, `SPEC-0231` v3).
    pub fn checkout_from_log(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.branches_event(&crate::BranchesEvent::Checkout(name, false), window, cx);
    }

    /// Fetches every remote from the Git log's branches pane; the log reads the moved remote
    /// branches by itself.
    pub fn fetch_from_log(&mut self, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            self.remote_fetch(cx);
            return;
        }
        self.remote_operation(
            crate::git_ops_model::GitOp::new("fetch"),
            crate::vault_git::VaultTarget::FetchAll,
            |r| {
                let done = r.fetch(None, ferris_idea_vcs::REMOTE_TIMEOUT);
                let failed = crate::vcs_ops_model::remote_failed(&done);
                super::remote_git::answered(crate::vcs_ops_model::fetch_report(&done), failed)
            },
            cx,
        );
    }
}
