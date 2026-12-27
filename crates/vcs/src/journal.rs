//! The journal of Git actions (`SPEC-0389` behaviours 19 and 20): what an action moved, who did
//! it, and a snapshot of the files it touched, so that [`crate::undo`] can take it back exactly.
//!
//! One line of JSON per entry in the common Git folder; a later line with the same id replaces
//! the earlier one. A snapshot is a commit kept by one reference: its tree holds the touched
//! paths under `before/index`, `before/work`, `after/index` and `after/work`, working files with
//! their own bytes; its parents are commits only the action's old references held.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gix::index::entry::Mode;
use gix::object::tree::EntryKind;
use serde::{Deserialize, Serialize};

use crate::change_set::now_ms;
use crate::git::{GitError, Repo, flat_tree, git};
use crate::index_swap::{Entry, Scratch};

/// Entries the journal keeps.
pub const JOURNAL_ENTRIES: usize = 1000;
/// How long an entry is kept, in milliseconds.
const KEPT_MS: u64 = 30 * 24 * 60 * 60 * 1000;
/// More of the file is never read; what stands before is dropped with the next entry.
const MAX_JOURNAL: u64 = 16 * 1024 * 1024;
/// How long another process that writes the journal is waited for.
const LOCK_WAIT: Duration = Duration::from_secs(10);
/// Where the snapshots are kept.
pub(crate) const SNAPSHOTS: &str = "refs/ferris-idea/undo/";

/// Who did something: the person, or an agent with what is known of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Actor {
    /// Name of the agent; `None` for the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The agent's session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The agent's model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The task it works on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

/// What was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JournalAction {
    /// A new commit.
    Commit,
    /// The last commit replaced.
    Amend,
    /// Another branch checked out.
    Switch,
    /// A branch created.
    CreateBranch,
    /// A branch deleted.
    DeleteBranch,
    /// Lines of a file discarded.
    Discard,
    /// The branch moved to another commit.
    Reset,
    /// Another branch merged.
    Merge,
    /// Commits replayed, dropped or reworded.
    Rebase,
    /// A commit's change applied again.
    CherryPick,
    /// A commit's change taken back by a new commit.
    Revert,
    /// The remote's commits taken over.
    Pull,
    /// Local changes put into the stash.
    StashPush,
    /// Stashed changes brought back.
    StashApply,
    /// A stash deleted.
    StashDrop,
    /// An earlier entry taken back.
    Undo,
    /// An undone entry made again.
    Redo,
    /// Something a newer version wrote.
    #[serde(other)]
    Unknown,
}

/// How far an entry's action came.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EntryState {
    /// Begun; still so after its process ended, it was interrupted.
    Started,
    /// Complete.
    Done,
    /// Put back after a failure; nothing changed.
    Cancelled,
}

/// A reference and its values; `None` where it did not exist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefMove {
    /// Full name.
    pub name: String,
    /// The value before.
    pub old: Option<String>,
    /// The value after.
    pub new: Option<String>,
}

/// The stash list and what became of it: ids of its text, `None` for an empty one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashMove {
    /// The list before.
    pub before: Option<String>,
    /// The list after.
    pub after: Option<String>,
}

/// Where HEAD is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadState {
    /// Full name of the branch; `None` while detached.
    pub branch: Option<String>,
    /// The commit; `None` on a branch without one.
    pub id: Option<String>,
}

/// One action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// Its number, growing.
    pub id: u64,
    /// When, in milliseconds since the epoch.
    pub time: u64,
    /// What.
    pub action: JournalAction,
    /// How far it came.
    pub state: EntryState,
    /// By whom.
    #[serde(default)]
    pub who: Actor,
    /// The worktree's Git folder below the common one; empty for the main working tree.
    #[serde(default)]
    pub worktree: String,
    /// The references it moved.
    #[serde(default)]
    pub refs: Vec<RefMove>,
    /// HEAD before it.
    pub before: HeadState,
    /// HEAD after it.
    pub after: HeadState,
    /// The commit that holds the files it touched and the commits it cut off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
    /// The stash list, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stash: Option<StashMove>,
    /// The entry an undo or redo is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<u64>,
    /// The settings `branch.<name>.*` that went with a deleted branch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<(String, String)>,
    /// Why it can never be undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_undo: Option<String>,
}

