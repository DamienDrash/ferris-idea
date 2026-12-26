//! The merge queue of agents' branches (`SPEC-0381` v1, ROADMAP M12.5, ADR-0014 rule 3): each
//! entry is tested on the merged state — the branch merged with the workspace's `HEAD` by Git in
//! memory, written to a throwaway folder and checked with the workspace's own check gates —,
//! approved by another identity, and lands as a change set (`SPEC-0365` behaviours 11–16) that a
//! rollback takes back through the local history. This module keeps the queue's record and its
//! rules; the MCP tools land and roll back through the change-set tools.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use super::{BRANCH_PREFIX, NO_HOOKS, check_name, integrate};
use crate::check_gates::{self, GateStatus, Gates};
use crate::verbatim::for_program;

/// The queue's record, workspace-relative, beside the change sets.
pub const QUEUE_FILE: &str = ".ferris-idea/merge-queue.json";
/// At most this many entries are kept.
pub const MAX_ENTRIES: usize = 50;
/// The longest review note in characters.
pub const NOTE_CHARS: usize = 2000;

/// Where an entry stands (behaviour 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Added, not tested yet, or to be tested again.
    Queued,
    /// Its merged state passed every gate.
    Tested,
    /// A gate failed or the merge could not be tested.
    Failed,
    /// Applied to the workspace as a change set.
    Landed,
    /// Its change set was undone.
    RolledBack,
    /// Taken out before it landed.
    Withdrawn,
}

impl State {
    /// Whether the entry still counts as open.
    pub fn open(self) -> bool {
        matches!(self, State::Queued | State::Tested | State::Failed)
    }
}

/// A review's verdict (behaviour 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The change may land.
    Approve,
    /// The change needs work first.
    RequestChanges,
}

/// One review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    /// The reviewer's identity.
    pub by: String,
    /// What they decided.
    pub verdict: Verdict,
    /// Their note: untrusted text, kept as data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// When, in Unix seconds.
    pub at: u64,
    /// The branch's commit they reviewed.
    pub tip: String,
}

/// One gate's outcome in a test (behaviour 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateOutcome {
    /// The gate's name.
    pub name: String,
    /// `passed`, `failed`, `skipped` or `not_run`.
    pub status: String,
    /// Why it was skipped or not run, or the first lines of why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The last test of an entry (behaviour 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestRecord {
    /// The workspace's `HEAD` it was merged with.
    pub head: String,
    /// The branch's commit.
    pub tip: String,
    /// The merged tree.
    pub tree: String,
    /// Whether every gate passed.
    pub passed: bool,
    /// When, in Unix seconds.
    pub at: u64,
    /// The gates.
    pub gates: Vec<GateOutcome>,
    /// Whether the gates ran inside the sandbox (v2 behaviour 4a); v1 records had none.
    #[serde(default)]
    pub sandboxed: bool,
}

/// One entry of the queue (behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// `mq-<n>`.
    pub id: String,
    /// The agent worktree's name.
    pub name: String,
    /// `agent/<name>`.
    pub branch: String,
    /// The task it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// Who added it.
    pub added_by: String,
    /// When, in Unix seconds.
    pub added_at: u64,
    /// Where it stands.
    pub state: State,
    /// Its last test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<TestRecord>,
    /// Its reviews, oldest first.
    #[serde(default)]
    pub reviews: Vec<Review>,
    /// The change set it landed as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_set: Option<String>,
    /// Why its last test could not run (a merge that failed), when it could not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Entry {
    /// Whether `who` may approve it: never who added it, nor the agent whose branch it is
    /// (behaviour 5).
    pub fn may_approve(&self, who: &str) -> Result<(), String> {
        let who = who.trim();
        if who.is_empty() {
            return Err("a review needs the reviewer's identity".into());
        }
        if who == self.added_by {
            return Err(format!(
                "`{who}` added {} and cannot approve it; another identity reviews it",
                self.id
            ));
        }
        let agent = |w: &str| {
            w == self.branch
                || w == self.name
                || w.ends_with(&format!("/{}", self.name))
                || w.ends_with(&format!(":{}", self.name))
        };
        if agent(who) {
            return Err(format!(
                "`{who}` is the agent of {} and cannot approve its own change",
                self.branch
            ));
        }
        Ok(())
    }

    /// The reviews that count: of the tested tip, the newest per reviewer (behaviour 5).
    pub fn current_reviews(&self) -> Vec<&Review> {
        let Some(t) = &self.test else {
            return Vec::new();
        };
        let mut out: Vec<&Review> = Vec::new();
        for r in self.reviews.iter().rev().filter(|r| r.tip == t.tip) {
            if !out.iter().any(|o| o.by == r.by) {
                out.push(r);
            }
        }
        out
    }

    /// What still keeps it from landing, when `HEAD` and the branch are at `head` and `tip` now
    /// (behaviour 6); empty when it may land.
    pub fn blocked_by(&self, head: Option<&str>, tip: Option<&str>) -> Vec<String> {
        let mut out = Vec::new();
        match self.state {
            State::Tested => {}
            State::Queued => out.push("it is not tested yet: merge_queue_test".to_owned()),
            State::Failed => {
                out.push("its last test failed: fix the branch and test again".to_owned())
            }
            s => {
                out.push(format!(
                    "it is {}",
                    serde_json::to_value(s)
                        .unwrap_or_default()
                        .as_str()
                        .unwrap_or("closed")
                ));
                return out;
            }
        }
        if let Some(t) = &self.test {
            if head.is_some_and(|h| h != t.head) {
                out.push("HEAD moved since the test: test again".to_owned());
            }
            if tip.is_some_and(|h| h != t.tip) {
                out.push(format!("{} moved since the test: test again", self.branch));
            }
        }
        let current = self.current_reviews();
        if current.iter().any(|r| r.verdict == Verdict::RequestChanges) {
            out.push("a reviewer requested changes".to_owned());
        }
        if !current.iter().any(|r| r.verdict == Verdict::Approve) {
            out.push("no approval by another identity of the tested commit".to_owned());
        }
        out
    }
}

