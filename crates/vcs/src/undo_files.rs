//! The files and index entries of an undo (`SPEC-0389` behaviour 21): checked before anything is
//! changed, and each once more right before it is written.

use std::path::Path;

use crate::git::{GitError, Repo, git, write_symlink};
use crate::index_swap::{Entry, Scratch};
use crate::journal::Files;
use crate::undo::{Plan, refuse};

impl Repo {
    pub(crate) fn check_files(&self, plan: &Plan) -> Result<(), GitError> {
        let root = self.dir()?;
        let removed = |p: &str| {
            let to = |f: &Files| f.get(p).is_some_and(|(_, work)| work.is_some());
            to(&plan.files_from) && !to(&plan.files_to)
        };
        let now = self.files_now(&mut plan.files_from.keys(), false)?;
        for (path, (_, to)) in &plan.files_to {
            if to.is_none() || !self.is_folder(path) {
                continue;
            }
            // A folder where a file goes: only what this undo removes may lie in it.
            let inside = |name: &str| {
                let below = name.strip_prefix(path.as_str());
                below.is_some_and(|rest| rest.starts_with('/')) && removed(name)
            };
            if let Some(other) = other_file(root, path, &inside)? {
                return refuse(format!("{other} is in the way of {path}"));
            }
        }
        for (path, (index, work)) in &now {
            let (from, to) = (&plan.files_from[path], &plan.files_to[path]);
            if !(*work == from.1 || (plan.either && *work == to.1)) {
                return refuse(match (work, from.1) {
                    (Some(_), None) => format!("{path} is in the way: it was not there before"),
                    _ => format!("{path} changed since"),
                });
            }
            if !(*index == from.0 || (plan.either && *index == to.0)) {
                return refuse(format!("{path} was staged or unstaged since"));
            }
            for (_, id) in [to.0, to.1].into_iter().flatten() {
                if !self.repo.has_object(id) {
                    return refuse(format!("Git has already removed the kept text of {path}"));
                }
            }
            if to.1.is_some() && work.is_none() {
                for parent in Path::new(path).ancestors().skip(1) {
                    let name = parent.to_string_lossy();
                    if root.join(parent).is_file() && !removed(&name) {
                        return refuse(format!("{name} is in the way of {path}"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Replaces, creates or removes a working file that still is `from` (or already `to`).
    pub(crate) fn set_file(
        &self,
        path: &str,
        from: Option<Entry>,
        to: Option<Entry>,
        either: bool,
    ) -> Result<(), GitError> {
        let root = self.dir()?;
        let file = root.join(path);
        let Some((mode, id)) = to else {
            if self.is_still(path, from, to, either)? {
                std::fs::remove_file(&file).map_err(git)?;
            }
            // Folders go that only held the file.
            let mut folder = file.parent();
            while let Some(f) = folder.filter(|f| *f != root && std::fs::remove_dir(f).is_ok()) {
                folder = f.parent();
            }
            return Ok(());
        };
        let bytes = self.repo.find_object(id).map_err(git)?.data.clone();
        // Before a folder is made: the path may lead through a link by now.
        if !self.is_still(path, from, to, either)? {
            return Ok(());
        }
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(git)?;
        }
        let copy = self.scratch("undo")?;
        // One a killed process left may be the working file itself, by its other name.
        let _ = std::fs::remove_file(&copy.0);
        if mode == 0o120_000 {
            write_symlink(&String::from_utf8(bytes).map_err(git)?, &copy.0)?;
        } else {
            std::fs::write(&copy.0, &bytes).map_err(git)?;
            // The file keeps its own permissions but for the executable bit.
            if from.is_some_and(|(m, _)| m != 0o120_000)
                && let Ok(meta) = std::fs::symlink_metadata(&file)
                && meta.is_file()
            {
                std::fs::set_permissions(&copy.0, meta.permissions()).map_err(git)?;
            }
            set_executable(&copy.0, mode == 0o100_755).map_err(git)?;
        }
        if !self.is_still(path, from, to, either)? {
            return Ok(());
        }
        if from.is_none() && mode != 0o120_000 {
            // A link to the new file fails where a file appeared meanwhile; a rename would not.
            match std::fs::hard_link(&copy.0, &file) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    return refuse(format!("{path} appeared meanwhile"));
                }
                Err(_) => {}
            }
        }
        match std::fs::rename(&copy.0, &file) {
            Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
                // The Git folder of a linked worktree can be on another disk.
                let near = Scratch(
                    file.with_file_name(format!(".ferris-idea-undo-{}.tmp", std::process::id())),
                );
                if mode == 0o120_000 {
                    let target = std::fs::read_link(&copy.0).map_err(git)?;
                    write_symlink(&target.to_string_lossy(), &near.0)?;
                } else {
                    std::fs::copy(&copy.0, &near.0).map_err(git)?;
                }
                if !self.is_still(path, from, to, either)? {
                    return Ok(());
                }
                std::fs::rename(&near.0, &file).map_err(git)
            }
            done => done.map_err(git),
        }
    }

    /// Whether the file is `from`; with `either`, `false` says it is `to` already.
    fn is_still(
        &self,
        path: &str,
        from: Option<Entry>,
        to: Option<Entry>,
        either: bool,
    ) -> Result<bool, GitError> {
        let now = match self.file_now(path)? {
            Some((mode, bytes)) => Some((mode, self.hash(&bytes)?)),
            None => None,
        };
        if now == from {
            Ok(true)
        } else if either && now == to {
            Ok(false)
        } else {
            refuse(format!("{path} changed meanwhile"))
        }
    }

    pub(crate) fn set_index(
        &self,
        from: &Files,
        to: &Files,
        either: bool,
    ) -> Result<bool, GitError> {
        let mut edits: Vec<(String, Option<Entry>)> = to
            .iter()
            .filter(|(path, state)| from[*path].0 != state.0)
            .map(|(path, state)| (path.clone(), state.0))
            .collect();
        if edits.is_empty() {
            return Ok(false);
        }
        // A file makes room for a folder of its name first.
        edits.sort_by_key(|(_, entry)| entry.is_some());
        let check = |now: Option<&gix::index::File>| {
            for (path, goal) in &edits {
                let entry = Self::entry_in(now, path)?;
                if !(entry == from[path].0 || (either && entry == *goal)) {
                    return refuse(format!("{path} was staged or unstaged meanwhile"));
                }
            }
            Ok(())
        };
        self.swap_index(&check, &edits)?;
        Ok(true)
    }
}

/// The paths whose working file differs: files that go first, they may make room for others.
pub(crate) fn order<'a>(from: &'a Files, to: &'a Files) -> impl Iterator<Item = &'a String> {
    let changed = |goes: bool| {
        to.iter()
            .filter(move |(path, state)| from[*path].1 != state.1 && state.1.is_none() == goes)
            .map(|(path, _)| path)
    };
    changed(true).chain(changed(false))
}

/// A file below folder `path` that `inside` does not name.
fn other_file(
    root: &Path,
    path: &str,
    inside: &dyn Fn(&str) -> bool,
) -> Result<Option<String>, GitError> {
    for entry in std::fs::read_dir(root.join(path)).map_err(git)? {
        let entry = entry.map_err(git)?;
        let name = format!("{path}/{}", entry.file_name().to_string_lossy());
        if entry.file_type().map_err(git)?.is_dir() {
            if let Some(found) = other_file(root, &name, inside)? {
                return Ok(Some(found));
            }
        } else if !inside(&name) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

#[cfg(unix)]
fn set_executable(file: &Path, executable: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(file)?.permissions();
    let mode = permissions.mode();
    if (mode & 0o100 != 0) == executable {
        return Ok(());
    }
    permissions.set_mode(if executable {
        mode | 0o111
    } else {
        mode & !0o111
    });
    std::fs::set_permissions(file, permissions)
}

#[cfg(not(unix))]
fn set_executable(_: &Path, _: bool) -> std::io::Result<()> {
    Ok(())
}
