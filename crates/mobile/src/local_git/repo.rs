//! The repository of a project on the phone: opening it safely, status and commit (`SPEC-0326` v15
//! behaviours 87 and 94).

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gix::objs::tree::EntryKind;
use gix::{ObjectId, Repository};

use super::address::Address;
use super::link::{CertificateCheck, Limits};
use super::tree::{Change, Files, changes, check_path, files, git_error, write_index};
use crate::local::io_error;
use crate::{GitFile, LocalProject, MobileCore, MobileError, lock};

/// Files in `.git` that would let a repository lead elsewhere or hold only a part of its commits.
const ELSEWHERE: [&str; 5] = [
    "commondir",
    "shallow",
    "info/grafts",
    "objects/info/alternates",
    "objects/info/http-alternates",
];
/// What another program leaves in `.git` while a merge or rebase waits.
const UNFINISHED: [&str; 5] = [
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "rebase-merge",
    "rebase-apply",
];

/// A project's repository at a glance (behaviour 94).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LocalGitStatus {
    /// The branch, `None` while `HEAD` is detached.
    pub branch: Option<String>,
    /// The short id of the last commit, `None` before the first.
    pub commit: Option<String>,
    /// Changed files by path, each with its change in `unstaged`; nothing is staged on the phone.
    pub files: Vec<GitFile>,
    /// The address of `origin`, if there is one the app can use.
    pub remote: Option<String>,
    /// Commits that `origin/<branch>` does not have; `None` without such a branch.
    pub ahead: Option<u32>,
    /// Commits of `origin/<branch>` that are not here, as of the last fetch.
    pub behind: Option<u32>,
}

/// Git for one project on the phone. Calls block; the app makes them off the main thread.
#[derive(uniffi::Object)]
pub struct LocalGit {
    pub(crate) project: Arc<LocalProject>,
    pub(crate) core: Arc<MobileCore>,
    pub(crate) check: Arc<dyn CertificateCheck>,
    pub(crate) limits: Limits,
}

#[uniffi::export]
impl MobileCore {
    /// Git for `project`; `check` is the platform's decision about certificates. A project without
    /// a repository, or with one that leads elsewhere, is refused with the reason (behaviour 87).
    pub fn local_git(
        self: Arc<Self>,
        project: Arc<LocalProject>,
        check: Arc<dyn CertificateCheck>,
    ) -> Result<Arc<LocalGit>, MobileError> {
        let git = LocalGit {
            project,
            core: self,
            check,
            limits: Limits::default(),
        };
        open(&git.project.root)?;
        Ok(Arc::new(git))
    }
}

impl LocalProject {
    fn has_git(&self) -> bool {
        fs::symlink_metadata(self.root.join(".git")).is_ok()
    }
}

#[uniffi::export]
impl LocalProject {
    /// Whether the project has something called `.git`, so the app can offer Git.
    pub fn has_repository(&self) -> bool {
        self.has_git()
    }
}

/// The folders something writes into now. Only this app reaches a project's folder, so what an ended
/// app left behind (lock files, parts of a pack) is nobody's once its folder is in here.
static BUSY: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// One operation that writes into a project, and the only one.
pub(crate) struct Busy(PathBuf);

impl Busy {
    pub fn begin(root: &Path) -> Result<Self, MobileError> {
        if !lock(&BUSY).insert(root.to_owned()) {
            return Err(MobileError::Git(
                "another Git operation is running in this project".to_owned(),
            ));
        }
        let busy = Self(root.to_owned());
        clear_remains(&root.join(".git"));
        Ok(busy)
    }

    pub fn is(root: &Path) -> bool {
        lock(&BUSY).contains(root)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        lock(&BUSY).remove(&self.0);
    }
}

