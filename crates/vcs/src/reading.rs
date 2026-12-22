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

use std::path::Path;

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

/// A folder the `git` executable may start in: every function that starts it asks for one, so a
/// new caller cannot start it for an untrusted project.
#[derive(Clone, Copy)]
pub(crate) struct GitDir<'a>(&'a Path);

impl<'a> GitDir<'a> {
    /// The folder of a clone or a new project, which has no configuration of its own yet.
    pub(crate) fn new_folder(path: &'a Path) -> Self {
        Self(path)
    }
}

impl std::ops::Deref for GitDir<'_> {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.0
    }
}

impl Repo {
    /// Where `git` may start for this repository; refused when it was opened for reading only.
    pub(crate) fn for_git(&self) -> Result<GitDir<'_>, GitError> {
        self.may_change()?;
        self.dir().map(GitDir)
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
        let mut config = found.repo.config_snapshot_mut();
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
        config.commit().map_err(git)?;
        found.reading = Some(path.to_owned());
        Ok(found)
    }
}
