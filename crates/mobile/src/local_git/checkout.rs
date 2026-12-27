//! Bringing the files of a commit into the working folder (`SPEC-0326` v15 behaviours 91, 93 and
//! 95): everything is checked before the first file is written.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;

use gix::index::entry::Stat;
use gix::objs::tree::EntryKind;
use gix::{ObjectId, Repository};

use super::link::{GitTransfer, Limits};
use super::tree::{Compared, Files, blob_id, git_error, stat};
use crate::MobileError;
use crate::local::io_error;

/// Files named in a refusal at most.
const NAMED: usize = 5;

/// What has to happen in the working folder.
pub(crate) struct Plan {
    remove: Vec<String>,
    write: Vec<(String, ObjectId)>,
    folders: Vec<String>,
}

impl Plan {
    /// From `old`, the files of the last commit, to `new`. A file with changes of its own that
    /// would be replaced or removed refuses the whole plan.
    pub fn new(
        repo: &Repository,
        root: &Path,
        old: &Files,
        new: &Files,
        now: &Compared,
        limits: &Limits,
    ) -> Result<Self, MobileError> {
        let mut plan = Self {
            remove: Vec::new(),
            write: Vec::new(),
            folders: Vec::new(),
        };
        let mut in_the_way = Vec::new();
        for (path, item) in old {
            if item.kind == EntryKind::Commit || new.contains_key(path) {
                continue;
            }
            if now.same.contains_key(path) {
                plan.remove.push(path.clone());
            } else if fs::symlink_metadata(root.join(path)).is_ok_and(|m| !m.is_dir()) {
                in_the_way.push(path.clone());
            }
        }
        let leaves = |path: &str| now.same.contains_key(path) && !new.contains_key(path);
        let mut bytes = 0u64;
        for (path, item) in new {
            let before = old.get(path);
            if item.kind == EntryKind::Commit {
                if before.is_none() {
                    plan.folders.push(path.clone());
                }
                continue;
            }
            if before.is_some_and(|b| b.id == item.id) {
                continue;
            }
            let size = repo
                .find_header(item.id)
                .map_err(|e| git_error("a file of the commit is missing", e))?
                .size();
            if size > limits.object as u64 {
                return Err(MobileError::Git(format!(
                    "{path} is larger than {} MiB, more than the app takes. Nothing was written.",
                    limits.object >> 20
                )));
            }
            bytes = bytes.saturating_add(size);
            if bytes > limits.files_bytes {
                return Err(MobileError::Git(format!(
                    "the project's files are larger than {} MiB, more than the app takes. Nothing \
                     was written.",
                    limits.files_bytes >> 20
                )));
            }
            match state(root, path, item.id, now, &leaves, limits)? {
                State::Free => plan.write.push((path.clone(), item.id)),
                State::Done => {}
                State::InTheWay(what) => in_the_way.push(what),
            }
        }
        if !in_the_way.is_empty() {
            in_the_way.dedup();
            let more = in_the_way.len().saturating_sub(NAMED);
            in_the_way.truncate(NAMED);
            let mut names = in_the_way.join(", ");
            if more > 0 {
                names.push_str(&format!(" and {more} more"));
            }
            return Err(MobileError::Git(format!(
                "these files have changes that would be lost: {names}. Commit them or take the \
                 changes back first. Nothing was changed."
            )));
        }
        Ok(plan)
    }

