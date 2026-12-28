//! One switch for every way to another branch or revision, and for the actions that write the files
//! of the branch here (`SPEC-0068` v16 behaviours 34, 35, 37 and 38): it looks at local changes and
//! at text that is not saved first, and with one of them in the way nothing is changed.

use std::collections::BTreeSet;

use crate::git::{
    ChangeKind, CommitChange, GitError, Repo, SwitchOutcome, flat_tree, git, in_the_way,
    tree_changes,
};
use crate::journal::JournalAction;
use crate::journaled::Local;
use crate::log_actions::ResetMode;
use crate::ops::{OpOutcome, SmartOutcome};
use crate::remote::valid_branch_name;

/// The branch of [`SwitchTo::Rebase`] that means what is checked out, also without a branch.
pub const HERE: &str = "HEAD";

/// An action that leaves the branch checked out and may write its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Joins the revision into the branch; may stop on conflicts.
    Merge,
    /// Applies the change of the commit; may stop on conflicts.
    CherryPick,
    /// Takes the change of the commit back.
    Revert,
    /// Moves the branch to the commit.
    Reset(ResetMode),
    /// Leaves the commit out of the branch: a rebase from its parent.
    Drop,
}

impl Act {
    /// The word of `git` for it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::Reset(_) => "reset",
            Self::Drop => "drop",
        }
    }
}

/// What a switch goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchTo {
    /// A branch, as [`Repo::checkout`] takes it.
    Branch(String),
    /// A new branch.
    New {
        /// Its name.
        name: String,
        /// The branch, tag or revision it begins at; HEAD without one.
        start: Option<String>,
    },
    /// A tag or revision, without a branch.
    Revision(String),
    /// Local branch `branch`, whose own commits are then replayed onto `onto`.
    Rebase {
        /// The branch checked out and replayed.
        branch: String,
        /// The branch or revision it stands on afterwards.
        onto: String,
    },
    /// No other branch: an action on the one checked out.
    Here {
        /// The action.
        act: Act,
        /// The branch, tag or commit it takes.
        rev: String,
    },
}

impl SwitchTo {
    /// The branch or revision that is checked out afterwards.
    pub fn name(&self) -> &str {
        match self {
            Self::Branch(name) | Self::New { name, .. } | Self::Revision(name) => name,
            Self::Rebase { branch, .. } => branch,
            Self::Here { rev, .. } => rev,
        }
    }

    /// Whether the `git` program does it, which may run what the repository names.
    pub fn starts_git(&self) -> bool {
        !matches!(self, Self::Branch(_) | Self::New { .. })
    }
}

impl Repo {
    /// Switches to `to` beside the files `unsaved` (relative to the repository root), whose text
    /// only an editor has. With changes in the way nothing is changed, no branch is created, and
    /// `conflicts` names the files.
    pub fn switch_to(&self, to: &SwitchTo, unsaved: &[String]) -> Result<SwitchOutcome, GitError> {
        self.may_change()?;
        match to {
            SwitchTo::Branch(name) => self.checkout_beside(name, false, unsaved),
            SwitchTo::New { name, start: None } => self.checkout_beside(name, true, unsaved),
            SwitchTo::New {
                name,
                start: Some(start),
            } => {
                let full = format!("refs/heads/{name}");
                let known = self.repo.try_find_reference(full.as_str()).map_err(git)?;
                if known.is_some() {
                    return Err(GitError::Rejected(format!("branch {name} already exists")));
                }
                // Looked at before the branch is created, so a refusal leaves none behind.
                let looked = self.look_at(name, start, unsaved)?;
                if !looked.conflicts.is_empty() {
                    return Ok(looked);
                }
                self.create_branch(name, Some(start))?;
                self.switch_beside(name, false, unsaved)
            }
            SwitchTo::Revision(rev) => {
                self.refuse_while_in_progress()?;
                let id = self.resolve_commit(rev)?.id.to_string();
                let looked = self.look_at(rev, &id, unsaved)?;
                if !looked.conflicts.is_empty() {
                    return Ok(looked);
                }
                let done = self.checkout_revision(&id)?;
                if !done.ok {
                    return Err(GitError::Git(done.output));
                }
                Ok(SwitchOutcome {
                    switched: true,
                    ..looked
                })
            }
            SwitchTo::Rebase { branch, onto } => {
                self.refuse_while_in_progress()?;
                if !valid_branch_name(branch) {
                    return Err(GitError::Rejected(format!("{branch} is not a branch name")));
                }
                let conflicts = self.in_the_way_of_rebase(branch, onto, unsaved)?;
                let ran = match (conflicts.is_empty(), branch == HERE) {
                    (false, _) => None,
                    (true, true) => Some(self.rebase(onto)?),
                    (true, false) => Some(self.checkout_and_rebase(branch, onto)?),
                };
                Ok(self.acted(branch, conflicts, ran))
            }
            SwitchTo::Here { act, rev } => {
                self.refuse_while_in_progress()?;
                let conflicts = self.in_the_way_of(*act, rev, unsaved)?;
                let ran = match conflicts.is_empty() {
                    true => Some(self.act(*act, rev)?),
                    false => None,
                };
                Ok(self.acted(HERE, conflicts, ran))
            }
        }
    }