/// Removes the lock files and unfinished packs of an app that was ended in the middle. What cannot
/// be removed shows itself in the operation that follows.
fn clear_remains(dot: &Path) {
    let is_folder = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let mut open = vec![dot.join("refs")];
    if !is_folder(dot) {
        return;
    }
    let files = |folder: &Path, remove: &dyn Fn(&str) -> bool, below: bool| {
        let mut folders = Vec::new();
        if !is_folder(folder) {
            return folders;
        }
        for item in fs::read_dir(folder).into_iter().flatten().flatten() {
            match item.file_type() {
                Ok(kind) if kind.is_dir() && below => folders.push(item.path()),
                Ok(kind) if kind.is_file() && item.file_name().to_str().is_some_and(remove) => {
                    let _ = fs::remove_file(item.path());
                }
                _ => {}
            }
        }
        folders
    };
    let lock_file = |name: &str| name.ends_with(".lock");
    files(dot, &lock_file, false);
    while let Some(folder) = open.pop() {
        open.extend(files(&folder, &lock_file, true));
    }
    let part = |name: &str| !name.starts_with("pack-") && name != "multi-pack-index";
    files(&dot.join("objects/pack"), &part, false);
}

/// The branch `HEAD` names and the commit it points at.
pub(crate) struct Head {
    /// Without `refs/heads/`; `None` while detached.
    pub branch: Option<String>,
    pub commit: Option<ObjectId>,
}

/// Opens the repository anew for one operation, after the checks of behaviour 87.
pub(crate) fn open(root: &Path) -> Result<Repository, MobileError> {
    let dot = root.join(".git");
    let refused = |why: String| Err(MobileError::Git(format!("this repository {why}")));
    match fs::symlink_metadata(&dot) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            return refused(
                "has a .git that is not a folder of its own; open its main copy \
                            on a computer"
                    .to_owned(),
            );
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(MobileError::Git(
                "this project has no Git repository".to_owned(),
            ));
        }
        Err(e) => return Err(io_error(&dot, &e)),
    }
    for name in ELSEWHERE {
        if fs::symlink_metadata(dot.join(name)).is_ok() {
            return refused(format!(
                "takes a part of its data from elsewhere or lacks it ({name})"
            ));
        }
    }
    for name in [
        "HEAD",
        "config",
        "index",
        "packed-refs",
        "logs",
        "info",
        "refs",
        "refs/heads",
        "refs/remotes",
        "refs/remotes/origin",
        "refs/tags",
        "objects",
        "objects/info",
        "objects/pack",
    ] {
        if fs::symlink_metadata(dot.join(name)).is_ok_and(|m| m.file_type().is_symlink()) {
            return refused(format!("leads elsewhere through a link ({name})"));
        }
    }
    let repo: Repository = gix::open::Options::isolated()
        .open_path_as_is(true)
        .open(&dot)
        .map_err(|e| git_error("the repository cannot be opened", e))?
        .into();
    {
        let config = repo.config_snapshot();
        let config = config.plumbing();
        if config
            .sections_by_name("extensions")
            .is_some_and(|mut s| s.next().is_some())
        {
            return refused("uses an extension the app does not know".to_owned());
        }
        if config.string("core.worktree").is_some()
            || repo.config_snapshot().boolean("core.bare") == Some(true)
        {
            return refused("names another folder for its files, or none".to_owned());
        }
    }
    if repo.object_hash() != gix::hash::Kind::Sha1 {
        return refused("uses another object format than SHA-1".to_owned());
    }
    let workdir = repo.workdir().and_then(|w| w.canonicalize().ok());
    if workdir.as_deref() != Some(root) {
        return refused("names another folder for its files".to_owned());
    }
    Ok(repo)
}

pub(crate) fn head_of(repo: &Repository) -> Result<Head, MobileError> {
    let head = repo
        .head()
        .map_err(|e| git_error("the current branch cannot be read", e))?;
    let branch = head.referent_name().and_then(|n| {
        n.as_bstr()
            .to_string()
            .strip_prefix("refs/heads/")
            .map(str::to_owned)
    });
    let commit = head.id().map(gix::Id::detach);
    Ok(Head { branch, commit })
}

/// The files of `commit`, none before the first commit.
pub(crate) fn files_of(
    repo: &Repository,
    commit: Option<ObjectId>,
    limits: &Limits,
) -> Result<Files, MobileError> {
    let Some(commit) = commit else {
        return Ok(Files::new());
    };
    let tree = repo
        .find_commit(commit)
        .and_then(|c| c.tree_id().map(gix::Id::detach))
        .map_err(|e| git_error("the last commit cannot be read", e))?;
    files(repo, tree, limits)
}

