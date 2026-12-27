//! Undo and redo of journal entries (`SPEC-0389` behaviours 21, 63 and 64): exact, or refused with
//! the reason before anything is changed.
//!
//! Undo moves from the state after the action to the one before it, redo the other way; both are
//! one function. Files come first, references last, each compared with what is expected right
//! before it is changed. A failure in between puts back what was done. A process that is killed
//! leaves its entry `started`: then every part may be on either side, and repeating the undo or
//! the redo finishes it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use gix::refs::Target;
use gix::refs::transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog};
use serde::{Deserialize, Serialize};

use ferris_idea_core::agent_worktree::NO_HOOKS;

use crate::git::{GitError, Repo, git};
use crate::journal::{
    Actor, EntryState, Files, HeadState, JournalAction, JournalEntry, RefMove, SNAPSHOTS,
    StashMove, object_id,
};
use crate::undo_files::order;

/// What an undo or redo does next, for whoever watches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoStep {
    /// Write or remove one working file.
    File,
    /// Change the entries of the Git index.
    Index,
    /// Change the stash list.
    Stash,
    /// Put the settings of a deleted branch back, or take them away again.
    Settings,
    /// Check out the other branch or commit.
    Head,
    /// Move the references, all or none.
    References,
    /// Note in the journal that all is done.
    Finish,
}

/// What an undo or redo moves, or would move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoReport {
    /// The entry that is undone or made again.
    pub entry: JournalEntry,
    /// Whether it is made again.
    pub redo: bool,
    /// Whether it happened; not in a dry run.
    pub done: bool,
    /// Whether it finishes an undo or redo that was interrupted.
    pub resumed: bool,
    /// The references it moves, from `old` to `new`.
    pub refs: Vec<RefMove>,
    /// HEAD now.
    pub from: HeadState,
    /// HEAD after it.
    pub to: HeadState,
    /// The working files it changes.
    pub files: Vec<String>,
    /// The commits that leave a branch by it, at most 1,000 of them.
    pub leaves: Vec<String>,
    /// A remote-tracking branch that contains one of them.
    pub pushed_in: Option<String>,
    /// Why the right to rewrite history is needed (behaviour 63); `None` when changing is enough.
    pub needs_history: Option<String>,
    /// The message of the commit an undo takes back, for the message field.
    pub message: Option<String>,
}

/// Whether an entry can be undone or made again now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalRow {
    /// The entry.
    pub entry: JournalEntry,
    /// It is undone; `redo` is what is left to do.
    pub undone: bool,
    /// Why neither is possible now.
    pub refused: Option<String>,
}

/// Everything checked, nothing changed yet.
pub(crate) struct Plan {
    target: JournalEntry,
    redo: bool,
    /// The interrupted undo or redo of the same entry.
    pending: Option<u64>,
    /// Whether a part may already be where it goes.
    pub(crate) either: bool,
    from: HeadState,
    to: HeadState,
    refs: Vec<RefMove>,
    /// The stash list as it is and as it is to be.
    stash: Option<(Option<String>, Option<String>)>,
    pub(crate) files_from: Files,
    pub(crate) files_to: Files,
}

/// What was changed so far, to put it back.
#[derive(Default)]
struct Done {
    files: Vec<String>,
    index: bool,
    stash: bool,
    settings: bool,
    head: bool,
}

pub(crate) fn refuse<T>(reason: impl Into<String>) -> Result<T, GitError> {
    Err(GitError::Rejected(reason.into()))
}

fn short(id: &Option<String>) -> &str {
    id.as_deref()
        .map_or("nothing", |id| id.get(..9).unwrap_or(id))
}

fn branch(name: &str) -> &str {
    name.strip_prefix("refs/heads/").unwrap_or(name)
}

impl HeadState {
    fn place(&self) -> String {
        match &self.branch {
            Some(b) => format!("{} at {}", branch(b), short(&self.id)),
            None => format!("commit {}", short(&self.id)),
        }
    }

    fn target(&self) -> Result<Target, GitError> {
        Ok(match (&self.branch, &self.id) {
            (Some(b), _) => Target::Symbolic(b.as_str().try_into().map_err(git)?),
            (None, Some(id)) => Target::Object(object_id(id)?),
            (None, None) => return refuse("HEAD points nowhere"),
        })
    }

