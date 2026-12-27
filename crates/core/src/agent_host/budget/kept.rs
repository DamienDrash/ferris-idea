//! The kept sums of the budget across agents (`SPEC-0348` v9.7 behaviour 66): `agent-budget.json`
//! beside `agent-host.toml`, owner-only, written by the host alone and whole, read again before
//! each check. A missing or broken file is never written over here; the ledger counts it as the
//! cap reached.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::HOST_FILE;

/// The file's name beside `agent-host.toml`.
pub const SUMS_FILE: &str = "agent-budget.json";
/// The newest hosted agents whose caller is kept per workspace.
pub const AGENTS_KEPT: usize = 500;
use crate::file_lock::Held;
/// The longest wait for the lock of the sums file (v10 behaviour 68).
pub use crate::file_lock::LOCK_WAIT;

/// The sums of one workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sums {
    /// The use of all its agents, in millionths of a US dollar.
    pub total_micros: u64,
    /// Each caller's use.
    pub conductors: BTreeMap<String, u64>,
    /// Which caller started which hosted agent, the newest last.
    pub agents: Vec<(String, String)>,
    /// The use of each agent session against the session budgets, the newest last (`SPEC-0367`
    /// v2 behaviours 10 and 12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<(String, SessionUse)>,
    /// The share of its conductor's budget each delegate holds while it runs (v2 behaviour 11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shares: BTreeMap<String, Share>,
    /// Turns that reported their use without a price in USD (`SPEC-0348` v10.7 behaviour 69); the
    /// sums above do not contain them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unpriced_turns: u64,
    /// Those of them that ended while a cap was set, by caller (empty: the person's own agents).
    /// While there are any, the caps they count toward count as reached.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unjudged: BTreeMap<String, u64>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// What one agent session used (`SPEC-0367` v2 behaviour 10).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionUse {
    /// Tool calls the agent reported.
    pub calls: u64,
    /// Files its completed edits, deletions and moves named.
    pub files: u64,
    /// Seconds it ran.
    pub seconds: u64,
}

/// A delegate's share of its conductor's budget (`SPEC-0367` v2 behaviour 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Share {
    /// The conductor.
    pub caller: String,
    /// The share, in millionths of a US dollar.
    pub share_micros: u64,
    /// What the delegate spent of it.
    pub spent_micros: u64,
}

impl Sums {
    /// The caller that started hosted agent `id`.
    pub fn caller_of(&self, id: &str) -> Option<String> {
        self.agents
            .iter()
            .rev()
            .find(|(a, _)| a == id)
            .map(|(_, c)| c.clone())
    }

    /// Records that `caller` started `id`.
    pub fn record(&mut self, id: &str, caller: &str) {
        self.agents.retain(|(a, _)| a != id);
        self.agents.push((id.to_owned(), caller.to_owned()));
        let over = self.agents.len().saturating_sub(AGENTS_KEPT);
        self.agents.drain(..over);
    }

    /// The part of `caller`'s cap `cap` that is neither spent nor held as a share by one of its
    /// running delegates (`SPEC-0367` v2 behaviour 11).
    pub fn unallocated(&self, caller: &str, cap: u64) -> u64 {
        let spent = self.conductors.get(caller).copied().unwrap_or(0);
        let held: u64 = self
            .shares
            .values()
            .filter(|s| s.caller == caller)
            .map(|s| s.share_micros.saturating_sub(s.spent_micros))
            .sum();
        cap.saturating_sub(spent).saturating_sub(held)
    }

