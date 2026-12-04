//! Branches, fetch, pull and push on the paired host (`SPEC-0326` v5 behaviours 32 and 33). Each is
//! an existing session method; the host checks `vcs-write` (and `push` for a push) on every
//! request and runs a `git` process only for a project it trusts.

use serde_json::{Value, json};

use crate::{MobileError, RemoteProject};

/// One branch.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GitBranch {
    /// `main`, or `origin/main` for a remote-tracking branch.
    pub name: String,
    /// A remote-tracking branch.
    pub remote: bool,
    /// HEAD points at it.
    pub current: bool,
    /// The short id it points at.
    pub target: String,
}

/// The branches of the host's repository.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GitBranches {
    /// Current first, then local, then remote, each by name.
    pub branches: Vec<GitBranch>,
    /// HEAD points at a commit, not a branch.
    pub detached: bool,
}

/// What a fetch, pull, push or branch deletion did.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GitOutcome {
    /// Git finished without stopping.
    pub ok: bool,
    /// Files left with conflicts (a pull).
    pub conflicts: Vec<String>,
    /// Git's own message.
    pub output: String,
}

fn outcome(v: &Value) -> GitOutcome {
    GitOutcome {
        ok: v["ok"].as_bool() != Some(false),
        conflicts: v["conflicts"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect(),
        output: v["output"].as_str().unwrap_or_default().trim().to_owned(),
    }
}

#[uniffi::export]
impl RemoteProject {
    /// The local and remote branches and the current one.
    pub fn git_branches(&self) -> Result<GitBranches, MobileError> {
        let v = self.session().call("git.branches", json!({}))?;
        Ok(GitBranches {
            branches: v["branches"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .map(|b| GitBranch {
                    name: b["name"].as_str().unwrap_or_default().to_owned(),
                    remote: b["remote"].as_bool() == Some(true),
                    current: b["current"].as_bool() == Some(true),
                    target: b["target"].as_str().unwrap_or_default().to_owned(),
                })
                .collect(),
            detached: v["detached"].as_bool() == Some(true),
        })
    }

    /// Switches to the local branch `name`, or creates a local branch tracking the remote branch
    /// `name` (`origin/feature`) and switches to it.
    pub fn checkout(&self, name: String) -> Result<(), MobileError> {
        self.session()
            .call("git.checkout", json!({ "name": name }))?;
        Ok(())
    }

    /// Creates the branch `name` at HEAD and switches to it.
    pub fn create_branch(&self, name: String) -> Result<(), MobileError> {
        self.session()
            .call("git.checkout", json!({ "name": name, "create": true }))?;
        Ok(())
    }

    /// Deletes the local branch `name` without force: an unmerged branch stays.
    pub fn delete_branch(&self, name: String) -> Result<GitOutcome, MobileError> {
        let v = self
            .session()
            .call("git.delete_branch", json!({ "name": name }))?;
        Ok(outcome(&v))
    }

    /// Fetches the branch's remote.
    pub fn fetch(&self) -> Result<GitOutcome, MobileError> {
        let v = self.session().call("git.fetch", json!({}))?;
        Ok(outcome(&v))
    }

    /// Pulls into the current branch, merging or (`rebase`) rebasing.
    pub fn pull(&self, rebase: bool) -> Result<GitOutcome, MobileError> {
        let v = self
            .session()
            .call("git.pull", json!({ "rebase": rebase }))?;
        Ok(outcome(&v))
    }

    /// Pushes the current branch to its upstream, setting one when there is none. No force, no
    /// tags (behaviour 33).
    pub fn push(&self) -> Result<GitOutcome, MobileError> {
        let v = self
            .session()
            .call("git.push", json!({ "set_upstream": true }))?;
        Ok(outcome(&v))
    }
}
