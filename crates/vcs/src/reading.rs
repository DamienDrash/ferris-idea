//! Reading a repository without running a program it names (`SPEC-0318` v12 behaviour 49).
//!
//! Git's configuration names programs: content filters, converters for differences, hooks, helpers
//! for credentials and more. The Git library starts two kinds while it reads: content filters, when
//! a status compares a file with the index, and converters of differences. A repository opened here
//! has neither, because its configuration is cut to the sections that only describe it.
//!
//! [`Repo::discover`] opens the repository of an untrusted project this way (`SPEC-0278` v6
//! behaviours 5a and 5b). The `git` executable reads the whole configuration and cannot be told
//! otherwise, so it starts only where a [`GitDir`] says it may, and such a repository gives none.

use std::{
    io::{Error, ErrorKind},
    path::{Path, PathBuf},
    process::Command,
};

use ferris_idea_core::beneath::{Folder, Kind};

use crate::Repo;
use crate::git::{GitError, git};

/// The sections of the configuration reading needs. Every other one is left out, so a section of a
/// later version of Git that names a program does not count either.
const DESCRIBING: [&str; 9] = [
    "author",
    "branch",
    "committer",
    "core",
    "extensions",
    "gitoxide",
    "index",
    "remote",
    "user",
];

/// Of a repository of others: its settings, a file of its working tree, and folders within each other.
const MAX_CONFIG: u64 = 1 << 20;
const MAX_FILE: u64 = 32 << 20;
const DEEP: usize = 512;

/// Variables that let Git work on another repository, files or index than those of its folder; one
/// this process was started with says nothing about the repository of an action.
const OF_ANOTHER: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_PREFIX",
];

/// A folder the `git` executable may start in: every function that starts it asks for one, so a
/// new caller cannot start it for an untrusted project, nor for another repository than its own.
#[derive(Clone, Copy)]
pub(crate) struct GitDir<'a> {
    folder: &'a Path,
    /// The Git folder, where `git` would not find it from `folder`.
    named: Option<&'a Path>,
}

impl<'a> GitDir<'a> {
    /// The folder of a clone or a new project, which has no configuration of its own yet.
    pub(crate) fn new_folder(folder: &'a Path) -> Self {
        Self {
            folder,
            named: None,
        }
    }

    /// `git`, ready to start here and on this repository: the one way this crate starts it.
    pub(crate) fn command(&self) -> Command {
        let mut cmd = ferris_idea_core::program_path::command("git", self.folder);
        for name in OF_ANOTHER {
            cmd.env_remove(name);
        }
        if let Some((name, dir)) = self.name() {
            cmd.env(name, ferris_idea_core::verbatim::for_program(&dir));
        }
        cmd
    }

    /// The variable that names the repository to `git` and to a hook, where it needs one. Git sets the
    /// same one, and only this, for its own hooks when it finds `core.worktree`: the files are
    /// where that setting says.
    pub(crate) fn name(&self) -> Option<(&'static str, PathBuf)> {
        let dir = self.named?;
        let whole = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
        Some(("GIT_DIR", whole))
    }
}

impl std::ops::Deref for GitDir<'_> {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.folder
    }
}