    /// The full name of the reference, or the commit, whose files `to` would bring.
    pub fn switch_source(&self, to: &SwitchTo) -> Result<String, GitError> {
        let rev = match to {
            SwitchTo::Branch(name) => return Ok(self.checkout_source(name)?.1),
            SwitchTo::Rebase { branch, .. } if branch != HERE => {
                return Ok(format!("refs/heads/{branch}"));
            }
            SwitchTo::Rebase { branch, .. } => branch,
            SwitchTo::Here { rev, .. } => rev,
            SwitchTo::New { start, .. } => start.as_deref().unwrap_or("HEAD"),
            SwitchTo::Revision(rev) => rev,
        };
        Ok(self.resolve_commit(rev)?.id.to_string())
    }

    /// The files a rebase must not run beside (behaviour 37): changed tracked ones, all of
    /// `unsaved`, and untracked ones that `onto` or `branch` has.
    fn in_the_way_of_rebase(
        &self,
        branch: &str,
        onto: &str,
        unsaved: &[String],
    ) -> Result<Vec<String>, GitError> {
        let mut written = self.changes_to(onto)?;
        if branch != HERE {
            written.extend(self.changes_to(&format!("refs/heads/{branch}"))?);
        }
        let mut files: BTreeSet<String> = unsaved.iter().cloned().collect();
        for s in self.status()? {
            let untracked = s.staged.is_none() && s.unstaged == Some(ChangeKind::Added);
            if !untracked || written.iter().any(|c| in_the_way(c, &s.path)) {
                files.insert(s.path);
            }
        }
        Ok(files.into_iter().collect())
    }