    /// Whether HEAD itself, not only the branch it is on, differs.
    fn moves_to(&self, other: &HeadState) -> bool {
        self.branch != other.branch || (self.branch.is_none() && self.id != other.id)
    }
}

impl JournalEntry {
    /// The references an entry touches, `HEAD` among them when it moves itself.
    fn touches(&self) -> BTreeSet<&str> {
        let mut names: BTreeSet<&str> = self.refs.iter().map(|r| r.name.as_str()).collect();
        if self.before.moves_to(&self.after) {
            names.insert("HEAD");
        }
        if self.stash.is_some() {
            names.insert("refs/stash");
        }
        names
    }
}

/// Whether `id` is undone: the last finished undo or redo of it was an undo.
fn undone(entries: &BTreeMap<u64, JournalEntry>, id: u64) -> bool {
    let about = |e: &&JournalEntry| e.of == Some(id) && e.state == EntryState::Done;
    let last = entries.values().rfind(about);
    last.is_some_and(|e| e.action == JournalAction::Undo)
}

impl Repo {
    /// Takes entry `id` back: references, HEAD, index and working files as they were before it,
    /// or a refusal that changed nothing. A dry run only checks and reports.
    pub fn undo(&self, id: u64, dry_run: bool) -> Result<UndoReport, GitError> {
        self.undo_watched(id, false, dry_run, &mut |_| ())
    }

    /// Undoes entry `id`, or makes it again, for someone who may change the repository and only
    /// with `history` rewrite it (behaviour 63): what needs that right and lacks it is refused.
    pub fn undo_granted(&self, id: u64, redo: bool, history: bool) -> Result<UndoReport, GitError> {
        self.run_undo(id, redo, history, false, &mut |_| ())
    }

    /// Makes the undone entry `id` again, by the same rule.
    pub fn redo(&self, id: u64, dry_run: bool) -> Result<UndoReport, GitError> {
        self.undo_watched(id, true, dry_run, &mut |_| ())
    }

    /// [`Self::undo`] or [`Self::redo`]; `watch` hears of each step before it is made.
    pub fn undo_watched(
        &self,
        id: u64,
        redo: bool,
        dry_run: bool,
        watch: &mut dyn FnMut(UndoStep),
    ) -> Result<UndoReport, GitError> {
        self.run_undo(id, redo, true, dry_run, watch)
    }

    fn run_undo(
        &self,
        id: u64,
        redo: bool,
        history: bool,
        dry_run: bool,
        watch: &mut dyn FnMut(UndoStep),
    ) -> Result<UndoReport, GitError> {
        self.may_change()?;
        let mut journal = self.open_journal()?;
        let plan = self.plan(&journal.entries, id, redo)?;
        let mut report = self.report(&journal.entries, &plan)?;
        if dry_run {
            return Ok(report);
        }
        if let Some(why) = report.needs_history.as_ref().filter(|_| !history) {
            return refuse(format!("this rewrites history: {why}"));
        }
        let action = if redo {
            JournalAction::Redo
        } else {
            JournalAction::Undo
        };
        let (from, to) = (plan.from.clone(), plan.to.clone());
        let mut run = self.new_entry(action, from, to, plan.refs.clone());
        run.of = Some(id);
        run.stash = plan
            .stash
            .clone()
            .map(|(before, after)| StashMove { before, after });
        run.id = plan.pending.unwrap_or(0);
        run.state = EntryState::Started;
        self.keep(&mut run, None);
        if let Some(reason) = run.no_undo.take() {
            return refuse(reason);
        }
        run.id = journal.write(run.clone())?;
        let mut done = Done::default();
        if let Err(e) = self.perform(&plan, &mut done, watch) {
            // An interrupted one was already between the two sides: there is no state to put back.
            let back = if plan.either {
                refuse("it was interrupted before")
            } else {
                self.put_back(&plan, &done)
            };
            return match back {
                Ok(()) => {
                    run.state = EntryState::Cancelled;
                    journal.write(run)?;
                    Err(e)
                }
                Err(why) => refuse(format!(
                    "{e}. Entry {id} is now partly {}; repeat it to finish ({why})",
                    if redo { "made again" } else { "undone" }
                )),
            };
        }
        watch(UndoStep::Finish);
        report.done = true;
        // All is where it belongs. If this cannot be noted, repeating the call notes it.
        run.state = EntryState::Done;
        let noted = journal.write(run);
        if noted.is_ok() && plan.target.state == EntryState::Started {
            let mut target = plan.target;
            target.state = EntryState::Done;
            let _ = journal.write(target);
        }
        Ok(report)
    }

