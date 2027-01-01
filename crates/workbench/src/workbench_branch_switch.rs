//! Switching to another branch or revision, and the actions that write the files of the branch here,
//! one way for the branch popup and the Git log, here and in a project on another computer
//! (`SPEC-0068` v16 behaviours 34 to 38, `SPEC-0231` v7 behaviour 1):
//! text that is not saved counts as a local change, and with a clash nothing happens and the user
//! is asked.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use ferris_idea_editor::documents::DocumentRegistry;
use ferris_idea_i18n::{protected, t};
use ferris_idea_vcs::{
    Act, CommitAction, GitError, HERE, OpOutcome, Repo, SmartOutcome, SwitchOutcome, SwitchTo,
};
use gpui::{App, Context, Window, prelude::*};
use serde::Deserialize;
use serde_json::{Value, json};

use super::WorkbenchView;
use super::remote_git::typed;
use crate::git_ops_model::{GitOp, host_report, report, short_file_list, smart_checkout_outcome};
use crate::status_note_model::StatusAnswer;

/// An answer of the question.
#[derive(Clone, Copy)]
enum Answer {
    ShowBoth,
    Aside,
    Cancel,
}

/// The answers before `to`, in the order shown; the last one is selected.
fn answers(to: &SwitchTo) -> Vec<(Answer, String)> {
    let cancel = (Answer::Cancel, protected!("git-switch-cancel").into());
    // The version these end with does not exist yet.
    match to {
        SwitchTo::Rebase { .. } => {
            return vec![(Answer::Aside, t!("switch-rebase-aside")), cancel];
        }
        SwitchTo::Here { act, .. } => {
            let aside = t!("switch-act-aside", act = act.word());
            return vec![(Answer::Aside, aside), cancel];
        }
        _ => {}
    }
    let aside = protected!("git-switch-aside").into();
    vec![
        (Answer::ShowBoth, protected!("git-switch-both").into()),
        (Answer::Aside, aside),
        cancel,
    ]
}

/// A tag, branch or revision as shown: a commit by its short id.
fn short(rev: &str) -> &str {
    let id = rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit());
    if id { &rev[..7] } else { rev }
}

/// Where the other version of a file comes from when `to` brings it for `branch`.
fn version_of<'a>(to: &'a SwitchTo, branch: &'a str) -> &'a str {
    match to {
        SwitchTo::New { start: Some(s), .. } => s,
        _ => short(branch),
    }
}

/// What the question says: the files, the branch, and that nothing happened.
fn question(files: &[String], to: &SwitchTo, branch: &str) -> String {
    let shown = short_file_list(&files.join(", "));
    let count = files.len();
    if matches!(to, SwitchTo::Rebase { .. }) {
        return t!(
            "switch-rebase-question",
            files = shown,
            count = count,
            branch = branch
        );
    }
    if let SwitchTo::Here { act, .. } = to {
        let act = act.word();
        return t!(
            "switch-act-question",
            act = act,
            files = shown,
            count = count
        );
    }
    let branch = version_of(to, branch);
    protected!(
        "git-switch-question",
        files = shown,
        count = count,
        branch = branch
    )
    .into()
}

/// What the status bar calls a rebase or an action on the branch here.
fn label(to: &SwitchTo) -> GitOp {
    match to {
        SwitchTo::Rebase { branch, onto } if branch == HERE => GitOp::of("rebase-onto", onto),
        SwitchTo::Rebase { branch, onto } => GitOp::pair("rebase", branch, onto),
        SwitchTo::Here { act, rev } => match act {
            Act::Merge => GitOp::of("merge", rev),
            Act::CherryPick => GitOp::of("cherry-pick", short(rev)),
            Act::Revert => GitOp::of("revert", short(rev)),
            Act::Reset(mode) => GitOp::pair("reset", mode.id(), short(rev)),
            Act::Drop => GitOp::of("drop", short(rev)),
        },
        _ => GitOp::of("checkout", short(to.name())),
    }
}

/// [`label`] of the same switch with the changes put aside around it.
fn smart(to: &SwitchTo) -> GitOp {
    let mut op = label(to);
    op.kind = match op.kind {
        "rebase-onto" => "smart-rebase-onto",
        "rebase" => "smart-rebase",
        "merge" => "smart-merge",
        "cherry-pick" => "smart-cherry-pick",
        "revert" => "smart-revert",
        "reset" => "smart-reset",
        "drop" => "smart-drop",
        _ => "smart-checkout",
    };
    op
}