/// Index entry and working file of the touched paths; the working file by the id of its bytes.
pub(crate) type Files = BTreeMap<String, (Option<Entry>, Option<Entry>)>;

/// The journal, held against every other process of Ferris IDEA until it is dropped.
pub(crate) struct Journal<'a> {
    repo: &'a Repo,
    _lock: std::fs::File,
    pub(crate) entries: BTreeMap<u64, JournalEntry>,
    whole: bool,
}

impl Repo {
    /// Names who acts through this value from now on; the person unless set.
    pub fn set_actor(&mut self, actor: Actor) {
        self.actor = actor;
    }

    fn journal_file(&self) -> Result<PathBuf, GitError> {
        let common = std::path::absolute(self.repo.common_dir()).map_err(git)?;
        Ok(common.join("ferris-idea").join("journal.jsonl"))
    }

    /// The recorded actions, oldest first; lines nobody can read are left out.
    pub fn journal(&self) -> Result<Vec<JournalEntry>, GitError> {
        Ok(read(&self.journal_file()?)?.0.into_values().collect())
    }

    pub(crate) fn open_journal(&self) -> Result<Journal<'_>, GitError> {
        let file = self.journal_file()?;
        std::fs::create_dir_all(file.with_file_name("")).map_err(git)?;
        let lock = std::fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(file.with_file_name("journal.lock"))
            .map_err(git)?;
        let started = Instant::now();
        // The lock goes with the process, also with a killed one.
        while let Err(e) = lock.try_lock() {
            match e {
                std::fs::TryLockError::WouldBlock if started.elapsed() < LOCK_WAIT => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                std::fs::TryLockError::WouldBlock => {
                    return Err(GitError::Rejected(
                        "another undo or Git action is still running; nothing was changed".into(),
                    ));
                }
                std::fs::TryLockError::Error(e) => return Err(git(e)),
            }
        }
        let (entries, whole) = read(&file)?;
        Ok(Journal {
            repo: self,
            _lock: lock,
            entries,
            whole,
        })
    }

    /// Name of this worktree's Git folder in the journal.
    pub(crate) fn worktree_name(&self) -> String {
        let dir = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let (own, common) = (dir(self.git_dir()), dir(self.repo.common_dir()));
        let below = own.strip_prefix(&common).unwrap_or(&own);
        below.to_string_lossy().replace('\\', "/")
    }

    pub(crate) fn head_state(&self) -> Result<HeadState, GitError> {
        let head = self.repo.head().map_err(git)?;
        Ok(HeadState {
            branch: head.referent_name().map(|n| n.as_bstr().to_string()),
            id: head.id().map(|id| id.to_string()),
        })
    }

    /// An entry of this actor in this worktree, from now; its number comes with writing it.
    pub(crate) fn new_entry(
        &self,
        action: JournalAction,
        before: HeadState,
        after: HeadState,
        refs: Vec<RefMove>,
    ) -> JournalEntry {
        JournalEntry {
            id: 0,
            time: now_ms(),
            action,
            state: EntryState::Done,
            who: self.actor.clone(),
            worktree: self.worktree_name(),
            refs,
            before,
            after,
            snapshot: None,
            stash: None,
            of: None,
            settings: Vec::new(),
            no_undo: None,
        }
    }

    /// Records a finished action. The action stays finished when that fails: the entry is then
    /// missing, and undo of older ones is refused because the references moved on.
    pub(crate) fn record(&self, entry: JournalEntry) {
        let _ = self.open_journal().and_then(|mut j| j.write(entry));
    }

    /// Records that HEAD's branch, or a detached HEAD, moved from `before` to commit `new`.
    pub(crate) fn record_commit(&self, before: HeadState, new: gix::ObjectId, amend: bool) {
        let after = HeadState {
            branch: before.branch.clone(),
            id: Some(new.to_string()),
        };
        let refs = before.branch.iter().map(|name| RefMove {
            name: name.clone(),
            old: before.id.clone(),
            new: after.id.clone(),
        });
        let refs = refs.collect();
        let mut entry = if amend {
            self.new_entry(JournalAction::Amend, before, after, refs)
        } else {
            self.new_entry(JournalAction::Commit, before, after, refs)
        };
        if amend {
            self.keep(&mut entry, None);
        }
        self.record(entry);
    }

    /// Records a switch of branches with the touched files before and after it.
    pub(crate) fn record_switch(&self, before: HeadState, files: Result<(Files, Files), GitError>) {
        let Ok(after) = self.head_state() else { return };
        let mut entry = self.new_entry(JournalAction::Switch, before, after, Vec::new());
        match files {
            Ok((old, new)) if old.is_empty() && new.is_empty() => {}
            Ok(files) => self.keep(&mut entry, Some(&files)),
            Err(e) => entry.no_undo = Some(format!("the files before it could not be kept: {e}")),
        }
        self.record(entry);
    }

    /// Records a created (`old` is `None`) or deleted branch.
    pub(crate) fn record_branch(
        &self,
        name: &str,
        old: Option<String>,
        new: Option<String>,
        settings: Vec<(String, String)>,
    ) {
        let Ok(head) = self.head_state() else { return };
        let action = match new {
            Some(_) => JournalAction::CreateBranch,
            None => JournalAction::DeleteBranch,
        };
        let name = format!("refs/heads/{name}");
        let refs = vec![RefMove { name, old, new }];
        let mut entry = self.new_entry(action, head.clone(), head, refs);
        if settings.iter().any(|(_, value)| value.contains("://")) {
            entry.no_undo = Some(
                "its settings name an address, which may hold a password and is not kept".into(),
            );
        } else {
            entry.settings = settings;
        }
        if action == JournalAction::DeleteBranch {
            self.keep(&mut entry, None);
        }
        self.record(entry);
    }

    /// The settings `branch.<name>.*` of this repository.
    pub(crate) fn branch_settings(&self, name: &str) -> Result<Vec<(String, String)>, GitError> {
        let out = self.plumbing(&["config", "--local", "-z", "--list"], &[], b"")?;
        let prefix = format!("branch.{name}.");
        Ok(String::from_utf8_lossy(&out)
            .split('\0')
            .map(|l| l.split_once('\n').unwrap_or((l, "true")))
            .filter(|(k, _)| k.strip_prefix(&prefix).is_some_and(|k| !k.contains('.')))
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect())
    }

    /// Puts a snapshot of `files` and of the commits the entry cuts off into the object store.
    pub(crate) fn keep(&self, entry: &mut JournalEntry, files: Option<&(Files, Files)>) {
        let mut cut: BTreeSet<&String> = entry.refs.iter().filter_map(|r| r.old.as_ref()).collect();
        if entry.before.branch.is_none() {
            cut.extend(entry.before.id.as_ref());
        }
        if entry.of.is_some() {
            // An interrupted undo is finished in either direction: both sides stay.
            cut.extend(entry.refs.iter().filter_map(|r| r.new.as_ref()));
        }
        let nothing = Default::default();
        let stashes = |log| self.stashes_in(log).unwrap_or_default();
        let lists = entry.stash.as_ref();
        let lists = lists.map(|s| (stashes(&s.before), stashes(&s.after)));
        if let Some((old, new)) = &lists {
            cut.extend(old.iter().filter(|id| !new.contains(id)));
            cut.extend(new.iter().filter(|id| !old.contains(id)));
        }
        let stash = entry.stash.as_ref();
        match self.write_snapshot(files.unwrap_or(&nothing), &cut, stash) {
            Ok(id) => entry.snapshot = Some(id.to_string()),
            Err(e) => entry.no_undo = Some(format!("its snapshot could not be written: {e}")),
        }
    }

    pub(crate) fn write_snapshot(
        &self,
        (before, after): &(Files, Files),
        parents: &BTreeSet<&String>,
        stash: Option<&StashMove>,
    ) -> Result<gix::ObjectId, GitError> {
        let empty = gix::ObjectId::empty_tree(self.repo.object_hash());
        let mut tree = self.repo.edit_tree(empty).map_err(git)?;
        for (side, files) in [("before", before), ("after", after)] {
            for (path, (index, work)) in files {
                for (part, entry) in [("index", index), ("work", work)] {
                    let Some((mode, id)) = entry else { continue };
                    let kind = gix::objs::tree::EntryMode::try_from(*mode)
                        .map_err(|m| GitError::Git(format!("unknown file mode {m:o}")))?
                        .kind();
                    tree.upsert(format!("{side}/{part}/{path}"), kind, *id)
                        .map_err(git)?;
                }
            }
        }
        if let Some(stash) = stash {
            for (side, log) in [("before", &stash.before), ("after", &stash.after)] {
                let Some(id) = log else { continue };
                let kind = gix::object::tree::EntryKind::Blob;
                tree.upsert(format!("stash/{side}"), kind, object_id(id)?)
                    .map_err(git)?;
            }
        }
        let who = gix::actor::Signature {
            name: "Ferris IDEA".into(),
            email: "undo@ferris-idea.invalid".into(),
            time: gix::date::Time::now_utc(),
        };
        let parents = parents.iter().map(|id| object_id(id));
        let commit = gix::objs::Commit {
            tree: tree.write().map_err(git)?.detach(),
            parents: parents.collect::<Result<_, _>>()?,
            author: who.clone(),
            committer: who,
            encoding: None,
            message: "Kept by Ferris IDEA for undo".into(),
            extra_headers: Vec::new(),
        };
        Ok(self.repo.write_object(&commit).map_err(git)?.detach())
    }

    /// The touched files before and after the action of a snapshot.
    pub(crate) fn read_snapshot(&self, id: &str) -> Result<(Files, Files), GitError> {
        let commit = self.repo.find_commit(object_id(id)?).map_err(git)?;
        let mut sides = [Files::new(), Files::new()];
        for (name, (id, kind)) in flat_tree(&self.repo, commit.tree_id().map_err(git)?.detach())? {
            let mut parts = name.splitn(3, '/');
            let (Some(side), Some(part), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let entry = (
                u32::from(gix::objs::tree::EntryMode::from(kind).value()),
                id,
            );
            for (i, files) in sides.iter_mut().enumerate() {
                // A path missing on one side is missing there, not unknown.
                let states = files.entry(path.to_owned()).or_default();
                if (i == 0) == (side == "before") {
                    *(if part == "index" {
                        &mut states.0
                    } else {
                        &mut states.1
                    }) = Some(entry);
                }
            }
        }
        let [before, after] = sides;
        Ok((before, after))
    }

    /// Whether the executable bit on disk means something here.
    fn trusts_mode(&self) -> bool {
        let config = self.repo.config_snapshot();
        cfg!(unix) && config.boolean("core.fileMode").unwrap_or(true)
    }

    /// Whether links are links on disk here. Where not, Git writes a link as a file that holds its
    /// target, and so does Ferris IDEA off Unix.
    fn trusts_links(&self) -> bool {
        let config = self.repo.config_snapshot();
        cfg!(unix) && config.boolean("core.symlinks").unwrap_or(true)
    }

    /// The mode Git knows `path` with: the index's, else HEAD's.
    pub(crate) fn known_mode(&self, path: &str) -> Result<Option<Mode>, GitError> {
        let index = self.repo.index_or_empty().map_err(git)?;
        Ok(match index.entry_by_path(path.into()) {
            Some(entry) => Some(entry.mode),
            None => self.head_entry(path).and_then(|(_, kind)| match kind {
                EntryKind::Link => Some(Mode::SYMLINK),
                EntryKind::BlobExecutable => Some(Mode::FILE_EXECUTABLE),
                EntryKind::Blob => Some(Mode::FILE),
                _ => None,
            }),
        })
    }

    /// The mode to store for a file `found` on disk with that mode and `known` to Git with this
    /// one, as `git add` decides: what the disk cannot say (`core.fileMode`, `core.symlinks`; on
    /// Windows neither) stays as it was, and a new file is then a plain one.
    pub(crate) fn recorded_mode(&self, found: Mode, known: Option<Mode>) -> Mode {
        if found == Mode::SYMLINK {
            return found;
        }
        match known {
            Some(Mode::SYMLINK) if !self.trusts_links() => Mode::SYMLINK,
            _ if self.trusts_mode() => found,
            Some(Mode::FILE_EXECUTABLE) => Mode::FILE_EXECUTABLE,
            _ => Mode::FILE,
        }
    }

    /// The mode a file written with `mode` is read back with.
    pub(crate) fn mode_on_disk(&self, mode: u32) -> u32 {
        match mode {
            0o100_755 if !self.trusts_mode() => 0o100_644,
            0o120_000 if !cfg!(unix) => 0o100_644,
            mode => mode,
        }
    }

    /// The working file at `path`; none where a folder stands.
    pub(crate) fn file_now(&self, path: &str) -> Result<Option<(u32, Vec<u8>)>, GitError> {
        if self.is_folder(path) {
            return Ok(None);
        }
        let found = self.work_file(path)?;
        Ok(found.map(|(mode, bytes)| (self.mode_on_disk(mode), bytes)))
    }

    /// Whether a folder, not a link to one, stands at `path` in the working tree.
    pub(crate) fn is_folder(&self, path: &str) -> bool {
        let file = self.dir().map(|root| root.join(path));
        file.is_ok_and(|f| f.is_dir() && !f.is_symlink())
    }

    /// Index entry and working file of `paths` now; with `store` the bytes of the files go into
    /// the object store too.
    pub(crate) fn files_now(
        &self,
        paths: &mut dyn Iterator<Item = &String>,
        store: bool,
    ) -> Result<Files, GitError> {
        let index = self.fresh_index()?;
        let mut out = Files::new();
        for path in paths {
            let work = match self.file_now(path)? {
                Some((mode, bytes)) if store => {
                    Some((mode, self.repo.write_blob(&bytes).map_err(git)?.detach()))
                }
                Some((mode, bytes)) => Some((mode, self.hash(&bytes)?)),
                None => None,
            };
            out.insert(path.clone(), (Self::entry_in(index.as_ref(), path)?, work));
        }
        Ok(out)
    }
}