    /// What this actor would undo next, or make again: an interrupted one first, then its newest.
    pub fn next_entry(&self, redo: bool) -> Result<Option<u64>, GitError> {
        let entries: BTreeMap<u64, JournalEntry> =
            self.journal()?.into_iter().map(|e| (e.id, e)).collect();
        let open = entries.values().find(|e| e.state == EntryState::Started);
        if let Some(e) = open {
            return Ok(Some(e.of.unwrap_or(e.id)));
        }
        let mine = |e: &&JournalEntry| e.state == EntryState::Done && e.who.same(&self.actor);
        let mut own = entries.values().rev().filter(mine);
        Ok(if redo {
            own.filter(|e| e.action == JournalAction::Undo)
                .find_map(|e| e.of.filter(|of| undone(&entries, *of)))
        } else {
            own.find(|e| e.of.is_none() && !undone(&entries, e.id))
                .map(|e| e.id)
        })
    }

    /// The newest `limit` entries, newest first, each with whether it can be undone or made
    /// again now.
    pub fn journal_rows(&self, limit: usize) -> Result<Vec<JournalRow>, GitError> {
        let entries: BTreeMap<u64, JournalEntry> =
            self.journal()?.into_iter().map(|e| (e.id, e)).collect();
        let newest = entries.values().rev().take(limit);
        Ok(newest
            .map(|entry| {
                let undone = undone(&entries, entry.id);
                JournalRow {
                    entry: entry.clone(),
                    undone,
                    refused: self
                        .plan(&entries, entry.id, undone)
                        .err()
                        .map(|e| e.to_string()),
                }
            })
            .collect())
    }

    /// Checks everything; no reason to refuse is left but a change made while it runs.
    fn plan(
        &self,
        entries: &BTreeMap<u64, JournalEntry>,
        id: u64,
        redo: bool,
    ) -> Result<Plan, GitError> {
        let Some(target) = entries.get(&id) else {
            return refuse(format!("the journal has no entry {id}"));
        };
        let open = entries.values().filter(|e| e.state == EntryState::Started);
        let mut pending = None;
        let mut either = false;
        for e in open {
            let about = e.of.unwrap_or(e.id);
            if about != id {
                return refuse(format!(
                    "entry {about} was interrupted halfway: undo or redo that one first"
                ));
            }
            either = true;
            pending = e.of.map(|_| e.id).or(pending);
        }
        match (target.action, target.of) {
            (JournalAction::Undo | JournalAction::Redo, Some(of)) => {
                return refuse(format!(
                    "entry {id} is itself an undo or redo: ask for entry {of}"
                ));
            }
            (JournalAction::Unknown | JournalAction::Undo | JournalAction::Redo, _) => {
                return refuse(format!(
                    "entry {id} is of a kind this version does not know"
                ));
            }
            _ => {}
        }
        // No right lifts this (behaviour 64).
        if self.actor.agent.is_some() && !target.who.same(&self.actor) {
            return refuse(format!(
                "entry {id} was made by {}: an agent takes back only what it did itself",
                match &target.who.agent {
                    None => "a person",
                    Some(a) if Some(a) == self.actor.agent.as_ref() => "another session",
                    Some(_) => "another agent",
                }
            ));
        }
        if let Some(reason) = &target.no_undo {
            return refuse(reason);
        }
        if target.state == EntryState::Cancelled {
            return refuse(format!("entry {id} changed nothing"));
        }
        if !either && undone(entries, id) != redo {
            return refuse(if redo {
                format!("entry {id} is not undone")
            } else {
                format!("entry {id} is already undone")
            });
        }
        if target.worktree != self.worktree_name() {
            return refuse(match target.worktree.as_str() {
                "" => "it was made in the main working tree: undo it there".into(),
                w => format!("it was made in another worktree ({w}): undo it there"),
            });
        }
        self.refuse_while_in_progress()?;
        if self.git_dir().join("REVERT_HEAD").exists() {
            return refuse("a revert is in progress: continue or abort it first");
        }
        let turn = |r: &RefMove| RefMove {
            name: r.name.clone(),
            old: r.new.clone(),
            new: r.old.clone(),
        };
        let (from, to, refs) = if redo {
            (&target.before, &target.after, target.refs.clone())
        } else {
            let refs = target.refs.iter().map(turn).collect();
            (&target.after, &target.before, refs)
        };
        let mut plan = Plan {
            target: target.clone(),
            redo,
            pending,
            either,
            from: from.clone(),
            to: to.clone(),
            refs,
            stash: target.stash.clone().map(|s| match redo {
                true => (s.before, s.after),
                false => (s.after, s.before),
            }),
            files_from: Files::new(),
            files_to: Files::new(),
        };
        self.check_refs(&plan)?;
        if let Some((from, to)) = &plan.stash {
            let now = self.stash_log()?;
            if !(now == *from || (either && now == *to)) {
                return refuse("the stash changed since");
            }
            for id in self.stashes_in(to)? {
                if self.repo.find_commit(object_id(&id)?).is_err() {
                    return refuse(format!("Git has already removed stash {id}"));
                }
            }
        }
        // The snapshot of a deleted branch or an amended commit holds commits, no files.
        if let Some(snapshot) = &target.snapshot {
            let kept = self.repo.try_find_reference(&format!("{SNAPSHOTS}{id}"));
            if kept.map_err(git)?.is_none() {
                return refuse(format!("the snapshot of entry {id} is gone"));
            }
            let (before, after) = self
                .read_snapshot(snapshot)
                .map_err(|e| GitError::Rejected(format!("its snapshot cannot be read: {e}")))?;
            (plan.files_from, plan.files_to) = if redo {
                (before, after)
            } else {
                (after, before)
            };
            self.check_files(&plan)?;
        }
        Ok(plan)
    }

