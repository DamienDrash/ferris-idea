//! Who holds the agents of a project whose window closed (`SPEC-0393` behaviours 1, 2, 4, 6, 7 and
//! 20): the running program, by the person's answer when the window closed, and never by who
//! happened to touch the project. One keeper per process.
//!
//! It decides over going on or ending and over nothing else: it answers no request, sends no
//! message and starts no agent. What is queued is sent by the sessions' own clock
//! ([`crate::ai_sessions`]) after the same checks as with the window; limits and Stop All Agents are
//! kept by the agents' host.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::agent_host::{self, AgentHost, AgentState};
use crate::agent_terminals;
use crate::ai_sessions::{self, Registry};

/// What becomes of a project's agents when its window closes. Only the person chooses
/// [`Self::Keep`]; whoever does not know of a choice says [`Self::Stop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtClose {
    /// They go on without a window until they end, are stopped, or the program quits.
    Keep,
    /// Nobody was asked, since none was at work (behaviour 6): those that wait for their next message
    /// stay with their sessions. A start still under way ends, and none begins until the project has
    /// a window again: the person did not say that it may go on.
    KeepWaiting,
    /// They end with what they started.
    Stop,
}

/// A project whose window closed with [`AtClose::Keep`].
#[derive(Debug)]
struct Held {
    root: PathBuf,
    host: Arc<AgentHost>,
    /// Holds the sessions with their queues, and the clock that sends them.
    _sessions: Arc<Registry>,
}

static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());

fn held() -> MutexGuard<'static, Vec<Held>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn canon(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// Takes the project at `root` out. Dropped by the caller, not under the lock: the last holder of a
/// host ends its agents.
fn take(root: &Path) -> Option<Held> {
    let mut all = held();
    let at = all.iter().position(|h| h.root == root)?;
    Some(all.remove(at))
}

/// The window of the project at `root` closed. Does not wait for an agent that ends. With
/// [`AtClose::Keep`] the project is held also while none runs: a start may still be under way.
pub fn window_closed(root: &Path, agents: AtClose) {
    let root = canon(root);
    match agents {
        AtClose::Stop => {
            agent_host::ending::end_agents_of(&root);
            drop(take(&root));
        }
        AtClose::Keep | AtClose::KeepWaiting => {
            if agents == AtClose::KeepWaiting {
                agent_host::starting::project_closed(&root);
            }
            // Made before the list is locked: a registry reads the project's files.
            let sessions = ai_sessions::shared(&root);
            let host = agent_host::shared(&root);
            let mut all = held();
            if !all.iter().any(|h| h.root == root) {
                all.push(Held {
                    root,
                    host,
                    _sessions: sessions,
                });
            }
        }
    }
}

/// The project at `root` has a window again: it shows the agents that went on (behaviour 4), and
/// agents may start there.
pub fn window_opened(root: &Path) {
    let root = canon(root);
    agent_host::starting::project_opened(&root);
    // The host stays with its sessions, which the process keeps; none of its agents ends.
    drop(take(&root));
}

/// Whether the project at `root` is held here because its window closed.
pub fn without_window(root: &Path) -> bool {
    let root = canon(root);
    held().iter().any(|h| h.root == root)
}

/// An agent that runs in a project without a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptAgent {
    /// Its hosted id.
    pub id: String,
    /// Its state as its host sees it now.
    pub state: AgentState,
}

/// A project without a window in which agents run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The project's canonical folder.
    pub root: PathBuf,
    /// Its agents whose process runs.
    pub agents: Vec<KeptAgent>,
}

impl Kept {
    /// Agents on a turn; one whose state nobody can tell counts, since it may work.
    pub fn working(&self) -> usize {
        self.count(|s| matches!(s, AgentState::Working | AgentState::Unknown))
    }

    /// Agents that wait for the person's answer to a request.
    pub fn waiting(&self) -> usize {
        self.count(|s| s == AgentState::WaitingForApproval)
    }

    fn count(&self, which: impl Fn(AgentState) -> bool) -> usize {
        self.agents.iter().filter(|a| which(a.state)).count()
    }
}

/// The projects without a window in which an agent runs, in the order their windows closed.
pub fn kept() -> Vec<Kept> {
    let hosts: Vec<(PathBuf, Arc<AgentHost>)> = held()
        .iter()
        .map(|h| (h.root.clone(), h.host.clone()))
        .collect();
    hosts
        .into_iter()
        .map(|(root, host)| Kept {
            agents: host
                .list()
                .into_iter()
                .filter(|s| !s.exited)
                .map(|s| KeptAgent {
                    id: s.id,
                    state: s.state,
                })
                .chain(
                    agent_terminals::held_in(&root)
                        .into_iter()
                        .map(|(id, state)| KeptAgent { id, state }),
                )
                .collect(),
            root,
        })
        .filter(|k| !k.agents.is_empty())
        .collect()
}

/// **Use AI features** changed: what a window does for the agents of its project, for those that
/// have none (behaviour 20). Switched off, they are stopped and none starts.
pub fn set_ai_features(on: bool) {
    let hosts: Vec<Arc<AgentHost>> = held().iter().map(|h| h.host.clone()).collect();
    for host in hosts {
        host.set_ai_features(on);
    }
    if !on {
        agent_terminals::ai_features_off();
    }
}

#[cfg(test)]
mod tests;
