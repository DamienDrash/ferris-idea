//! Journal entries for actions Git itself carries out (`SPEC-0389` behaviours 19, 20 and 22):
//! reset, merge, rebase, cherry-pick, revert, stash and pull.
//!
//! Which files such an action touches is known only afterwards. So every path it can reach is
//! read before it, and what differs after it is the entry. A path that changed without having
//! been read makes the entry one that cannot be undone, with the reason. An action that stops on
//! conflicts is noted next to Git's own state and becomes one entry when it is through.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::git::{GitError, Repo, git};
use crate::index_swap::Scratch;
use crate::journal::{Actor, Files, HeadState, JournalAction, RefMove, StashMove, object_id};
use crate::ops::Operation;
use crate::undo::refuse;

/// Untracked files an action takes away are kept up to this size in total.
const MAX_UNTRACKED: u64 = 50 * 1024 * 1024;
const SUBMODULE: u32 = 0o160_000;

/// Which local changes an action can touch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Local {
    /// None: Git refuses the action rather than touching one.
    #[default]
    None,
    /// Those of tracked files.
    Tracked,
    /// Untracked files too.
    All,
}

/// What an action can touch.
#[derive(Debug, Default)]
pub(crate) struct Reach {
    /// Pairs of commits; the paths that differ between them.
    between: Vec<(String, String)>,
    /// `base..tip`: the paths each of these commits changes.
    commits: Option<(String, String)>,
    /// Names of branches it can move beside the one checked out.
    branches: Vec<String>,
    local: Local,
}

impl Reach {
    /// The local changes alone.
    pub(crate) fn of(local: Local) -> Self {
        Self::default().with(local)
    }

    /// The local changes too.
    pub(crate) fn with(self, local: Local) -> Self {
        Self { local, ..self }
    }
}

/// An action that began, with the state before it.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Begun {
    action: JournalAction,
    who: Actor,
    head: HeadState,
    refs: Vec<(String, Option<String>)>,
    stash: Option<String>,
    paths: BTreeSet<String>,
    no_undo: Option<String>,
    /// While it waits: the files before it, and Git's state it belongs to.
    snapshot: Option<String>,
    mark: String,
    #[serde(skip)]
    files: Files,
    /// Another operation was already waiting: this one is not what waits after it.
    #[serde(skip)]
    beside: bool,
}

fn names(out: &[u8]) -> impl Iterator<Item = String> {
    out.split(|b| *b == 0)
        .map(|n| {
            String::from_utf8_lossy(n)
                .trim_start_matches('\n')
                .to_owned()
        })
        .filter(|n| !n.is_empty() && !n.ends_with('/'))
}

impl Repo {
    fn commit_of(&self, rev: &str) -> Result<String, GitError> {
        let found = self.repo.rev_parse_single(rev).map_err(git)?;
        let commit = found.object().map_err(git)?.peel_to_commit();
        Ok(commit.map_err(git)?.id.to_string())
    }

    /// What moving to `rev` can touch.
    pub(crate) fn reach_of_move(&self, rev: &str) -> Result<Reach, GitError> {
        Ok(Reach {
            between: vec![("HEAD".into(), self.commit_of(rev)?)],
            ..Reach::default()
        })
    }

    /// What joining `rev` into HEAD can touch, also where a file has another name here.
    pub(crate) fn reach_of_merge(&self, rev: &str) -> Result<Reach, GitError> {
        let theirs = self.commit_of(rev)?;
        let mut reach = self.reach_of_move(&theirs)?;
        if let Some(base) = self.base(&self.commit_of("HEAD")?, &theirs)? {
            reach.between.push((base.clone(), "HEAD".into()));
            reach.between.push((base, theirs));
        }
        Ok(reach)
    }

    /// What applying or taking back the change of `rev` can touch.
    pub(crate) fn reach_of_change(&self, rev: &str) -> Result<Reach, GitError> {
        let id = self.commit_of(rev)?;
        let mut between = vec![(id.clone(), "HEAD".into())];
        if let Ok(parent) = self.commit_of(&format!("{id}^")) {
            between.push((parent, id));
        }
        Ok(Reach {
            between,
            ..Reach::default()
        })
    }

