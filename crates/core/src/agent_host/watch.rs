//! The agent host as the watchdog's host and the watchdog's round in the beat (`SPEC-0341` v3
//! behaviours 19–23, `SPEC-0348` open point 5). The watchdog observes the state, the progress
//! counter and the process of every hosted agent, wakes with the person's wake text only, never
//! answers a permission request or a question, and stops an escalated agent only when the person
//! configured it. v4: a dead agent that advertised `loadSession` is resumed from its saved
//! session through `session/load`, also after a restart (`SPEC-0341` v4 behaviours 24–28).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::sessions::{
    SavedAgentSession, belongs, hosted_number, load_sessions, save_sessions, sessions_file, sync,
};
use super::{AgentHost, AgentState, DIED};
use crate::Grant;
use crate::agent_watch::{
    self as watch, AgentLogFile, Liveness, Notice, Observation, SavedSession, WatchEvent, Watchdog,
    load_watch_config, load_watch_state, merge_watch_state, watch_files,
};
use crate::notifications::{Kind, NotificationRegistry};

/// How long a hung turn may take to end after `session/cancel` (behaviour 20).
pub const CANCEL_WAIT: Duration = Duration::from_secs(10);

/// How long a resumed agent may take to load its session (v4 behaviour 25).
pub const LOAD_WAIT: Duration = Duration::from_secs(30);

/// The watchdog's view of one agent host (behaviour 19) and its saved sessions (v4 behaviour 24).
pub struct HostWatch<'a> {
    host: &'a AgentHost,
    sessions: BTreeMap<String, SavedAgentSession>,
    grants: BTreeSet<Grant>,
    config_file: PathBuf,
}

fn watched_state(s: AgentState) -> watch::AgentState {
    match s {
        AgentState::Working => watch::AgentState::Working,
        AgentState::WaitingForApproval => watch::AgentState::WaitingForApproval,
        AgentState::WaitingForInput => watch::AgentState::WaitingForInput,
        AgentState::Idle => watch::AgentState::Idle,
        AgentState::Done => watch::AgentState::Done,
        AgentState::Failed => watch::AgentState::Failed,
        AgentState::Unknown => watch::AgentState::Unknown,
    }
}