impl Journal<'_> {
    /// Appends `entry` with the next number, or replaces the one with its number.
    pub(crate) fn write(&mut self, mut entry: JournalEntry) -> Result<u64, GitError> {
        if entry.id == 0 {
            entry.id = match self.entries.last_key_value() {
                Some((id, _)) => id + 1,
                // The snapshots of a lost journal are not written over.
                None => self.snapshots()?.last().map_or(1, |id| id + 1),
            };
        }
        let id = entry.id;
        if let Some(snapshot) = &entry.snapshot {
            self.repo
                .repo
                .reference(
                    format!("{SNAPSHOTS}{id}"),
                    object_id(snapshot)?,
                    gix::refs::transaction::PreviousValue::Any,
                    "kept for undo",
                )
                .map_err(git)?;
        }
        let file = self.repo.journal_file()?;
        let mut out = std::fs::File::options()
            .create(true)
            .read(true)
            .append(true)
            .open(&file)
            .map_err(git)?;
        let mut line = Vec::new();
        if ends_in_a_line(&mut out).map_err(git)? {
            line.push(b'\n');
        }
        line.extend(serde_json::to_vec(&entry).map_err(git)?);
        line.push(b'\n');
        out.write_all(&line).map_err(git)?;
        if entry.state == EntryState::Started {
            // What follows must find it after a crash of the machine too.
            out.sync_data().map_err(git)?;
        }
        self.entries.insert(id, entry);
        self.trim()?;
        Ok(id)
    }

    fn snapshots(&self) -> Result<BTreeSet<u64>, GitError> {
        let refs = self.repo.repo.references().map_err(git)?;
        Ok(refs
            .prefixed(SNAPSHOTS)
            .map_err(git)?
            .filter_map(Result::ok)
            .filter_map(|r| {
                r.name()
                    .shorten()
                    .to_string()
                    .rsplit('/')
                    .next()?
                    .parse()
                    .ok()
            })
            .collect())
    }

    /// Drops what is too old or too much, never the newest entry nor an interrupted one with the
    /// entry it is about; snapshots go with their entries.
    fn trim(&mut self) -> Result<(), GitError> {
        let old = now_ms().saturating_sub(KEPT_MS);
        let open = |e: &JournalEntry| e.state == EntryState::Started;
        let mut held: BTreeSet<u64> = self
            .entries
            .values()
            .filter(|e| open(e))
            .flat_map(|e| [e.id, e.of.unwrap_or(e.id)])
            .collect();
        held.extend(self.entries.last_key_value().map(|(id, _)| *id));
        let surplus = self.entries.len().saturating_sub(JOURNAL_ENTRIES);
        let dropped: BTreeSet<u64> = self
            .entries
            .values()
            .enumerate()
            .filter(|(n, e)| (*n < surplus || e.time < old) && !held.contains(&e.id))
            .map(|(_, e)| e.id)
            .collect();
        if dropped.is_empty() && self.whole {
            return Ok(());
        }
        self.entries.retain(|id, _| !dropped.contains(id));
        let mut text = Vec::new();
        for entry in self.entries.values() {
            text.extend(serde_json::to_vec(entry).map_err(git)?);
            text.push(b'\n');
        }
        let file = self.repo.journal_file()?;
        let copy = Scratch(file.with_extension("tmp"));
        std::fs::write(&copy.0, text).map_err(git)?;
        std::fs::rename(&copy.0, &file).map_err(git)?;
        self.whole = true;
        let first = self.entries.keys().next().copied().unwrap_or(0);
        for id in self.snapshots()? {
            if (id < first || dropped.contains(&id))
                && let Ok(r) = self.repo.repo.find_reference(&format!("{SNAPSHOTS}{id}"))
            {
                r.delete().map_err(git)?;
            }
        }
        Ok(())
    }
}