/// The method of the host that switches to `to`, and what it takes (`SPEC-0318` behaviours 50 to
/// 52).
fn host_method(to: &SwitchTo) -> (&'static str, Value) {
    let checkout = |params: Value| ("git.checkout", params);
    match to {
        SwitchTo::Branch(name) => checkout(json!({ "name": name, "create": false })),
        SwitchTo::New { name, start } => {
            checkout(json!({ "name": name, "create": true, "start": start }))
        }
        SwitchTo::Revision(rev) => checkout(json!({ "name": rev, "detach": true })),
        SwitchTo::Rebase { branch, onto } => {
            ("git.rebase_onto", json!({ "branch": branch, "onto": onto }))
        }
        SwitchTo::Here { act, rev } => {
            let of = |action: CommitAction, mode: Option<&str>| {
                let params = json!({ "action": action.id(), "id": rev, "mode": mode });
                ("git.commit_action", params)
            };
            match act {
                Act::Merge => ("git.merge", json!({ "source": rev })),
                Act::CherryPick => of(CommitAction::CherryPick, None),
                Act::Revert => of(CommitAction::Revert, None),
                Act::Reset(mode) => of(CommitAction::Reset, Some(mode.id())),
                Act::Drop => of(CommitAction::Drop, None),
            }
        }
    }
}

/// What a checkout did, here or on the host (`git.checkout`, `SPEC-0318` v14 behaviour 50).
#[derive(Deserialize)]
struct Switched {
    #[serde(flatten)]
    out: SwitchOutcome,
    /// The files with text that is not saved.
    unsaved: Vec<String>,
    /// With a clash: the reference that has the branch's version of the files.
    #[serde(default)]
    source: String,
}

/// The outcome of a switch with the changes put aside, after the files `saved` were saved.
fn aside_outcome(done: SmartOutcome<SwitchOutcome>, saved: &[String]) -> OpOutcome {
    let mut out = smart_checkout_outcome(done);
    if !saved.is_empty() {
        let saved = short_file_list(&saved.join(", "));
        let note = t!("git-note-saved", files = saved);
        crate::git_ops_model::add_note(&mut out, &note);
    }
    out
}

impl WorkbenchView {
    /// The files of this project's repository with text that is not saved, in any window or held by
    /// an agent, by their path from the repository root. It never asks the session, so a busy one
    /// hides nothing: what was typed is in the editor. For a project on another computer the paths
    /// are from the project's folder, and other windows count that show the same one.
    pub(super) fn unsaved_text(&self, cx: &Context<Self>) -> BTreeMap<String, PathBuf> {
        let elsewhere = self.files_elsewhere();
        let repo = || Repo::discover(&self.root).ok();
        let workdir = match elsewhere {
            true => Some(self.root.clone()),
            false => repo().and_then(|r| r.workdir().map(PathBuf::from)),
        };
        let Some(workdir) = workdir else {
            return BTreeMap::new();
        };
        let real = DocumentRegistry::key(&workdir);
        let open = |b: &WorkbenchView, cx: &App| -> Vec<PathBuf> {
            if b.files_elsewhere() != elsewhere {
                return Vec::new();
            }
            let groups = b.groups.iter().flat_map(|g| g.editors.keys());
            let mut files: Vec<PathBuf> = (b.editors.keys().chain(groups))
                .filter(|p| b.doc_modified(p, cx))
                .cloned()
                .collect();
            files.extend(b.remote_unsaved_paths(cx));
            files
        };
        let documents = DocumentRegistry::global().list().into_iter();
        let mut files: Vec<PathBuf> = documents.filter(|d| d.modified).map(|d| d.path).collect();
        for (more, _) in Self::read_benches(Some((cx.entity_id(), self)), cx, open) {
            files.extend(more);
        }
        files.extend(open(self, cx));
        let named = files.into_iter().filter_map(|p| {
            let key = DocumentRegistry::key(&p);
            let inside = key
                .strip_prefix(&real)
                .or_else(|_| p.strip_prefix(&workdir));
            let rel = inside.ok()?.to_string_lossy().replace('\\', "/");
            Some((rel, p))
        });
        named.collect()
    }