/// The commit `origin/<branch>` points at.
pub(crate) fn tracked(repo: &Repository, branch: &str) -> Result<Option<ObjectId>, MobileError> {
    let failed = |e| git_error("the branches of origin cannot be read", e);
    let found = repo
        .try_find_reference(&format!("refs/remotes/origin/{branch}"))
        .map_err(failed)?;
    match found {
        Some(reference) => Ok(Some(
            reference.into_fully_peeled_id().map_err(failed)?.detach(),
        )),
        None => Ok(None),
    }
}

/// How many commits `one` has that `other`, if there is one, does not.
pub(crate) fn only_in(
    repo: &Repository,
    one: ObjectId,
    other: impl Into<Option<ObjectId>>,
) -> Result<u32, MobileError> {
    let failed = |e: gix::Error| git_error("the commits cannot be compared", e);
    let mut n = 0;
    for commit in repo
        .rev_walk([one])
        .with_hidden(other.into())
        .all()
        .map_err(failed)?
    {
        commit.map_err(failed)?;
        n += 1;
    }
    Ok(n)
}

/// The address of `origin` from the repository's configuration, checked anew (behaviour 88).
pub(crate) fn origin(repo: &Repository) -> Result<Address, MobileError> {
    let url = repo.config_snapshot().string("remote.origin.url");
    match url {
        Some(url) => Address::parse(&url.to_string()),
        None => Err(MobileError::Git(
            "this repository has no remote called origin".to_owned(),
        )),
    }
}

/// Refuses while another program's merge or rebase waits.
pub(crate) fn finished(repo: &Repository) -> Result<(), MobileError> {
    if UNFINISHED.iter().any(|n| repo.git_dir().join(n).exists()) {
        return Err(MobileError::Git(
            "a merge or rebase was begun here with another program; finish it there first"
                .to_owned(),
        ));
    }
    Ok(())
}

/// Seven signs, as Git shows a commit.
pub(crate) fn short(id: ObjectId) -> String {
    id.to_hex_with_len(7).to_string()
}

#[uniffi::export]
impl LocalGit {
    /// The branch, the changes since the last commit and the distance to `origin` (behaviour 94).
    pub fn status(&self) -> Result<LocalGitStatus, MobileError> {
        let repo = open(&self.project.root)?;
        let head = head_of(&repo)?;
        let old = files_of(&repo, head.commit, &self.limits)?;
        let changed = changes(&repo, &self.project.root, &old, &self.limits)?;
        let there = match &head.branch {
            Some(branch) => tracked(&repo, branch)?,
            None => None,
        };
        let (ahead, behind) = match (head.commit, there) {
            (Some(here), Some(there)) => (
                Some(only_in(&repo, here, there)?),
                Some(only_in(&repo, there, here)?),
            ),
            _ => (None, None),
        };
        Ok(LocalGitStatus {
            branch: head.branch,
            commit: head.commit.map(short),
            files: changed
                .changes
                .into_iter()
                .map(|(path, change)| GitFile {
                    path,
                    staged: None,
                    unstaged: Some(
                        match change {
                            Change::Added => "added",
                            Change::Modified => "modified",
                            Change::Deleted => "deleted",
                        }
                        .to_owned(),
                    ),
                })
                .collect(),
            remote: origin(&repo).ok().map(|a| a.text()),
            ahead,
            behind,
        })
    }