    /// The use of session `key` (0 for one not seen yet).
    pub fn session(&self, key: &str) -> SessionUse {
        self.sessions
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, u)| *u)
            .unwrap_or_default()
    }

    /// Adds `more` to the use of session `key`, which becomes the newest.
    pub fn use_session(&mut self, key: &str, more: SessionUse) {
        let mut u = self.session(key);
        u.calls = u.calls.saturating_add(more.calls);
        u.files = u.files.saturating_add(more.files);
        u.seconds = u.seconds.saturating_add(more.seconds);
        self.sessions.retain(|(k, _)| k != key);
        self.sessions.push((key.to_owned(), u));
        let over = self.sessions.len().saturating_sub(AGENTS_KEPT);
        self.sessions.drain(..over);
    }

    /// Counts a turn of hosted agent `id` without a price; `capped`: while a cap was set.
    pub fn unpriced(&mut self, id: &str, capped: bool) {
        self.unpriced_turns = self.unpriced_turns.saturating_add(1);
        if capped {
            let caller = self.caller_of(id).unwrap_or_default();
            let n = self.unjudged.entry(caller).or_default();
            *n = n.saturating_add(1);
        }
    }

    /// Adds `cost` of hosted agent `id` to the total and its caller's sum.
    pub fn add(&mut self, id: &str, cost: u64) {
        if let Some(s) = self.shares.get_mut(id) {
            s.spent_micros = s.spent_micros.saturating_add(cost);
        }
        self.total_micros = self.total_micros.saturating_add(cost);
        if let Some(c) = self.caller_of(id) {
            let sum = self.conductors.entry(c).or_default();
            *sum = sum.saturating_add(cost);
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SumsFile {
    workspaces: BTreeMap<String, Sums>,
}

/// The sums file beside the person's `host_file`, with its prefix.
pub fn sums_file(host_file: &Path) -> PathBuf {
    let name = host_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name.strip_suffix(HOST_FILE).unwrap_or("");
    host_file.with_file_name(format!("{prefix}{SUMS_FILE}"))
}

fn read_file(path: &Path) -> Result<SumsFile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("{} is missing", path.display()),
        _ => format!("{} cannot be read: {e}", path.display()),
    })?;
    serde_json::from_str(&text).map_err(|e| format!("{} is broken: {e}", path.display()))
}

/// The sums of workspace `root` (0 for a workspace the file does not name yet).
pub fn read(path: &Path, root: &Path) -> Result<Sums, String> {
    let key = root.to_string_lossy();
    Ok(read_file(path)?
        .workspaces
        .get(key.as_ref())
        .cloned()
        .unwrap_or_default())
}

fn write_file(path: &Path, file: &SumsFile) -> Result<(), String> {
    let text = serde_json::to_string(file).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let written = crate::private_fs::create_new(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map_err(|e| format!("{} cannot be written: {e}", path.display()))
}

/// The lock file beside the sums file `path` (v10 behaviour 68).
pub fn lock_file(path: &Path) -> PathBuf {
    path.with_extension("json.lock")
}

/// The file beside the lock file whose lock says who has the sums next (v10.4 behaviour 68a).
pub fn next_file(path: &Path) -> PathBuf {
    path.with_extension("json.next")
}

/// Takes the lock beside `path` ([`crate::file_lock::take`]); who waits goes before the process
/// that just changed the sums (v10.4).
pub(super) fn locked(path: &Path) -> Result<Held, String> {
    crate::file_lock::take(&lock_file(path), &next_file(path))
}

/// Changes the sums of workspace `root` and writes the whole file again, under the lock;
/// refused for a missing or broken file, which stays as it is, and without the lock in time.
pub fn update(path: &Path, root: &Path, change: impl FnOnce(&mut Sums)) -> Result<(), String> {
    let _held = locked(path)?;
    let mut file = read_file(path)?;
    change(
        file.workspaces
            .entry(root.to_string_lossy().into_owned())
            .or_default(),
    );
    write_file(path, &file)
}

/// The person's file sets no cap: turns without a price no longer hold one (v10.7 behaviour 69).
pub fn accept_unpriced(path: &Path, root: &Path) {
    if read(path, root).is_ok_and(|s| !s.unjudged.is_empty()) {
        // One that cannot be written stays: the cap then still counts as reached.
        let _ = update(path, root, |s| s.unjudged.clear());
    }
}

/// Makes an empty sums file where none is, as the person's file sets no cap (behaviour 66).
pub fn make_if_missing(path: &Path) {
    let Ok(_held) = locked(path) else {
        return;
    };
    if std::fs::symlink_metadata(path).is_err() {
        let _ = write_file(path, &SumsFile::default());
    }
}