/// The queue of one workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// The number of the next entry.
    #[serde(default)]
    pub next: u64,
    /// The entries, oldest first.
    #[serde(default)]
    pub entries: Vec<Entry>,
}

/// The queue's file of workspace `root`.
pub fn queue_file(root: &Path) -> PathBuf {
    root.join(QUEUE_FILE)
}

/// Reads the queue of `root`; a missing file is the empty queue.
pub fn load(root: &Path) -> Result<Queue, String> {
    match std::fs::read_to_string(queue_file(root)) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{QUEUE_FILE}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Queue::default()),
        Err(e) => Err(format!("{QUEUE_FILE}: {e}")),
    }
}

/// Writes the queue of `root` whole, replacing the file atomically (behaviour 1).
pub fn save(root: &Path, queue: &Queue) -> Result<(), String> {
    let file = queue_file(root);
    let dir = file.parent().ok_or("no folder for the queue")?;
    crate::local_state::refresh_local_state_ignore(root);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(queue).map_err(|e| e.to_string())?;
    let tmp = dir.join(".merge-queue.json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{QUEUE_FILE}: {e}"))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("{QUEUE_FILE}: {e}"))
}

impl Queue {
    /// Entry `id`.
    pub fn get(&self, id: &str) -> Result<&Entry, String> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| format!("there is no entry `{id}` in the merge queue"))
    }

    /// Entry `id`, to change.
    pub fn get_mut(&mut self, id: &str) -> Result<&mut Entry, String> {
        self.entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| format!("there is no entry `{id}` in the merge queue"))
    }

    /// Adds `agent/<name>` as `queued` (behaviour 3): refused when the branch is open in the queue
    /// already or [`MAX_ENTRIES`] are open; closed entries make room, oldest first.
    pub fn add(
        &mut self,
        name: &str,
        task: Option<&str>,
        by: &str,
        now: u64,
    ) -> Result<&Entry, String> {
        check_name(name)?;
        let branch = format!("{BRANCH_PREFIX}{name}");
        if let Some(e) = self
            .entries
            .iter()
            .find(|e| e.branch == branch && e.state.open())
        {
            return Err(format!(
                "{branch} is in the merge queue already as {}",
                e.id
            ));
        }
        while self.entries.len() >= MAX_ENTRIES {
            let Some(at) = self.entries.iter().position(|e| !e.state.open()) else {
                return Err(format!(
                    "{MAX_ENTRIES} entries are open; land or withdraw some first"
                ));
            };
            self.entries.remove(at);
        }
        self.next += 1;
        self.entries.push(Entry {
            id: format!("mq-{}", self.next),
            name: name.to_owned(),
            branch,
            task: task.map(str::to_owned),
            added_by: by.to_owned(),
            added_at: now,
            state: State::Queued,
            test: None,
            reviews: Vec::new(),
            change_set: None,
            reason: None,
        });
        Ok(self.entries.last().expect("just pushed"))
    }

    /// Records a review of entry `id` by `by` (behaviour 5).
    pub fn review(
        &mut self,
        id: &str,
        by: &str,
        verdict: Verdict,
        note: Option<&str>,
        now: u64,
    ) -> Result<&Entry, String> {
        if note.is_some_and(|n| n.chars().count() > NOTE_CHARS) {
            return Err(format!("a note has at most {NOTE_CHARS} characters"));
        }
        let e = self.get_mut(id)?;
        if !e.state.open() {
            return Err(format!("{id} is closed; only an open entry is reviewed"));
        }
        let Some(tip) = e.test.as_ref().map(|t| t.tip.clone()) else {
            return Err(format!(
                "{id} is not tested yet; a review is of the tested merged state"
            ));
        };
        if verdict == Verdict::Approve {
            e.may_approve(by)?;
        }
        e.reviews.push(Review {
            by: by.trim().to_owned(),
            verdict,
            note: note.map(str::to_owned),
            at: now,
            tip,
        });
        Ok(e)
    }

    /// The landed entries after `id` whose change sets touch any of `files` (behaviour 7).
    pub fn landed_after<'a>(&'a self, id: &str, overlap: impl Fn(&Entry) -> bool) -> Vec<&'a str> {
        let at = self
            .entries
            .iter()
            .position(|e| e.id == id)
            .unwrap_or(usize::MAX);
        self.entries
            .iter()
            .skip(at.saturating_add(1))
            .filter(|e| e.state == State::Landed && overlap(e))
            .map(|e| e.id.as_str())
            .collect()
    }
}

