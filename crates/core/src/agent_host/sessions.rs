//! The sessions the beat saves so that the watchdog can resume a dead agent through ACP
//! `session/load` (`SPEC-0341` v4 behaviours 24, 26 and 28, `SPEC-0348` v5.8 behaviour 46). Only
//! agents that advertised `loadSession` are saved; the file holds no prompt, no output and no
//! credential.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{AgentHost, AgentSnapshot, AgentState, DIED, canon};
use crate::Grant;
use crate::permissions::GRANT_FILE;

/// The file beside the grant file (behaviour 24).
pub const SESSIONS_FILE: &str = "agent-sessions.json";

/// Most sessions kept per workspace (behaviour 24).
pub const SESSIONS_KEPT: usize = 32;

/// One saved session (behaviour 24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedAgentSession {
    /// The definition of `agent-host.toml` it was started from.
    pub agent: String,
    /// The agent's ACP session id.
    pub session: String,
    /// The rights it had: the workspace's grants when first saved if it got Ferris IDEA's tools.
    pub rights: BTreeSet<Grant>,
    /// Whether it got Ferris IDEA's tools.
    pub ide_tools: bool,
    /// The process id of the agent it was saved for.
    pub pid: u32,
    /// The start time of that agent (Unix seconds).
    pub started_at: u64,
    /// When it was first saved (Unix seconds).
    pub saved_at: u64,
    /// The agent worktree it worked in (`SPEC-0348` v6 behaviour 47); none when it worked in the
    /// workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SessionsFile {
    #[serde(default)]
    workspaces: BTreeMap<String, BTreeMap<String, SavedAgentSession>>,
}

/// The sessions file beside `grant_file`, with its prefix as the watchdog's files have.
pub fn sessions_file(grant_file: &Path) -> PathBuf {
    let name = grant_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name.strip_suffix(GRANT_FILE).unwrap_or("");
    grant_file.with_file_name(format!("{prefix}{SESSIONS_FILE}"))
}

fn read(file: &Path) -> Result<SessionsFile, String> {
    match std::fs::read_to_string(file) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(SessionsFile::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

fn key(root: &Path) -> String {
    canon(root).to_string_lossy().into_owned()
}

/// The saved sessions of `root` by hosted id; empty with the problem when the file is unreadable.
pub fn load_sessions(
    file: &Path,
    root: &Path,
) -> (BTreeMap<String, SavedAgentSession>, Option<String>) {
    match read(file) {
        Ok(mut s) => (s.workspaces.remove(&key(root)).unwrap_or_default(), None),
        Err(e) => (BTreeMap::new(), Some(e)),
    }
}

/// Saves the sessions of `root`, keeping other workspaces'; written through a temporary file and
/// a rename. Only the beat's process writes it (`SPEC-0341` behaviour 21).
pub fn save_sessions(
    file: &Path,
    root: &Path,
    sessions: &BTreeMap<String, SavedAgentSession>,
) -> Result<(), String> {
    let mut s = read(file).unwrap_or_default();
    if sessions.is_empty() {
        s.workspaces.remove(&key(root));
    } else {
        s.workspaces.insert(key(root), sessions.clone());
    }
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    crate::write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The number of a hosted id `<definition>-<n>` (behaviour 28).
pub fn hosted_number(id: &str) -> Option<u64> {
    super::id_number(id)
}

/// Whether the saved session belongs to the hosted agent `s`: the same process, or `s` is its
/// resume (behaviour 28).
pub fn belongs(saved: &SavedAgentSession, s: &AgentSnapshot, host: &AgentHost) -> bool {
    (saved.pid == s.pid && saved.started_at == s.started_at)
        || host.loaded_from(&s.id).as_deref() == Some(saved.session.as_str())
}

/// Brings the saved sessions up to date with `host`'s agents (behaviour 24): an open session of an
/// agent that advertised `loadSession` is saved, one that ended its session is removed, one that
/// died is kept; at most [`SESSIONS_KEPT`], the oldest dropped.
pub fn sync(
    host: &AgentHost,
    saved: &mut BTreeMap<String, SavedAgentSession>,
    grants: &BTreeSet<Grant>,
    now: u64,
) {
    for s in host.list() {
        let ours = saved.get(&s.id).is_some_and(|e| belongs(e, &s, host));
        if s.exited || s.state.ended() {
            let died = s.exited && s.state == AgentState::Failed && s.detail.starts_with(DIED);
            if !died {
                if ours {
                    saved.remove(&s.id);
                }
                continue;
            }
            // One that died before a round saved it is saved now; another's entry is kept.
            if saved.contains_key(&s.id) {
                continue;
            }
        }
        let Some(session) = host.resumable(&s.id) else {
            continue;
        };
        let kept = saved.get(&s.id).filter(|e| ours && e.session == session);
        let entry = SavedAgentSession {
            agent: s.agent.clone(),
            rights: kept.map_or_else(
                || {
                    if s.ide_tools {
                        grants.clone()
                    } else {
                        BTreeSet::new()
                    }
                },
                |e| e.rights.clone(),
            ),
            ide_tools: kept.map_or(s.ide_tools, |e| e.ide_tools),
            saved_at: kept.map_or(now, |e| e.saved_at),
            session,
            pid: s.pid,
            started_at: s.started_at,
            worktree: s.worktree.clone(),
        };
        saved.insert(s.id.clone(), entry);
    }
    while saved.len() > SESSIONS_KEPT {
        let oldest = saved
            .iter()
            .min_by_key(|(id, e)| (e.saved_at, (*id).clone()))
            .map(|(id, _)| id.clone());
        match oldest {
            Some(id) => saved.remove(&id),
            None => break,
        };
    }
}