/// Whether the file ends in the middle of a line: its writer was stopped there.
fn ends_in_a_line(file: &mut std::fs::File) -> std::io::Result<bool> {
    if file.seek(SeekFrom::End(0))? == 0 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last != *b"\n")
}

/// The readable entries by number, and whether the whole file was read.
fn read(file: &std::path::Path) -> Result<(BTreeMap<u64, JournalEntry>, bool), GitError> {
    let mut entries = BTreeMap::new();
    let mut f = match std::fs::File::open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((entries, true)),
        Err(e) => return Err(git(e)),
    };
    let skipped = f.metadata().map_err(git)?.len().saturating_sub(MAX_JOURNAL);
    f.seek(SeekFrom::Start(skipped)).map_err(git)?;
    let mut text = Vec::new();
    f.take(MAX_JOURNAL).read_to_end(&mut text).map_err(git)?;
    for line in text.split(|b| *b == b'\n') {
        if let Ok(entry) = serde_json::from_slice::<JournalEntry>(line)
            && (1..1 << 53).contains(&entry.id)
        {
            entries.insert(entry.id, entry);
        }
    }
    Ok((entries, skipped == 0))
}

pub(crate) fn object_id(hex: &str) -> Result<gix::ObjectId, GitError> {
    gix::ObjectId::from_hex(hex.as_bytes()).map_err(git)
}