    /// Carries it out and returns how the files of `new` look, those that are as in the commit.
    /// `fresh` is for a new folder of a clone, where nothing may be there yet and a cut-off is
    /// harmless.
    pub fn run(
        self,
        repo: &Repository,
        root: &Path,
        new: &Files,
        now: Compared,
        transfer: &GitTransfer,
        fresh: bool,
    ) -> Result<BTreeMap<String, Stat>, MobileError> {
        let mut same = now.same;
        same.retain(|path, _| new.contains_key(path));
        for path in &self.remove {
            let full = root.join(path);
            fs::remove_file(&full).map_err(|e| io_error(&full, &e))?;
            // Folders that are empty now go too, as with Git; the first that is not ends it.
            let mut above = path.as_str();
            while let Some((folder, _)) = above.rsplit_once('/') {
                if fs::remove_dir(root.join(folder)).is_err() {
                    break;
                }
                above = folder;
            }
        }
        for path in &self.folders {
            make_folders(root, &format!("{path}/"))?;
        }
        for (path, id) in &self.write {
            // Between two files, so every file is whole.
            transfer.go_on()?;
            let blob = repo
                .find_blob(*id)
                .map_err(|e| git_error("a file of the commit is missing", e))?;
            make_folders(root, path)?;
            let full = root.join(path);
            remove_empty(&full);
            if fresh {
                let written = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&full)
                    .and_then(|mut f| f.write_all(&blob.data));
                written.map_err(|e| match e.kind() {
                    ErrorKind::AlreadyExists => MobileError::Git(format!(
                        "the repository has two files the phone cannot tell apart: {path}"
                    )),
                    _ => io_error(&full, &e),
                })?;
            } else {
                // Beside the project's files, so a cut-off leaves no strange file among them.
                let part = repo.git_dir().join("ferris-file.lock");
                let _ = fs::remove_file(&part);
                let written = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&part)
                    .and_then(|mut f| f.write_all(&blob.data).and_then(|()| f.sync_all()))
                    .and_then(|()| fs::rename(&part, &full));
                written.map_err(|e| io_error(&full, &e))?;
            }
            if let Some(looks) = stat(&full) {
                same.insert(path.clone(), looks);
            }
        }
        Ok(same)
    }
}

enum State {
    /// Nothing is there, or only what the last commit put there.
    Free,
    /// The new content is there already, from a pull that was cut off.
    Done,
    /// This would be lost.
    InTheWay(String),
}

/// What is at `path` now, and on the way there.
fn state(
    root: &Path,
    path: &str,
    id: ObjectId,
    now: &Compared,
    leaves: &dyn Fn(&str) -> bool,
    limits: &Limits,
) -> Result<State, MobileError> {
    for (at, _) in path.match_indices('/') {
        let above = &path[..at];
        match fs::symlink_metadata(root.join(above)) {
            Ok(meta) if meta.is_dir() => {}
            Ok(meta) if meta.is_file() && leaves(above) => return Ok(State::Free),
            // Also a link: nothing is written through one.
            Ok(_) => return Ok(State::InTheWay(above.to_owned())),
            Err(_) => return Ok(State::Free),
        }
    }
    let full = root.join(path);
    let Ok(meta) = fs::symlink_metadata(&full) else {
        return Ok(State::Free);
    };
    if now.same.contains_key(path) {
        return Ok(State::Free);
    }
    if meta.is_file() && meta.len() <= limits.object as u64 {
        let bytes = fs::read(&full).map_err(|e| io_error(&full, &e))?;
        if blob_id(&bytes)? == id {
            return Ok(State::Done);
        }
    }
    if meta.is_dir() && only_leaving(&full, path, leaves)? {
        return Ok(State::Free);
    }
    Ok(State::InTheWay(path.to_owned()))
}

/// Whether the folder `full` holds nothing but files that go away.
fn only_leaving(
    full: &Path,
    path: &str,
    leaves: &dyn Fn(&str) -> bool,
) -> Result<bool, MobileError> {
    let mut open = vec![(full.to_owned(), path.to_owned())];
    while let Some((full, path)) = open.pop() {
        for item in fs::read_dir(&full).map_err(|e| io_error(&full, &e))? {
            let item = item.map_err(|e| io_error(&full, &e))?;
            let below = format!("{path}/{}", item.file_name().to_string_lossy());
            if item.file_type().is_ok_and(|t| t.is_dir()) {
                open.push((item.path(), below));
            } else if !leaves(&below) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Removes the folder `full` when it holds nothing but empty folders; a file is never touched.
fn remove_empty(full: &Path) {
    if !fs::symlink_metadata(full).is_ok_and(|m| m.is_dir()) {
        return;
    }
    for item in fs::read_dir(full).into_iter().flatten().flatten() {
        remove_empty(&item.path());
    }
    let _ = fs::remove_dir(full);
}

/// Makes the folders above `path`, none of which may be a link.
fn make_folders(root: &Path, path: &str) -> Result<(), MobileError> {
    for (at, _) in path.match_indices('/') {
        let folder = root.join(&path[..at]);
        match fs::create_dir(&folder) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                if !fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
                    return Err(MobileError::Git(format!(
                        "{} is in the way of a folder of the repository",
                        &path[..at]
                    )));
                }
            }
            Err(e) => return Err(io_error(&folder, &e)),
        }
    }
    Ok(())
}