    pub(crate) fn value_of(&self, name: &str) -> Result<Option<String>, GitError> {
        let plain = name.starts_with("refs/")
            && gix::refs::FullName::try_from(name).is_ok()
            && !name.contains(|c: char| c.is_whitespace() || c.is_control());
        if !plain {
            return refuse(format!("{name:?} is not a reference"));
        }
        let Some(found) = self.repo.try_find_reference(name).map_err(git)? else {
            return Ok(None);
        };
        match found.try_id() {
            Some(id) => Ok(Some(id.to_string())),
            None => refuse(format!("{name} stands for another reference")),
        }
    }

    fn check_refs(&self, plan: &Plan) -> Result<(), GitError> {
        let now = self.head_state()?;
        let moved = |name: &String| plan.refs.iter().any(|r| r.name == *name);
        let at = |side: &HeadState| {
            !side.moves_to(&now) && (side.id == now.id || now.branch.as_ref().is_some_and(moved))
        };
        if !(now == plan.from || (plan.either && (at(&plan.from) || at(&plan.to)))) {
            return refuse(format!(
                "HEAD is not where the entry left it: it is on {}, not on {}",
                now.place(),
                plan.from.place()
            ));
        }
        for r in &plan.refs {
            let value = self.value_of(&r.name)?;
            if !(value == r.old || (plan.either && value == r.new)) {
                return refuse(format!(
                    "{} moved since: it is at {}, not at {}",
                    branch(&r.name),
                    short(&value),
                    short(&r.old)
                ));
            }
            self.refuse_elsewhere(&r.name)?;
        }
        let mut needed: Vec<&String> = plan.refs.iter().filter_map(|r| r.new.as_ref()).collect();
        if plan.from.moves_to(&plan.to) {
            needed.extend(&plan.to.id);
            if let Some(name) = plan.to.branch.as_ref().filter(|b| !moved(b)) {
                let value = self.value_of(name)?;
                if value != plan.to.id {
                    return refuse(format!(
                        "{} moved since: it is at {}, not at {}",
                        branch(name),
                        short(&value),
                        short(&plan.to.id)
                    ));
                }
                self.refuse_elsewhere(name)?;
            }
        }
        for id in needed {
            if self.repo.find_commit(object_id(id)?).is_err() {
                return refuse(format!("Git has already removed commit {id}"));
            }
        }
        if let Some((name, keys)) = plan.settings() {
            let now = self.branch_settings(name)?;
            let same = now == *keys;
            if !(same || (now.is_empty() && (plan.either || !plan.deletes()))) {
                return refuse(format!("the settings of branch {name} changed since"));
            }
        }
        Ok(())
    }