    /// Commits exactly `paths` on the current branch and returns the short id (behaviour 94). No
    /// hook runs and nothing is signed.
    pub fn commit(
        &self,
        message: String,
        paths: Vec<String>,
        name: String,
        email: String,
    ) -> Result<String, MobileError> {
        let refused = |why: &str| Err(MobileError::Git(why.to_owned()));
        let (message, name, email) = (message.trim(), name.trim(), email.trim());
        if message.is_empty() || message.contains('\0') {
            return refused("a commit needs a message");
        }
        for (text, what) in [(name, "name"), (email, "e-mail address")] {
            if text.is_empty() || text.contains(['<', '>']) || text.chars().any(char::is_control) {
                return Err(MobileError::Git(format!(
                    "a commit needs your {what}, without < and >"
                )));
            }
        }
        if paths.is_empty() {
            return refused("choose the files to commit");
        }
        let _busy = Busy::begin(&self.project.root)?;
        let repo = open(&self.project.root)?;
        finished(&repo)?;
        let head = head_of(&repo)?;
        if head.branch.is_none() {
            return refused(
                "HEAD is not on a branch, so a commit would be lost; switch to a \
                            branch on a computer first",
            );
        }
        let old = files_of(&repo, head.commit, &self.limits)?;
        let mut new = old.clone();
        let mut contents = Vec::new();
        for path in paths {
            let path = LocalProject::normal(&path);
            check_path(&path)?;
            let full = self.project.resolve(&path)?;
            let unchanged = || {
                Err(MobileError::Git(format!(
                    "{path} has no change to commit any more"
                )))
            };
            match fs::symlink_metadata(&full) {
                Ok(meta) if meta.is_file() => {
                    if meta.len() > self.limits.object as u64 {
                        return Err(MobileError::Git(format!(
                            "{path} is larger than {} MiB, more than the app commits",
                            self.limits.object >> 20
                        )));
                    }
                    let bytes = fs::read(&full).map_err(|e| io_error(&full, &e))?;
                    let id = super::tree::blob_id(&bytes)?;
                    let kind = match old.get(&path) {
                        Some(item) if item.id == id => return unchanged(),
                        Some(item) if item.kind == EntryKind::Commit => {
                            return Err(MobileError::Git(format!("{path} is a submodule")));
                        }
                        Some(item) => item.kind,
                        None => EntryKind::Blob,
                    };
                    new.insert(path, super::tree::Item { id, kind });
                    contents.push((id, full));
                }
                Ok(_) if !old.contains_key(&path) => {
                    return Err(MobileError::Git(format!("{path} is not a file")));
                }
                Err(e)
                    if e.kind() != ErrorKind::NotFound && e.kind() != ErrorKind::NotADirectory =>
                {
                    return Err(io_error(&full, &e));
                }
                // Gone, or a folder where a file was.
                _ => {
                    if new.remove(&path).is_none() {
                        return unchanged();
                    }
                }
            }
        }
        // A file became a folder or the other way round: both sides belong to the commit.
        for path in new.keys() {
            for (at, _) in path.match_indices('/') {
                if new.contains_key(&path[..at]) {
                    return Err(MobileError::Git(format!(
                        "{} was a file and is a folder now, or the other way round; choose all \
                         files of this change",
                        &path[..at]
                    )));
                }
            }
        }
        for (id, full) in contents {
            let bytes = fs::read(&full).map_err(|e| io_error(&full, &e))?;
            let written = repo
                .write_blob(bytes)
                .map_err(|e| git_error("a file cannot be stored", e))?;
            if written != id {
                return Err(MobileError::Git(format!(
                    "{} changed while it was committed; try again",
                    full.display()
                )));
            }
        }
        let tree = write_tree(&repo, &new)?;
        let who = gix::actor::Signature {
            name: name.into(),
            email: email.into(),
            time: gix::date::Time::now_local_or_utc(),
        };
        let mut time = Default::default();
        let who = who.to_ref(&mut time);
        let id = repo
            .commit_as(who, who, "HEAD", format!("{message}\n"), tree, head.commit)
            .map_err(|e| git_error("the commit cannot be written", e))?
            .detach();
        // Without the index every file is only read again; the commit itself is done.
        let _ = changes(&repo, &self.project.root, &new, &self.limits)
            .and_then(|now| write_index(&repo, &new, &now.same));
        Ok(short(id))
    }
}

/// Writes the folders of `files` and returns the id of the top one.
fn write_tree(repo: &Repository, files: &Files) -> Result<ObjectId, MobileError> {
    let failed = |e: gix::Error| git_error("the commit's folders cannot be written", e);
    let mut editor = repo.empty_tree().edit().map_err(failed)?;
    for (path, item) in files {
        editor
            .upsert(path.as_str(), item.kind, item.id)
            .map_err(failed)?;
    }
    Ok(editor.write().map_err(failed)?.detach())
}