    /// Switches to `to`: text that is not saved comes along and is named; a clash with changes, saved
    /// or not, changes nothing and asks.
    pub(super) fn switch_to(&mut self, to: SwitchTo, window: &mut Window, cx: &mut Context<Self>) {
        let unsaved: Vec<String> = self.unsaved_text(cx).into_keys().collect();
        if self.files_elsewhere() {
            // The host looks and switches in one step, with what it knows itself beside `unsaved`.
            let Some(host) = self.remote_git_call() else {
                return;
            };
            let (method, mut params) = host_method(&to);
            params["unsaved"] = json!(unsaved);
            // The host says itself what is wrong.
            let ask = move || typed(Ok(host(method, params).map_err(GitError::Rejected)?));
            return self.switch_behind(to, ask, window, cx);
        }
        let (root, target) = (self.root.clone(), to.clone());
        let run = move || {
            let r = Repo::discover(&root)?;
            let out = r.switch_to(&target, &unsaved)?;
            let source = match out.conflicts.is_empty() {
                true => String::new(),
                false => r.switch_source(&target)?,
            };
            Ok(Switched {
                out,
                unsaved,
                source,
            })
        };
        // `git` may take its time; it refuses itself what is saved in its way meanwhile.
        if to.starts_git() {
            return self.switch_behind(to, run, window, cx);
        }
        let done = run();
        self.switched(to, done, window, cx);
    }

    /// Says that the files `held` have changes in the way of `to` on `branch`, and asks.
    pub(super) fn held_back(
        &mut self,
        to: SwitchTo,
        branch: String,
        held: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let out = SwitchOutcome {
            branch,
            switched: false,
            changes: Vec::new(),
            conflicts: held,
            rebase: None,
        };
        let text = question(&out.conflicts, &to, &out.branch);
        let (unsaved, source) = (Vec::new(), String::new());
        let clash = Switched {
            out,
            unsaved,
            source,
        };
        self.ask_switch(to, clash, window, cx);
        self.set_answer(StatusAnswer::failure(text), cx);
    }

