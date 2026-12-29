//! What the Git workspace shows beside the commits (`SPEC-0389` behaviours 5–7 and 9): the names
//! of commits, tags, stashes, the worktrees with their open changes, the commits agents made and
//! the time of the last fetch.
//!
//! Everything is read with the Git library, so it works in a project without trust too: no `git`
//! process starts.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::git::{GitError, git};
use crate::{Actor, FileStatus, Repo, Stash};

/// Most changed files listed of a worktree; the number of all is told beside them.
pub const WORKTREE_FILES: usize = 1000;

/// One worktree of the repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeState {
    /// The worktree's folder name.
    pub name: String,
    /// The folder relative to the working tree this was read from, `/`-separated; `None` for a
    /// worktree outside it.
    #[serde(default)]
    pub inside: Option<String>,
    /// It is the working tree this was read from.
    pub own: bool,
    /// Its branch; `None` while detached.
    #[serde(default)]
    pub branch: Option<String>,
    /// Full id of its HEAD commit; `None` before the first commit.
    #[serde(default)]
    pub head: Option<String>,
    /// The agent that works in it, for a worktree in `.ferris-idea/worktrees/`.
    #[serde(default)]
    pub agent: Option<Actor>,
    /// Number of changed files.
    pub changed: usize,
    /// The first [`WORKTREE_FILES`] of them, relative to this worktree.
    #[serde(default)]
    pub files: Vec<FileStatus>,
    /// Why it could not be read.
    #[serde(default)]
    pub problem: Option<String>,
}

/// The answer of [`Repo::workspace_refs`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceRefs {
    /// Names per full commit id, as [`Repo::ref_labels`].
    pub labels: BTreeMap<String, Vec<String>>,
    /// Tags by name with the full id of their commit.
    pub tags: Vec<(String, String)>,
    /// Stashes, newest first.
    pub stashes: Vec<Stash>,
    /// Worktrees, the own one first, then by name.
    pub worktrees: Vec<WorktreeState>,
    /// The commits agents made through Ferris IDEA, by full id, as far back as the journal goes.
    pub agents: BTreeMap<String, Actor>,
    /// When a remote was last fetched, in seconds since the epoch.
    #[serde(default)]
    pub fetched: Option<i64>,
}

impl Repo {
    /// Names, stashes, worktrees and agents of the repository, read without starting a program.
    pub fn workspace_refs(&self) -> Result<WorkspaceRefs, GitError> {
        let entries = self.journal().unwrap_or_default();
        let mut agents = BTreeMap::new();
        // The newest agent per worktree, by its Git folder below the common one.
        let mut at_work: BTreeMap<String, Actor> = BTreeMap::new();
        for e in &entries {
            if e.who.agent.is_none() {
                continue;
            }
            at_work.insert(e.worktree.clone(), e.who.clone());
            if matches!(
                e.action,
                crate::JournalAction::Commit | crate::JournalAction::Amend
            ) && let Some(id) = &e.after.id
            {
                agents.insert(id.clone(), e.who.clone());
            }
        }
        Ok(WorkspaceRefs {
            labels: self.ref_labels()?,
            tags: self.tag_commits()?,
            stashes: self.stashes_read(),
            worktrees: self.worktree_states(&at_work)?,
            agents,
            fetched: self.last_fetch(),
        })
    }

    fn tag_commits(&self) -> Result<Vec<(String, String)>, GitError> {
        let refs = self.repo.references().map_err(git)?;
        let mut out: Vec<(String, String)> = refs
            .tags()
            .map_err(git)?
            .filter_map(Result::ok)
            .filter_map(|mut r| {
                let name = r.name().shorten().to_string();
                Some((name, r.peel_to_id().ok()?.to_string()))
            })
            .collect();
        out.sort();
        Ok(out)
    }

    /// The stash list from its reflog, newest first; [`Repo::stashes`] asks the `git` executable.
    fn stashes_read(&self) -> Vec<Stash> {
        let log = self.repo.common_dir().join("logs/refs/stash");
        let Ok(text) = std::fs::read(log) else {
            return Vec::new();
        };
        String::from_utf8_lossy(&text)
            .lines()
            .rev()
            .enumerate()
            .map(|(index, line)| Stash {
                index,
                message: line.split_once('\t').map_or("", |(_, m)| m).to_owned(),
            })
            .collect()
    }

    fn last_fetch(&self) -> Option<i64> {
        let at = [self.repo.git_dir(), self.repo.common_dir()]
            .iter()
            .filter_map(|d| {
                std::fs::metadata(d.join("FETCH_HEAD"))
                    .ok()?
                    .modified()
                    .ok()
            })
            .max()?;
        let since = at.duration_since(std::time::UNIX_EPOCH).ok()?;
        i64::try_from(since.as_secs()).ok()
    }

    fn worktree_states(
        &self,
        at_work: &BTreeMap<String, Actor>,
    ) -> Result<Vec<WorktreeState>, GitError> {
        let Some(own) = self.workdir().map(real) else {
            return Ok(Vec::new());
        };
        let mut folders = Vec::new();
        if let Some(main) = crate::work_tree::main_of(&self.repo)
            && let Some(w) = main.workdir()
        {
            folders.push((String::new(), real(w)));
        }
        for linked in self.repo.worktrees().map_err(git)? {
            if let (Ok(id), Ok(base)) = (linked.id(), linked.base()) {
                folders.push((format!("worktrees/{id}"), real(&base)));
            }
        }
        if !folders.iter().any(|(_, f)| *f == own) {
            folders.push((String::new(), own.clone()));
        }
        let mut out: Vec<WorktreeState> = folders
            .iter()
            .map(|(id, folder)| self.worktree_state(folder, &own, at_work.get(id)))
            .collect();
        out.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| a.name.cmp(&b.name)));
        Ok(out)
    }

    fn worktree_state(&self, folder: &Path, own: &Path, agent: Option<&Actor>) -> WorktreeState {
        let made_for_agent = folder
            .parent()
            .is_some_and(|p| p.ends_with(".ferris-idea/worktrees"));
        let mut state = WorktreeState {
            name: folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            inside: folder
                .strip_prefix(own)
                .ok()
                .map(|p| p.to_string_lossy().replace('\\', "/")),
            own: folder == own,
            agent: made_for_agent.then(|| agent.cloned().unwrap_or_default()),
            ..WorktreeState::default()
        };
        // A repository opened for reading only stays so in its other worktrees; one of others is not
        // followed to them.
        let opened = if self.confined {
            if folder == own {
                Self::open_confined(folder)
            } else {
                Err(GitError::NotARepository(state.name.clone()))
            }
        } else if self.reading.is_some() {
            Self::discover_reading(folder)
        } else {
            Self::discover(folder)
        };
        let read = opened.and_then(|r| {
            // A folder that is gone would be found as part of the repository around it.
            if r.workdir().map(real).as_deref() != Some(folder) {
                return Err(GitError::NotARepository(state.name.clone()));
            }
            let head = r.repo.head_id().ok().map(|id| id.to_string());
            Ok((r.current_branch()?, head, r.status()?))
        });
        match read {
            Ok((branch, head, mut files)) => {
                state.branch = branch;
                state.head = head;
                state.changed = files.len();
                files.truncate(WORKTREE_FILES);
                state.files = files;
            }
            Err(e) => state.problem = Some(e.to_string()),
        }
        state
    }
}

fn real(path: &Path) -> std::path::PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}