    /// What replaying `tip` onto `onto` can touch.
    pub(crate) fn reach_of_rebase(&self, onto: &str, tip: &str) -> Result<Reach, GitError> {
        let (onto, id) = (self.commit_of(onto)?, self.commit_of(tip)?);
        let mut reach = self.reach_of_move(&onto)?;
        reach.between.push(("HEAD".into(), id.clone()));
        reach.local = Local::Tracked;
        if tip != "HEAD" {
            reach.branches.push(format!("refs/heads/{tip}"));
        }
        let Some(base) = self.base(&onto, &id)? else {
            return Ok(reach);
        };
        let config = self.repo.config_snapshot();
        if config.boolean("rebase.updateRefs") == Some(true) {
            // Git moves every other branch that points into the replayed commits along.
            let list = format!("{base}..{id}");
            let own = self.plumbing(&["rev-list", &list], &[], b"")?;
            let own = String::from_utf8_lossy(&own).into_owned();
            let own: BTreeSet<&str> = own.lines().collect();
            let format = "--format=%(objectname) %(refname)";
            let all = self.plumbing(&["for-each-ref", format, "refs/heads"], &[], b"")?;
            let all = String::from_utf8_lossy(&all).into_owned();
            let all = all.lines().filter_map(|l| l.split_once(' '));
            let moved = all.filter(|(id, _)| own.contains(id));
            reach
                .branches
                .extend(moved.map(|(_, name)| name.to_owned()));
        }
        reach.between.push((base.clone(), onto));
        reach.commits = Some((base, id));
        Ok(reach)
    }

    /// What bringing back stash `rev` can touch.
    pub(crate) fn reach_of_stash(&self, rev: &str) -> Result<Reach, GitError> {
        let mut reach = self.reach_of_change(rev)?;
        reach.local = Local::Tracked;
        let base = self.commit_of(&format!("{rev}^1"))?;
        reach.between.push((base, "HEAD".into()));
        if let Ok(untracked) = self.commit_of(&format!("{rev}^3")) {
            let empty = gix::ObjectId::empty_tree(self.repo.object_hash());
            reach.between.push((empty.to_string(), untracked));
        }
        Ok(reach)
    }

    fn base(&self, a: &str, b: &str) -> Result<Option<String>, GitError> {
        let found = self.repo.merge_base(object_id(a)?, object_id(b)?).ok();
        let found = found.flatten();
        Ok(found.map(|id| id.to_string()))
    }

    fn reached(&self, reach: &Reach) -> Result<BTreeSet<String>, GitError> {
        let mut paths = BTreeSet::new();
        let diff = ["diff", "--name-only", "--no-renames", "-z"];
        for (a, b) in &reach.between {
            let out = self.plumbing(&[&diff[..], &[a, b, "--"]].concat(), &[], b"")?;
            paths.extend(names(&out));
        }
        if let Some((base, tip)) = &reach.commits {
            let list = format!("{base}..{tip}");
            let log = [
                "log",
                "--format=",
                "--name-only",
                "--no-renames",
                "-m",
                "-z",
            ];
            let out = self.plumbing(&[&log[..], &[&list, "--"]].concat(), &[], b"")?;
            paths.extend(names(&out));
        }
        if reach.local != Local::None {
            // Staged, unstaged, and staged but taken back in the working file.
            for more in [&["--cached", "HEAD"][..], &["HEAD"], &[]] {
                let out = self.plumbing(&[&diff[..], more, &["--"]].concat(), &[], b"")?;
                paths.extend(names(&out));
            }
        }
        if reach.local == Local::All {
            let list = ["ls-files", "--others", "--exclude-standard", "-z"];
            let root = self.dir()?;
            let mut size = 0;
            for name in names(&self.plumbing(&list, &[], b"")?) {
                size += root.join(&name).symlink_metadata().map_or(0, |m| m.len());
                paths.insert(name);
            }
            if size > MAX_UNTRACKED {
                return refuse("the untracked files are larger than 50 MiB in total");
            }
        }
        Ok(paths)
    }

    /// Runs an action and records what it moved; nothing is recorded when it moved nothing.
    pub(crate) fn journaled<T>(
        &self,
        action: JournalAction,
        reach: Result<Reach, GitError>,
        run: impl FnOnce() -> Result<T, GitError>,
    ) -> Result<T, GitError> {
        // Refused before the journal keeps anything (`SPEC-0278` v6 behaviour 5b).
        self.may_change()?;
        let begun = self.begin(action, reach);
        let done = run();
        if let Ok(begun) = begun {
            self.finish(begun);
        }
        done
    }

    /// Goes on with the operation that waits, or aborts it: one entry with its beginning.
    pub(crate) fn journaled_on<T>(
        &self,
        abort: bool,
        run: impl FnOnce() -> Result<T, GitError>,
    ) -> Result<T, GitError> {
        self.may_change()?;
        let action = match self.operation_in_progress() {
            Some(Operation::Rebase) => JournalAction::Rebase,
            Some(Operation::CherryPick) => JournalAction::CherryPick,
            _ => JournalAction::Merge,
        };
        let begun = self.waiting().or_else(|| {
            let mut begun = self.begin(action, Ok(Reach::default())).ok()?;
            begun.no_undo = Some("it was begun outside Ferris IDEA".into());
            begun.beside = false;
            Some(begun)
        });
        // An abort is no action of its own: only what it did not put back is worth an entry.
        let begun = begun.filter(|b| !abort || b.snapshot.is_some());
        let done = run();
        if let Some(begun) = begun {
            self.finish(begun);
        }
        done
    }