    /// Refuses a branch that another worktree has checked out or is rebasing.
    fn refuse_elsewhere(&self, name: &str) -> Result<(), GitError> {
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let common = real(self.repo.common_dir());
        let bare = self.repo.config_snapshot().boolean("core.bare");
        let mut folders: Vec<PathBuf> = std::fs::read_dir(common.join("worktrees"))
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path()))
            .collect();
        if bare != Some(true) {
            folders.push(common);
        }
        let own = real(self.git_dir());
        for folder in folders.iter().filter(|f| real(f) != own) {
            let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap_or_default();
            let head = read("HEAD");
            if head.trim().strip_prefix("ref: ") == Some(name)
                || read("rebase-merge/head-name").trim() == name
                || read("rebase-apply/head-name").trim() == name
            {
                return refuse(format!(
                    "{} is checked out in another worktree ({})",
                    branch(name),
                    folder.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        }
        Ok(())
    }

    fn report(
        &self,
        entries: &BTreeMap<u64, JournalEntry>,
        plan: &Plan,
    ) -> Result<UndoReport, GitError> {
        let mut leaves = Vec::new();
        for r in &plan.refs {
            let Some(old) = &r.old else { continue };
            let but = format!("--exclude={}", branch(&r.name));
            let not = r.new.as_ref().map(|id| format!("^{id}"));
            let mut args = vec!["rev-list", old.as_str()];
            match &not {
                Some(not) => args.push(not),
                // A branch goes: what no other branch, tag or remote branch has goes with it.
                None => args.extend([but.as_str(), "--not", "--branches", "--tags", "--remotes"]),
            }
            leaves.extend(self.ids(&args)?);
        }
        if plan.refs.is_empty()
            && let (None, None, Some(old), Some(new)) = (
                &plan.from.branch,
                &plan.to.branch,
                &plan.from.id,
                &plan.to.id,
            )
        {
            leaves.extend(self.ids(&["rev-list", old, &format!("^{new}")])?);
        }
        let pushed_in = self.pushed_in(&leaves)?;
        leaves.truncate(1000);
        let message = match (&plan.from.id, plan.target.action, plan.redo) {
            (Some(id), JournalAction::Commit | JournalAction::Amend, false) => {
                let commit = self.repo.find_commit(object_id(id)?).map_err(git)?;
                Some(commit.message_raw().map_err(git)?.to_string())
            }
            _ => None,
        };
        let changed = |p: &&String| plan.files_from[*p].1 != plan.files_to[*p].1;
        let mut report = UndoReport {
            entry: plan.target.clone(),
            redo: plan.redo,
            done: false,
            resumed: plan.either,
            refs: plan.refs.clone(),
            from: plan.from.clone(),
            to: plan.to.clone(),
            files: plan.files_from.keys().filter(changed).cloned().collect(),
            leaves,
            pushed_in,
            needs_history: None,
            message,
        };
        report.needs_history = self.needs_history(entries, plan, &report);
        Ok(report)
    }

    /// A remote-tracking branch that contains one of `commits`, as of the last fetch.
    pub fn pushed_in(&self, commits: &[String]) -> Result<Option<String>, GitError> {
        // All commits but the ones no remote-tracking branch has.
        let mut walk: Vec<&str> = commits.iter().map(String::as_str).collect();
        walk.extend(["--not", "--remotes"]);
        let mut own = BTreeSet::new();
        if !commits.is_empty() {
            let input = walk.join("\n");
            let out = self.plumbing(&["rev-list", "--stdin"], &[], input.as_bytes())?;
            own.extend(String::from_utf8_lossy(&out).lines().map(str::to_owned));
        }
        let Some(id) = commits.iter().find(|id| !own.contains(*id)) else {
            return Ok(None);
        };
        let containing = format!("--contains={id}");
        let name = "--format=%(refname:lstrip=2)";
        let refs = [
            "for-each-ref",
            "--count=1",
            name,
            &containing,
            "refs/remotes",
        ];
        Ok(self.ids(&refs)?.pop())
    }

    fn ids(&self, args: &[&str]) -> Result<Vec<String>, GitError> {
        let out = self.plumbing(args, &[], b"")?;
        let text = String::from_utf8_lossy(&out);
        Ok(text.lines().map(str::to_owned).collect())
    }

    /// The right to change is enough only for the newest entry of the same actor on its
    /// references, while no remote-tracking branch has a commit that leaves (behaviour 63).
    fn needs_history(
        &self,
        entries: &BTreeMap<u64, JournalEntry>,
        plan: &Plan,
        report: &UndoReport,
    ) -> Option<String> {
        let target = &plan.target;
        if let Some(name) = &report.pushed_in {
            return Some(format!(
                "{name} contains a commit that would leave its branch"
            ));
        }
        if !target.who.same(&self.actor) {
            return Some(format!("entry {} was made by someone else", target.id));
        }
        if plan.deletes() {
            return Some("it deletes a branch".into());
        }
        let own = [JournalAction::Commit, JournalAction::Amend];
        if !report.leaves.is_empty() && !plan.refs.is_empty() && !own.contains(&target.action) {
            // Unlike an undone commit, these do not leave their changes in the working tree.
            return Some("commits would leave their branch".into());
        }
        let names = target.touches();
        let newer = entries.range(target.id + 1..).map(|(_, e)| e).find(|e| {
            e.of.is_none()
                && e.state == EntryState::Done
                && e.who.same(&self.actor)
                && !undone(entries, e.id)
                && !e.touches().is_disjoint(&names)
        });
        newer.map(|e| format!("entry {} is newer on the same reference", e.id))
    }

    /// Why replacing HEAD's commit by an amend needs the right to rewrite history: the commit is
    /// pushed, or not one this actor made in the journal; `None` when changing is enough.
    pub fn amend_needs_history(&self) -> Result<Option<String>, GitError> {
        let Some(id) = self.head_state()?.id else {
            return Ok(None);
        };
        if let Some(name) = self.pushed_in(std::slice::from_ref(&id))? {
            return Ok(Some(format!("{name} already contains the commit")));
        }
        let made = |e: &&JournalEntry| {
            let commits = [JournalAction::Commit, JournalAction::Amend];
            commits.contains(&e.action)
                && e.state == EntryState::Done
                && e.after.id.as_ref() == Some(&id)
        };
        let own = self
            .journal()?
            .iter()
            .rfind(made)
            .is_some_and(|e| e.who.same(&self.actor));
        Ok((!own).then(|| "the commit was made by someone else".to_owned()))
    }

    fn perform(
        &self,
        plan: &Plan,
        done: &mut Done,
        watch: &mut dyn FnMut(UndoStep),
    ) -> Result<(), GitError> {
        for path in order(&plan.files_from, &plan.files_to) {
            watch(UndoStep::File);
            let (from, to) = (plan.files_from[path].1, plan.files_to[path].1);
            self.set_file(path, from, to, plan.either)?;
            done.files.push(path.clone());
        }
        watch(UndoStep::Index);
        done.index = self.set_index(&plan.files_from, &plan.files_to, plan.either)?;
        if let Some((from, to)) = &plan.stash {
            watch(UndoStep::Stash);
            self.set_stash(from, to, plan.either)?;
            done.stash = true;
        }
        if let Some((name, keys)) = plan.settings() {
            watch(UndoStep::Settings);
            // Noted first: also a part of them is taken back.
            done.settings = true;
            self.set_settings(name, keys, !plan.deletes())?;
        }
        if plan.from.moves_to(&plan.to) {
            watch(UndoStep::Head);
            if !(plan.either && !self.head_state()?.moves_to(&plan.to)) {
                self.set_head(&plan.from, &plan.to)?;
                done.head = true;
            }
        }
        watch(UndoStep::References);
        self.set_refs(plan)
    }

    fn put_back(&self, plan: &Plan, done: &Done) -> Result<(), GitError> {
        if done.head {
            self.set_head(&plan.to, &plan.from)?;
        }
        if let Some((name, keys)) = plan.settings().filter(|_| done.settings) {
            self.set_settings(name, keys, plan.deletes())?;
        }
        if let Some((from, to)) = plan.stash.as_ref().filter(|_| done.stash) {
            self.set_stash(to, from, false)?;
        }
        if done.index {
            self.set_index(&plan.files_to, &plan.files_from, false)?;
        }
        let back = |p: &&String| done.files.contains(p);
        for path in order(&plan.files_to, &plan.files_from).filter(back) {
            let (from, to) = (plan.files_to[path].1, plan.files_from[path].1);
            self.set_file(path, from, to, false)?;
        }
        Ok(())
    }

    fn set_settings(
        &self,
        name: &str,
        keys: &[(String, String)],
        present: bool,
    ) -> Result<(), GitError> {
        let now = self.branch_settings(name)?;
        if !now.is_empty() && (!present || now != keys) {
            let section = format!("branch.{name}");
            self.plumbing(
                &["config", "--local", "--remove-section", &section],
                &[],
                b"",
            )?;
        } else if now == keys {
            return Ok(());
        }
        for (key, value) in keys.iter().filter(|_| present) {
            self.plumbing(&["config", "--local", "--add", key, value], &[], b"")?;
        }
        Ok(())
    }

    fn set_head(&self, from: &HeadState, to: &HeadState) -> Result<(), GitError> {
        let name = |h: &HeadState| match &h.branch {
            Some(b) => branch(b).to_owned(),
            None => h.id.clone().unwrap_or_default(),
        };
        let message = format!("checkout: moving from {} to {}", name(from), name(to));
        self.repo
            .edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        mode: RefLog::AndReference,
                        force_create_reflog: false,
                        message: message.as_str().into(),
                    },
                    expected: PreviousValue::MustExistAndMatch(from.target()?),
                    new: to.target()?,
                },
                name: "HEAD".try_into().map_err(git)?,
                deref: false,
            })
            .map_err(git)?;
        if to.branch.is_some() {
            let id = |h: &HeadState| h.id.as_deref().map(object_id).transpose();
            self.log_checkout(id(from)?, id(to)?, &message)?;
        }
        Ok(())
    }

    /// Moves all references of the plan in one transaction, each from its expected value.
    fn set_refs(&self, plan: &Plan) -> Result<(), GitError> {
        let mut input = String::new();
        for r in &plan.refs {
            let now = self.value_of(&r.name)?;
            if plan.either && now == r.new {
                continue;
            }
            input += &match (&r.new, &r.old) {
                (Some(new), Some(old)) => format!("update {} {new} {old}\n", r.name),
                (Some(new), None) => format!("create {} {new}\n", r.name),
                (None, Some(old)) => format!("delete {} {old}\n", r.name),
                (None, None) => continue,
            };
        }
        if let (true, Some(name), Some(id)) =
            (plan.from.moves_to(&plan.to), &plan.to.branch, &plan.to.id)
            && !plan.refs.iter().any(|r| r.name == *name)
        {
            input += &format!("verify {name} {id}\n");
        }
        if input.is_empty() {
            return Ok(());
        }
        let what = if plan.redo { "redo" } else { "undo" };
        let message = format!(
            "{what}: entry {} of the Ferris IDEA journal",
            plan.target.id
        );
        let no_hooks = format!("core.hooksPath={NO_HOOKS}");
        self.plumbing(
            &["-c", &no_hooks, "update-ref", "-m", &message, "--stdin"],
            &[],
            input.as_bytes(),
        )
        .map(drop)
    }
}

impl Plan {
    /// The branch whose settings go or come back with it.
    fn settings(&self) -> Option<(&str, &[(String, String)])> {
        let r = self
            .refs
            .first()
            .filter(|_| !self.target.settings.is_empty())?;
        Some((branch(&r.name), &self.target.settings))
    }

    fn deletes(&self) -> bool {
        self.target.action == JournalAction::DeleteBranch && self.redo
    }
}

impl Actor {
    /// Whether both are the person, or the same agent in the same session.
    pub fn same(&self, other: &Actor) -> bool {
        let both = self.agent == other.agent && self.session == other.session;
        both && (self.agent.is_none() || self.session.is_some())
    }
}