    /// Runs `switch` to `to` beside the window, then says what it did.
    fn switch_behind(
        &mut self,
        to: SwitchTo,
        switch: impl FnOnce() -> Result<Switched, GitError> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status = Some(match &to {
            SwitchTo::Rebase { .. } | SwitchTo::Here { .. } => label(&to).running(),
            _ => t!("switch-running", branch = short(to.name())),
        });
        cx.notify();
        let task = cx.background_executor().spawn(async move { switch() });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| this.switched(to, done, window, cx));
            });
        })
        .detach();
    }

    /// Says what the switch to `to` did, or asks, and shows the branch there is now.
    fn switched(
        &mut self,
        to: SwitchTo,
        done: Result<Switched, GitError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let said = match (done, &to) {
            (Ok(done), _) if !done.out.conflicts.is_empty() => {
                let text = question(&done.out.conflicts, &to, &done.out.branch);
                self.ask_switch(to.clone(), done, window, cx);
                StatusAnswer::failure(text)
            }
            (done, SwitchTo::Rebase { .. } | SwitchTo::Here { .. }) => {
                let silent = || GitError::Rejected(t!("git-why-no-answer"));
                let done = done.and_then(|d| d.out.rebase.ok_or_else(silent));
                if let Ok(done) = &done {
                    self.after_merge(&to, done);
                }
                self.action_said(&label(&to), &done)
            }
            (Ok(Switched { out, unsaved, .. }), _) if out.switched && !unsaved.is_empty() => {
                StatusAnswer::outcome(t!(
                    "git-checked-out-unsaved",
                    branch = short(&out.branch),
                    files = short_file_list(&unsaved.join(", "))
                ))
            }
            (Ok(done), _) => {
                StatusAnswer::outcome(t!("git-checked-out", branch = short(&done.out.branch)))
            }
            (Err(e), _) => StatusAnswer::failure(t!("git-checkout-failed", why = e.to_string())),
        };
        self.set_answer(said, cx);
        if self.files_elsewhere() {
            if let Some(r) = self.remote_project.as_mut() {
                r.host.branch_asked = false;
            }
            self.remote_git_moved(cx);
            cx.notify();
            return;
        }
        self.refresh_branch();
        self.reload_git_log(cx);
        // Open editors pick up the new file contents through the disk check.
        for editor in self.editors.values() {
            editor.update(cx, |e, cx| e.check_disk(cx));
        }
        cx.notify();
    }

    /// After a merge the merged branch may be offered for deletion (`SPEC-0068` v5 behaviour 22).
    fn after_merge(&mut self, to: &SwitchTo, done: &OpOutcome) {
        if let SwitchTo::Here {
            act: Act::Merge,
            rev,
        } = to
            && !self.files_elsewhere()
        {
            self.after_branch_merge(rev, done);
        }
    }

    /// What a rebase or an action on the branch here did; one that stopped opens the merge view, on
    /// the host it is only named.
    fn action_said(&mut self, label: &GitOp, done: &Result<OpOutcome, GitError>) -> StatusAnswer {
        let stopped = matches!(done, Ok(o) if !o.conflicts.is_empty());
        let text = match self.files_elsewhere() {
            true => host_report(label, done),
            false => {
                self.open_conflicts_next = stopped;
                self.close_merge_next = self.merge.is_some() && !stopped;
                report(label, done)
            }
        };
        match done {
            Ok(o) if o.ok && !stopped => StatusAnswer::outcome(text),
            _ => StatusAnswer::failure(text),
        }
    }

    /// The question about the clash of switching to `to`: Cancel is selected.
    fn ask_switch(
        &mut self,
        to: SwitchTo,
        clash: Switched,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Switched { out, source, .. } = clash;
        let title = question(&out.conflicts, &to, &out.branch);
        let (answers, items): (Vec<Answer>, Vec<String>) = answers(&to).into_iter().unzip();
        let last = items.len() - 1;
        self.show_popup_question(
            title,
            items,
            window,
            cx,
            move |this, i, window, cx| match answers[i] {
                Answer::ShowBoth => {
                    let branch = version_of(&to, &out.branch);
                    this.show_both_versions(&source, branch, &out.conflicts, window, cx)
                }
                Answer::Aside => this.switch_with_changes_aside(to.clone(), cx),
                Answer::Cancel => {}
            },
        );
        if let Some(view) = &self.jvm_popup {
            view.update(cx, |v, _| v.select(last));
        }
    }

    /// The version of `branch`, read at the reference `rev`, beside the text here, of the one file or
    /// of the one chosen from `files`; only shows.
    fn show_both_versions(
        &mut self,
        rev: &str,
        branch: &str,
        files: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let [file] = files {
            return self.show_both(rev, branch, file, window, cx);
        }
        let (title, files) = (t!("git-both-here", branch = branch), files.to_vec());
        let (rev, branch, choose) = (rev.to_owned(), branch.to_owned(), files.clone());
        let choose: super::revisions::OnChoose = Rc::new(move |this, i, window, cx| {
            if let Some(file) = choose.get(i) {
                this.show_both(&rev, &branch, file, window, cx);
            }
        });
        self.revision_popup(title, files, choose, window, cx);
    }

    /// `file` at `rev` of `branch` beside the text here.
    fn show_both(
        &mut self,
        rev: &str,
        branch: &str,
        file: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.files_elsewhere() {
            return self.diff_revision_with_worktree(rev, branch, file, window, cx);
        }
        if file.starts_with("…/") {
            let why = t!("switch-not-shown", file = file);
            return self.set_answer(StatusAnswer::failure(why), cx);
        }
        self.remote_worktree_diff(rev, branch.to_owned(), file.to_owned(), window, cx);
    }

    /// Saves the unsaved text of the repository, then stashes all changes, switches to `to` and
    /// brings the changes back (`SPEC-0231` behaviours 1 to 3). Text that cannot be saved keeps
    /// everything as it is.
    fn switch_with_changes_aside(&mut self, to: SwitchTo, cx: &mut Context<Self>) {
        let unsaved = self.unsaved_text(cx);
        let until = Instant::now() + super::remote_project::BUSY;
        let mut others = crate::project_windows::workbenches(cx);
        others.retain(|b| b.entity_id() != cx.entity_id());
        for path in unsaved.values() {
            self.save_doc(path, until, cx);
            for other in &others {
                other.update(cx, |b, cx| b.save_doc(path, until, cx));
            }
        }
        let left: Vec<String> = self.unsaved_text(cx).into_keys().collect();
        if !left.is_empty() {
            let left = short_file_list(&left.join(", "));
            let why = match &to {
                SwitchTo::Rebase { .. } | SwitchTo::Here { .. } => label(&to).unsaved(&left),
                _ => t!("git-switch-unsaved", files = &left),
            };
            self.set_answer(StatusAnswer::failure(why), cx);
            return;
        }
        let saved: Vec<String> = unsaved.into_keys().collect();
        let label = smart(&to);
        if self.files_elsewhere() {
            let (method, mut params) = host_method(&to);
            (params["aside"], params["unsaved"]) = (json!(true), json!([]));
            let what = label.clone();
            let report = move |_: &mut Self, done| {
                let done = typed(done).map(|done| aside_outcome(done, &saved));
                let text = host_report(&what, &done);
                super::remote_git::answered(text, crate::git_ops_model::failed(&done))
            };
            return self.remote_git(label, method, params, report, cx);
        }
        let target = to.clone();
        let run = move |r: &Repo| Ok(aside_outcome(r.smart_switch(&target)?, &saved));
        let then = move |this: &mut Self, done: &OpOutcome| this.after_merge(&to, done);
        self.git_operation_then(label, run, then, cx);
    }
}