    fn begin(
        &self,
        action: JournalAction,
        reach: Result<Reach, GitError>,
    ) -> Result<Begun, GitError> {
        let head = self.head_state()?;
        let mut begun = Begun {
            action,
            who: self.actor.clone(),
            refs: Vec::new(),
            stash: self.stash_log()?,
            paths: BTreeSet::new(),
            no_undo: None,
            snapshot: None,
            mark: String::new(),
            files: Files::new(),
            beside: self.operation_in_progress().is_some(),
            head,
        };
        let mut branches: BTreeSet<String> = begun.head.branch.iter().cloned().collect();
        let read = reach.and_then(|reach| {
            begun.paths = self.reached(&reach)?;
            branches.extend(reach.branches);
            begun.files = self.files_now(&mut begun.paths.iter(), true)?;
            Ok(())
        });
        if let Err(e) = read {
            begun.no_undo = Some(format!("the files before it could not be kept: {e}"));
        }
        for name in branches {
            let value = self.value_of(&name)?;
            begun.refs.push((name, value));
        }
        Ok(begun)
    }

    fn finish(&self, begun: Begun) {
        if self.operation_in_progress().is_some() && !begun.beside {
            // Without the note the entry is missing in the end; the operation goes on.
            let _ = self.note_waiting(begun);
        } else {
            let _ = std::fs::remove_file(self.waiting_file());
            let _ = self.record_moved(begun);
        }
    }

    fn record_moved(&self, begun: Begun) -> Result<(), GitError> {
        let after = self.head_state()?;
        let mut refs = Vec::new();
        for (name, old) in begun.refs {
            let new = self.value_of(&name)?;
            if new != old {
                refs.push(RefMove { name, old, new });
            }
        }
        let mut entry = self.new_entry(begun.action, begun.head, after, refs);
        if begun.who != self.actor {
            // Two worked on it: it is nobody's own but the person's.
            entry.who = Actor::default();
        }
        let stash = self.stash_log()?;
        if stash != begun.stash {
            entry.stash = Some(StashMove {
                before: begun.stash,
                after: stash,
            });
        }
        let mut no_undo = begun.no_undo;
        let files = match self.moved_files(&begun.files, &entry.before, &entry.after) {
            Ok(files) => files,
            Err(e) => {
                no_undo = no_undo.or(Some(e.to_string()));
                Default::default()
            }
        };
        let still = entry.before == entry.after && entry.refs.is_empty();
        if still && entry.stash.is_none() && files.0.is_empty() && no_undo.is_none() {
            return Ok(());
        }
        if still && entry.stash.is_none() && begun.beside {
            return Ok(());
        }
        self.keep(&mut entry, Some(&files));
        entry.no_undo = no_undo.or(entry.no_undo);
        self.record(entry);
        Ok(())
    }

    /// Of the files read before an action those that differ after it, on both sides.
    fn moved_files(
        &self,
        before: &Files,
        from: &HeadState,
        to: &HeadState,
    ) -> Result<(Files, Files), GitError> {
        if let (Some(a), Some(b)) = (&from.id, &to.id)
            && a != b
        {
            let args = ["diff", "--name-only", "--no-renames", "-z", a, b, "--"];
            let out = self.plumbing(&args, &[], b"")?;
            if let Some(path) = names(&out).find(|p| !before.contains_key(p)) {
                return refuse(format!("{path} was not kept before it"));
            }
        }
        let now = self.files_now(&mut before.keys(), false)?;
        let moved: BTreeMap<_, _> = before
            .iter()
            .filter(|(path, state)| now[*path] != **state)
            .map(|(path, state)| (path.clone(), *state))
            .collect();
        let config = self.repo.config_snapshot();
        let ignores_case = config.boolean("core.ignoreCase") == Some(true);
        let mut lower = BTreeSet::new();
        for (path, (index, _)) in &moved {
            let entries = [*index, now[path].0];
            if entries.iter().flatten().any(|(mode, _)| *mode == SUBMODULE) {
                return refuse(format!("{path} is a repository"));
            }
            if ignores_case && !lower.insert(path.to_lowercase()) {
                return refuse(format!("{path} only changed between upper and lower case"));
            }
        }
        // Read again to keep the text: what changed in between is the state after it too.
        let after = self.files_now(&mut moved.keys(), true)?;
        Ok((moved, after))
    }

    fn waiting_file(&self) -> PathBuf {
        self.git_dir().join("ferris-idea").join("operation.json")
    }