/// Runs `git` in `dir` without hooks, file system monitor or terminal prompt; `index` names a
/// temporary index.
fn git(dir: &Path, index: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(["-c", &format!("core.hooksPath={NO_HOOKS}")])
        .args(["-c", "core.fsmonitor=false"])
        .arg("-C")
        .arg(for_program(dir))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", for_program(index));
    }
    let out = cmd
        .output()
        .map_err(|e| format!("git could not be started: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!(
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The workspace's `HEAD` and the branch's commit as they are now (behaviours 6, 9); `None` for
/// what does not resolve.
pub fn commits_now(workspace: &Path, branch: &str) -> (Option<String>, Option<String>) {
    let Ok((ws, _)) = super::locate(workspace) else {
        return (None, None);
    };
    let at = |rev: &str| {
        git(
            &ws,
            None,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                "--end-of-options",
                &format!("{rev}^{{commit}}"),
            ],
        )
        .ok()
        .filter(|c| !c.is_empty())
    };
    (at("HEAD"), at(&format!("refs/heads/{branch}")))
}

/// A new folder of its own below `temp`, readable by the user only.
fn scratch(temp: &Path) -> Result<PathBuf, String> {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let dir = temp.join(format!(
        "ferris-idea-merge-test-{}-{n}-{nanos}",
        std::process::id()
    ));
    crate::private_fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// The merged state of `integration` written to a new folder below `temp` (behaviour 4): the tree through a
/// temporary index, nothing of the repository changed. Answers the folder and the workspace's
/// place in it.
pub fn materialize(
    temp: &Path,
    workspace: &Path,
    integration: &integrate::Integration,
) -> Result<(PathBuf, PathBuf), String> {
    let (ws, top) = super::locate(workspace)?;
    let dir = scratch(temp)?;
    let tree = dir.join("tree");
    let index = dir.join("index");
    let done = (|| {
        git(&ws, Some(&index), &["read-tree", &integration.tree])?;
        let prefix = format!("{}/", for_program(&tree).display());
        git(
            &top,
            Some(&index),
            &["checkout-index", "-a", "-f", &format!("--prefix={prefix}")],
        )?;
        Ok::<(), String>(())
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    let place = match ws.strip_prefix(&top) {
        Ok(rel) => tree.join(rel),
        Err(_) => tree.clone(),
    };
    Ok((dir, place))
}

/// Tests entry `name`'s merged state with `gates` (the workspace's own, behaviour 4): merges,
/// writes the tree to a throwaway folder, runs the gates there and removes the folder. With
/// `sandboxed` (the default, v2 behaviour 4a) every step runs inside the sandbox, and a sandbox
/// that cannot be applied refuses the test before any gate runs.
pub fn test(
    workspace: &Path,
    name: &str,
    gates: &Gates,
    all_tests: bool,
    sandboxed: bool,
    now: u64,
) -> Result<TestRecord, String> {
    let temp = std::env::temp_dir();
    test_in(&temp, workspace, name, gates, all_tests, sandboxed, now)
}

/// [`test`] with its throwaway folder below `temp`.
fn test_in(
    temp: &Path,
    workspace: &Path,
    name: &str,
    gates: &Gates,
    all_tests: bool,
    sandboxed: bool,
    now: u64,
) -> Result<TestRecord, String> {
    let integration = integrate::plan(workspace, name)?;
    let (dir, place) = materialize(temp, workspace, &integration)?;
    let confine = if sandboxed {
        match confine::sandbox(&dir, gates) {
            Ok(c) => Some(c),
            Err(why) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(format!("not tested: {why}"));
            }
        }
    } else {
        None
    };
    let selected: Vec<&check_gates::Gate> = gates.gates.iter().collect();
    let run =
        check_gates::run_gates_confined(&place, gates, &selected, all_tests, confine.as_ref());
    let _ = std::fs::remove_dir_all(&dir);
    Ok(TestRecord {
        head: integration.head,
        tip: integration.tip,
        tree: integration.tree,
        passed: run.passed,
        at: now,
        gates: run
            .gates
            .iter()
            .map(|g| GateOutcome {
                name: g.name.clone(),
                status: match g.status {
                    GateStatus::Passed => "passed",
                    GateStatus::Failed => "failed",
                    GateStatus::Skipped => "skipped",
                    GateStatus::NotRun => "not_run",
                }
                .to_owned(),
                reason: g.reason.clone(),
            })
            .collect(),
        sandboxed,
    })
}

pub mod confine;

#[cfg(test)]
mod tests;