impl Repo {
    /// Where `git` may start for this repository; refused when it was opened for reading only.
    pub(crate) fn for_git(&self) -> Result<GitDir<'_>, GitError> {
        self.may_change()?;
        Ok(GitDir {
            folder: self.dir()?,
            named: crate::work_tree::to_name(&self.repo)?,
        })
    }

    /// Refuses what changes the repository or starts `git` when it was opened for reading only.
    pub(crate) fn may_change(&self) -> Result<(), GitError> {
        match &self.reading {
            None => Ok(()),
            Some(path) => Err(GitError::SafeMode(ferris_idea_core::trust::git_refusal(
                path,
            ))),
        }
    }

    /// Finds the repository containing `path` for reading only: no program its configuration, the
    /// user's or the system's names is started. A file that goes through a content filter (Git
    /// LFS) is compared as it lies on the disk, so it may show as modified; of a submodule only
    /// another commit counts, since its own changes are read with its own configuration.
    pub fn discover_reading(path: &Path) -> Result<Self, GitError> {
        let mut found = Self::discover_whole(path)?;
        found.cut(path)?;
        Ok(found)
    }

    /// Opens the repository of the project `root` for a server that reads projects of others in its own
    /// process (`SPEC-0386` v3.18 behaviour 48): only `root/.git`, and only when nothing in it leads
    /// elsewhere, neither a link nor a setting. Neither the user's nor the system's settings count, nor
    /// included ones, and submodules are left out. What is not a file is never opened.
    pub fn open_confined(root: &Path) -> Result<Self, GitError> {
        let none = || GitError::NotARepository(root.display().to_string());
        let outside = |what: &str| {
            GitError::Rejected(format!(
                "this repository is not read here: {what}; start the workspace to use Git"
            ))
        };
        let root = root.canonicalize().map_err(|_| none())?;
        let dir = root.join(".git");
        let meta = dir.symlink_metadata().map_err(|_| none())?;
        if !meta.is_dir() {
            return Err(outside("its .git is no folder"));
        }
        let folder = Folder::root(&root).and_then(|f| f.below(Path::new(".git")));
        let folder = folder.map_err(git)?;
        plain(&folder, 0).map_err(|e| outside(&e.to_string()))?;
        if dir.join("commondir").exists() {
            return Err(outside("it belongs to another repository"));
        }
        let info = folder.below(Path::new("objects/info"));
        if info.is_ok_and(|f| {
            f.read("alternates".as_ref(), 1)
                .map_or_else(|e| e.kind() != ErrorKind::NotFound, |t| !t.is_empty())
        }) {
            return Err(outside("it takes objects from another folder"));
        }
        match folder.read("config".as_ref(), MAX_CONFIG) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(outside(&format!("its settings: {e}")));
            }
            _ => {}
        }
        let options = gix::open::Options::isolated().open_path_as_is(true);
        let repo = gix::open_opts(&dir, options).map_err(git)?;
        let work = repo.workdir().and_then(|w| w.canonicalize().ok());
        if work.as_ref() != Some(&root) || crate::work_tree::is_ignored(&repo) {
            return Err(outside("its working tree is another folder"));
        }
        let mut found = Self {
            repo,
            auth: None,
            actor: crate::Actor::default(),
            reading: None,
            confined: true,
        };
        found.cut(&root)?;
        Ok(found)
    }

    /// The file `path` of the working tree.
    pub(crate) fn text_file(&self, path: &str) -> Option<Vec<u8>> {
        let work = self.workdir()?;
        if self.confined {
            let read = ferris_idea_core::beneath::read_file(work, Path::new(path), MAX_FILE);
            return read.ok().map(|(_, bytes)| bytes);
        }
        std::fs::read(work.join(path)).ok()
    }

    /// A status opens every ignore and attributes file by itself and would wait for a pipe there.
    pub(crate) fn no_waiting_rules(&self) -> Result<(), GitError> {
        match self.workdir() {
            Some(work) if self.confined => {
                let top = Folder::root(work).map_err(git)?;
                rules_are_files(work, &top, 0).map_err(git)
            }
            _ => Ok(()),
        }
    }

    /// Leaves of the settings only what describes the repository.
    fn cut(&mut self, path: &Path) -> Result<(), GitError> {
        let confined = self.confined;
        let mut config = self.repo.config_snapshot_mut();
        let others: Vec<_> = config
            .sections_and_ids()
            .filter(|(s, _)| {
                let name = s.header().name().to_string();
                !DESCRIBING.iter().any(|d| name.eq_ignore_ascii_case(d))
            })
            .map(|(_, id)| id)
            .collect();
        for id in others {
            config.remove_section_by_id(id);
        }
        if confined {
            let core: Vec<_> = config
                .sections_and_ids()
                .filter(|(s, _)| s.header().name().eq_ignore_ascii_case(b"core"))
                .map(|(_, id)| id)
                .collect();
            for id in core {
                let Some(mut section) = config.section_mut_by_id(id) else {
                    continue;
                };
                for file in ["excludesFile", "attributesFile", "worktree"] {
                    while section.remove(file).is_some() {}
                }
            }
        }
        config.commit().map_err(git)?;
        self.reading = Some(path.to_owned());
        Ok(())
    }
}

/// Refuses a folder that holds anything but files and folders.
fn plain(folder: &Folder, depth: usize) -> std::io::Result<()> {
    if depth > DEEP {
        return Err(Error::other("too many folders within each other"));
    }
    for (name, kind) in folder.entries()? {
        match kind {
            Kind::File => {}
            Kind::Folder => plain(&folder.below(Path::new(&name))?, depth + 1)?,
            Kind::Other => {
                let name = name.to_string_lossy().into_owned();
                return Err(Error::other(format!("{name} in it is no file")));
            }
        }
    }
    Ok(())
}

/// Refuses a working tree with a pipe, socket or device where Git looks for rules; a link there counts as none.
fn rules_are_files(path: &Path, folder: &Folder, depth: usize) -> std::io::Result<()> {
    if depth > DEEP {
        return Err(Error::other("too many folders within each other"));
    }
    for (name, kind) in folder.entries()? {
        let at = path.join(&name);
        if kind == Kind::Folder && name != ".git" {
            rules_are_files(&at, &folder.below(Path::new(&name))?, depth + 1)?;
        } else if kind == Kind::Other
            && (name == ".gitignore" || name == ".gitattributes")
            && !at.symlink_metadata()?.is_symlink()
        {
            return Err(Error::other(format!(
                "a {} is no file",
                name.to_string_lossy()
            )));
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests;