    /// What tells one stopped operation from every other: Git's own note of it, and its time.
    fn mark(&self) -> Option<String> {
        let dir = self.git_dir();
        let notes = [
            "rebase-merge/orig-head",
            "rebase-apply/orig-head",
            "CHERRY_PICK_HEAD",
            "MERGE_HEAD",
        ];
        notes.iter().find_map(|note| {
            let file = dir.join(note);
            let text = std::fs::read_to_string(&file).ok()?;
            let time = file.metadata().and_then(|m| m.modified()).ok()?;
            Some(format!("{note} {} {time:?}", text.trim()))
        })
    }

    fn note_waiting(&self, mut begun: Begun) -> Result<(), GitError> {
        begun.mark = self.mark().unwrap_or_default();
        if begun.snapshot.is_none() {
            let sides = (std::mem::take(&mut begun.files), Files::new());
            let id = self.write_snapshot(&sides, &BTreeSet::new(), None)?;
            begun.snapshot = Some(id.to_string());
        }
        let copy: Scratch = self.scratch("operation")?;
        let text = serde_json::to_vec(&begun).map_err(git)?;
        std::fs::write(&copy.0, text).map_err(git)?;
        std::fs::rename(&copy.0, self.waiting_file()).map_err(git)
    }

    /// The noted beginning of the operation that waits now.
    fn waiting(&self) -> Option<Begun> {
        let text = std::fs::read(self.waiting_file()).ok()?;
        let mut begun: Begun = serde_json::from_slice(&text).ok()?;
        if self.mark()? != begun.mark {
            return None;
        }
        match self.read_snapshot(begun.snapshot.as_deref()?) {
            Ok((mut files, _)) => {
                for path in &begun.paths {
                    files.entry(path.clone()).or_default();
                }
                begun.files = files;
            }
            Err(e) => begun.no_undo = Some(format!("the files before it are gone: {e}")),
        }
        Some(begun)
    }

    fn stash_file(&self) -> PathBuf {
        let common = self.repo.common_dir();
        common.join("logs").join("refs").join("stash")
    }

    /// The stash list as Git keeps it, as the id of its text; `None` while it is empty.
    pub(crate) fn stash_log(&self) -> Result<Option<String>, GitError> {
        match std::fs::read(self.stash_file()) {
            Ok(text) if text.is_empty() => Ok(None),
            Ok(text) => {
                let id = self.repo.write_blob(&text).map_err(git)?;
                Ok(Some(id.to_string()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(git(e)),
        }
    }

    /// The commits a stash list of [`Self::stash_log`] names, newest first.
    pub(crate) fn stashes_in(&self, log: &Option<String>) -> Result<Vec<String>, GitError> {
        let Some(id) = log else { return Ok(Vec::new()) };
        let text = self.repo.find_object(object_id(id)?).map_err(git)?;
        let text = String::from_utf8_lossy(&text.data).into_owned();
        let ids = text.lines().rev().filter_map(|l| l.split(' ').nth(1));
        Ok(ids.map(str::to_owned).collect())
    }

    /// Replaces the stash list `from` by `to`, under the lock Git takes for it.
    pub(crate) fn set_stash(
        &self,
        from: &Option<String>,
        to: &Option<String>,
        either: bool,
    ) -> Result<(), GitError> {
        let common = std::path::absolute(self.repo.common_dir()).map_err(git)?;
        let (file, log) = (common.join("refs/stash"), self.stash_file());
        std::fs::create_dir_all(common.join("refs")).map_err(git)?;
        let lock = common.join("refs/stash.lock");
        let held = std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(&lock)
            .map_err(|e| GitError::Rejected(format!("the stash is in use ({e})")))?;
        drop(held);
        let lock = Scratch(lock);
        let now = self.stash_log()?;
        if now != *from && !(either && now == *to) {
            return refuse("the stash changed meanwhile");
        }
        let top = self.stashes_in(to)?.into_iter().next();
        let Some(top) = top else {
            // Only Git takes a packed reference away; it compares the value, and drops the list.
            let Some(old) = self.stashes_in(&now)?.into_iter().next() else {
                return Ok(());
            };
            drop(lock);
            let args = ["update-ref", "-d", "refs/stash", &old];
            return self.plumbing(&args, &[], b"").map(drop);
        };
        let id = object_id(to.as_deref().unwrap_or_default())?;
        let text = self.repo.find_object(id).map_err(git)?.data.clone();
        if let Some(folder) = log.parent() {
            std::fs::create_dir_all(folder).map_err(git)?;
        }
        let copy = Scratch(log.with_extension("ferris-idea.tmp"));
        std::fs::write(&copy.0, text).map_err(git)?;
        std::fs::rename(&copy.0, &log).map_err(git)?;
        std::fs::write(&lock.0, format!("{top}\n")).map_err(git)?;
        std::fs::rename(&lock.0, &file).map_err(git)
    }
}