impl watch::AgentHost for HostWatch<'_> {
    fn agents(&self) -> Vec<String> {
        // Saved sessions this host does not host are watched as gone (v4 behaviour 26).
        let mut ids: Vec<String> = self.host.list().into_iter().map(|s| s.id).collect();
        ids.extend(self.sessions.keys().cloned());
        ids
    }

    fn observe(&mut self, agent: &str) -> Observation {
        let Ok(s) = self.host.snapshot(agent) else {
            let saved = self.sessions.contains_key(agent);
            return Observation {
                state: watch::AgentState::Unknown,
                process: if saved {
                    Liveness::Gone
                } else {
                    Liveness::Unknown
                },
                progress: None,
                spent_cents: None,
            };
        };
        // A process that ended by itself with an error died with its task open (v3).
        let died = s.exited && s.state == AgentState::Failed && s.detail.starts_with(DIED);
        Observation {
            state: if died {
                watch::AgentState::Unknown
            } else {
                watched_state(s.state)
            },
            process: if s.exited {
                Liveness::Gone
            } else {
                Liveness::Alive
            },
            progress: Some(s.progress),
            // An agent whose sandbox lists no hosts can reach no paid service.
            spent_cents: s.sandbox.as_ref().filter(|b| b.hosts.is_empty()).map(|_| 0),
        }
    }

    fn saved_session(&self, agent: &str) -> Option<SavedSession> {
        let saved = self.sessions.get(agent)?;
        // Never another agent's session (v4 behaviour 28).
        if let Ok(s) = self.host.snapshot(agent)
            && !belongs(saved, &s, self.host)
        {
            return None;
        }
        Some(SavedSession {
            session: saved.session.clone(),
            rights: saved.rights.clone(),
            resumable: true,
        })
    }

    fn wake(&mut self, agent: &str, prompt: &str) -> Result<(), String> {
        let mut s = self.host.snapshot(agent)?;
        if s.state == AgentState::Working {
            self.host.cancel(agent)?;
            s = self
                .host
                .wait(agent, CANCEL_WAIT, |s| s.state != AgentState::Working)?;
        }
        // Only an idle agent gets the wake text: one that waits for the person is never
        // prompted in their place (behaviour 5).
        if s.state != AgentState::Idle {
            return Err(format!(
                "it is {} ({}), so it was not prompted",
                s.state.name(),
                s.detail
            ));
        }
        self.host.prompt(agent, prompt)
    }

    fn resume(
        &mut self,
        agent: &str,
        session: &str,
        rights: &BTreeSet<Grant>,
    ) -> Result<(), String> {
        let saved = self
            .sessions
            .get(agent)
            .ok_or("its saved session is gone")?
            .clone();
        let root = &self.host.root;
        let loaded = super::load_host_config(&self.config_file, root);
        let def = super::beat::find_agent(&loaded, Some(&saved.agent))?;
        let mut plan = super::plan(&def, root, |n| std::env::var_os(n))?;
        // The session goes on where it worked (v6 behaviour 47), whatever the definition says now.
        plan.work_in = match &saved.worktree {
            Some(name) => super::WorkIn::Worktree(name.clone()),
            None => super::WorkIn::Workspace,
        };
        // Ferris IDEA's server applies the workspace's grants now, so it goes only to an agent
        // whose rights are exactly those; anything narrower is resumed without it (v4 b. 25).
        let plan = if saved.ide_tools && *rights == self.grants {
            super::with_ide_tools(plan, &def, &loaded.config)?
        } else {
            plan
        };
        self.host
            .resume(&def, plan, loaded.config.max_agents, agent, session)?;
        let s = self.host.wait(agent, LOAD_WAIT, |s| {
            s.session_ready || s.exited || s.state.ended()
        })?;
        if s.session_ready && !s.exited && !s.state.ended() {
            return Ok(());
        }
        let why = if s.state.ended() || s.exited {
            s.detail.clone()
        } else {
            format!(
                "it did not load its session within {} s",
                LOAD_WAIT.as_secs()
            )
        };
        let _ = self.host.stop(agent);
        Err(why)
    }

    fn notify(&mut self, notice: &Notice) {
        let kind = if notice.kind == "escalated" {
            Kind::Error
        } else {
            Kind::Info
        };
        let text = format!(
            "Watchdog: agent `{}` {}: {}",
            notice.agent,
            notice.kind.replace('_', " "),
            notice.reason
        );
        NotificationRegistry::global().record(&self.host.root, &text, kind);
    }

    fn stop(&mut self, agent: &str) -> Result<(), String> {
        self.host.stop(agent).map(|_| ())
    }
}

struct Seconds<'a>(&'a dyn crate::scheduler::Clock);

impl watch::Clock for Seconds<'_> {
    fn now(&self) -> u64 {
        self.0.now()
    }
}

/// One round of the watchdog over `host`'s agents with the configuration, state and grants
/// beside `grant_file` read afresh; the state is merged into the saved one when it changed, so an
/// acknowledgement saved during the round is kept (behaviour 21).
pub fn round(
    host: &AgentHost,
    grant_file: &Path,
    clock: &dyn crate::scheduler::Clock,
) -> Vec<WatchEvent> {
    let root = &host.root;
    let (file, state_file) = watch_files(grant_file);
    let loaded = load_watch_config(&file, root);
    if !loaded.config.enabled {
        return Vec::new();
    }
    let grants = crate::load_agent_permissions(grant_file, root).allow;
    let (records, _) = load_watch_state(&state_file, root);
    // v4 behaviours 24 and 28: the saved sessions up to date, and new hosted ids after every
    // saved one.
    let file = sessions_file(grant_file);
    let (before, _) = load_sessions(&file, root);
    let mut sessions = before.clone();
    sync(host, &mut sessions, &grants, clock.now());
    if let Some(n) = sessions
        .keys()
        .chain(records.keys())
        .filter_map(|id| hosted_number(id))
        .max()
    {
        host.continue_ids_after(n);
    }
    let mut dog = Watchdog::new(loaded.config, grants.clone(), records.clone());
    let mut log = AgentLogFile { root: root.clone() };
    let mut view = HostWatch {
        host,
        sessions,
        grants,
        config_file: super::host_file(grant_file),
    };
    let events = dog.tick(&mut view, &Seconds(clock), &mut log);
    let mut sessions = view.sessions;
    sync(host, &mut sessions, &view.grants, clock.now());
    if sessions != before {
        let _ = save_sessions(&file, root, &sessions);
    }
    if dog.records != records {
        let _ = merge_watch_state(&state_file, root, &records, &dog.records);
    }
    events
}