    /// The files `act` with `rev` must not run beside (behaviour 38).
    pub(crate) fn in_the_way_of(
        &self,
        act: Act,
        rev: &str,
        unsaved: &[String],
    ) -> Result<Vec<String>, GitError> {
        let (mut files, stops) = match act {
            Act::Reset(ResetMode::Soft | ResetMode::Mixed) => return Ok(Vec::new()),
            // A rebase, which puts saved changes aside itself.
            Act::Drop => return Ok(unsaved.to_vec()),
            Act::Reset(ResetMode::Hard) => {
                // Changes of tracked files are kept in a stash; they only tell which files are
                // written. An untracked file is in no stash, and Git would replace it.
                let changes = self.changes_to(rev)?;
                let written = |f: &str| changes.iter().any(|c| in_the_way(c, f));
                let (untracked, tracked): (Vec<_>, Vec<_>) = (self.status()?.into_iter())
                    .partition(|s| s.staged.is_none() && s.unstaged == Some(ChangeKind::Added));
                let mut files: Vec<String> = unsaved.to_vec();
                files.retain(|f| tracked.iter().any(|s| s.path == *f) || written(f));
                let lost = untracked.into_iter().map(|s| s.path);
                files.extend(lost.filter(|f| written(f)));
                files.sort();
                files.dedup();
                return Ok(files);
            }
            Act::Reset(ResetMode::Keep) => {
                let changes = self.changes_to(rev)?;
                (self.conflicts_beside(&changes, unsaved)?, Vec::new())
            }
            Act::Merge => {
                let looked = self.merge_now(rev, true, unsaved)?;
                (looked.local_conflicts, looked.merge_conflicts)
            }
            Act::CherryPick | Act::Revert => {
                let (changes, stops) = self.changes_of(rev, act == Act::Revert)?;
                (self.conflicts_beside(&changes, unsaved)?, stops)
            }
        };
        files.extend(stops.into_iter().filter(|f| unsaved.contains(f)));
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// What applying the change of the commit `rev`, or with `back` taking it back, writes here,
    /// and the files it stops on. Nothing for a merge commit, which `git` refuses.
    fn changes_of(
        &self,
        rev: &str,
        back: bool,
    ) -> Result<(Vec<CommitChange>, Vec<String>), GitError> {
        let commit = self.resolve_commit(rev)?;
        let with = commit.tree_id().map_err(git)?.detach();
        let mut parents = commit.parent_ids();
        let without = match (parents.next(), parents.next()) {
            (Some(_), Some(_)) => return Ok(Default::default()),
            (Some(one), None) => {
                let parent = self.resolve_commit(&one.to_string())?;
                parent.tree_id().map_err(git)?.detach()
            }
            _ => gix::ObjectId::empty_tree(self.repo.object_hash()),
        };
        let (base, theirs) = if back {
            (with, without)
        } else {
            (without, with)
        };
        let ours = self.repo.head_tree_id_or_empty().map_err(git)?.detach();
        // A look must not leave objects behind.
        let repo = self.repo.clone().with_object_memory();
        let options = repo.tree_merge_options().map_err(git)?;
        let mut merged = repo
            .merge_trees(base, ours, theirs, Default::default(), options)
            .map_err(git)?;
        let how = gix::merge::tree::TreatAsUnresolved::default();
        let stops = merged.conflicts.iter().filter(|c| c.is_unresolved(how));
        let stops = stops.map(|c| c.ours.location().to_string()).collect();
        let tree = merged.tree.write().map_err(git)?.detach();
        Ok((
            tree_changes(&self.head_flat()?, &flat_tree(&repo, tree)?),
            stops,
        ))
    }

    fn act(&self, act: Act, rev: &str) -> Result<OpOutcome, GitError> {
        match act {
            Act::Merge => self.merge_stopping(rev),
            Act::CherryPick => self.cherry_pick(rev),
            Act::Revert => self.revert_commit(rev),
            Act::Reset(mode) => self.reset_to(rev, mode),
            Act::Drop => self.drop_commit(rev),
        }
    }

    /// The outcome of a rebase of `branch`, or of an action here; `ran` is `None` when it did not
    /// begin.
    fn acted(&self, branch: &str, conflicts: Vec<String>, ran: Option<OpOutcome>) -> SwitchOutcome {
        let here = || self.current_branch_name().unwrap_or_else(|| HERE.into());
        SwitchOutcome {
            branch: if branch == HERE {
                here()
            } else {
                branch.into()
            },
            switched: (ran.as_ref()).is_some_and(|r| r.ok || r.in_progress.is_some()),
            changes: Vec::new(),
            conflicts,
            rebase: ran,
        }
    }

    /// [`Self::switch_to`] with the local changes put aside around it (`SPEC-0231`). When it stops,
    /// they stay aside until it is finished or aborted.
    pub fn smart_switch(&self, to: &SwitchTo) -> Result<SmartOutcome<SwitchOutcome>, GitError> {
        let name = to.name();
        if let SwitchTo::Rebase { branch, onto } = to {
            self.refuse_while_in_progress()?;
            // Nothing Git could read as an option.
            if !valid_branch_name(branch) || onto.starts_with('-') {
                return Err(GitError::Rejected(format!(
                    "cannot rebase {branch} onto {onto}"
                )));
            }
            let reach = self.reach_of_rebase(onto, branch);
            let reach = reach.map(|r| r.with(Local::All));
            let shown = self.acted(branch, Vec::new(), None).branch;
            let message = format!("Ferris IDEA smart rebase: {shown} → {onto}");
            let mut args = vec!["rebase", onto];
            if branch != HERE {
                args.push(branch);
            }
            let done = self.journaled(JournalAction::Rebase, reach, || {
                self.with_changes_aside(&message, &args)
            })?;
            return Ok(SmartOutcome {
                result: self.acted(branch, Vec::new(), Some(done.result)),
                stash: done.stash,
            });
        }
        let from = self.current_branch_name().unwrap_or_else(|| HERE.into());
        let message = match to {
            SwitchTo::Here {
                act: Act::Merge,
                rev,
            } => {
                let done = self.smart_merge(rev)?;
                return Ok(SmartOutcome {
                    result: self.acted(HERE, Vec::new(), Some(done.result)),
                    stash: done.stash,
                });
            }
            SwitchTo::Here { act, rev } => {
                self.refuse_while_in_progress()?;
                format!("{}: {} → {from}", act.word(), self.short_commit_id(rev)?)
            }
            _ => format!("checkout: {from} → {name}"),
        };
        let stash = self.smart_stash(&format!("Ferris IDEA smart {message}"))?;
        let done = self.switch_to(to, &[]).and_then(SwitchOutcome::or_refused);
        let ran = done.as_ref().ok().and_then(|d| d.rebase.as_ref());
        let waits = ran.is_some_and(|r| r.in_progress.is_some());
        let back = match stash {
            Some(_) if !waits => self.restore_smart_stash()?,
            waiting => waiting,
        };
        Ok(SmartOutcome {
            result: done?,
            stash: back,
        })
    }
}
