//! An agent that a self-hosted server runs in a container of its own (`SPEC-0348` v10.6 behaviour 38a,
//! `SPEC-0386` behaviours 67a, 67b, 67h, 67k): this host starts no process for it. It makes the agent's
//! worktree, asks the server, and speaks ACP over the way that the server opens. What the agent is and may
//! do says only the server's own file; here are its `id` and `name`.

use std::io::{Read, Write};

use serde_json::Value;

use super::{
    AgentDef, AgentHost, AgentSandbox, Begin, Entering, Launched, SharedConfig, Starter,
    WITHOUT_WORKTREE, WorkIn, adapter, canon, lock,
};
use crate::agent_control::Origin;
use crate::agent_worktree::{discard_fresh, prepare_own_git};

/// Where the agent knows its worktree (behaviour 67e).
pub const WORK: &str = "/agent/work";

/// An agent of the server's file, as the workspace knows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Offered {
    /// Its id.
    pub id: String,
    /// Its name for people.
    pub name: String,
}

/// The server, for the call of one person.
pub trait Outside: Send + Sync {
    /// The agents that its file defines.
    fn agents(&self) -> Vec<Offered>;
    /// Starts `agent` in the worktree named `worktree`, or says why not.
    fn open(&self, agent: &str, worktree: &str) -> Result<Agent, String>;
}

/// The way to an agent that the server started.
pub struct Agent {
    /// Its input; dropping it ends the agent.
    pub input: Option<Box<dyn Write + Send>>,
    /// Its output, which ends with it.
    pub output: Option<Box<dyn Read + Send>>,
    /// Ends it.
    pub end: Box<dyn Fn() + Send>,
    /// Why it ended, in the server's words, once it did.
    pub ended: Box<dyn FnMut() -> Option<String> + Send>,
}

/// The two names of the agent's worktree (behaviour 67h).
pub(super) struct Names {
    /// In the workspace.
    pub here: String,
    /// In the agent's container.
    pub there: String,
}

impl Names {
    /// In a message to the agent.
    pub fn outward(&self, message: &mut Value) {
        exchange(message, &self.here, &self.there);
    }

    /// In a message from it.
    pub fn inward(&self, message: &mut Value) {
        exchange(message, &self.there, &self.here);
    }
}

/// Puts `to` for `from` where a value is this path or begins with it and `/`.
fn exchange(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::String(s) => {
            let rest = s.strip_prefix(from);
            if let Some(rest) = rest.filter(|r| r.is_empty() || r.starts_with('/')) {
                *s = format!("{to}{rest}");
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|v| exchange(v, from, to)),
        Value::Object(all) => all.values_mut().for_each(|v| exchange(v, from, to)),
        _ => {}
    }
}

impl AgentDef {
    /// What the checks of a start look at for an agent of the server: nothing of it is defined here.
    pub fn offered(agent: &Offered) -> Self {
        Self {
            id: agent.id.clone(),
            name: Some(agent.name.clone()),
            command: std::path::PathBuf::new(),
            args: Vec::new(),
            env: Vec::new(),
            sandbox: AgentSandbox::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: adapter::AdapterSettings::default(),
        }
    }
}

impl AgentHost {
    /// Has the server start its `agent` for a caller that
    /// [`check_start`](crate::agent_control::Conductors::check_start) allowed, always in an agent worktree of
    /// its own. `shared` goes with its first prompt. Answers the hosted id.
    pub fn start_outside(
        &self,
        outside: &dyn Outside,
        agent: &Offered,
        shared: Option<SharedConfig>,
        max_agents: u32,
        origin: Origin,
    ) -> Result<String, String> {
        let not = |why: String| format!("agent `{}` is not started: {why}", agent.id);
        self.switched_on()?;
        let mut starting = super::starting::Starting::begin(&self.root)?;
        self.has_place(max_agents)?;
        let def = AgentDef::offered(agent);
        let limits = adapter::Effective::of(&def);
        let reports = limits.allows(adapter::Feature::Usage);
        self.ledger.refuse_start(&def.id, None, reports)?;
        let next = || {
            let mut started = lock(&self.started);
            *started += 1;
            *started
        };
        let mut n = next();
        let place = self
            .place(&def.id, &WorkIn::OwnWorktree, None, &mut n, next)
            // Here an agent has no other place.
            .map_err(|why| not(why.trim_end_matches(WITHOUT_WORKTREE).to_owned()))?;
        let Some((name, made)) = place.name.clone().zip(place.fresh.as_ref()) else {
            return Err(not(
                "an agent on a server works in a Git worktree, and the project holds no Git repository"
                    .into(),
            ));
        };
        let opened = prepare_own_git(&self.root, &name)
            .map_err(|e| format!("its own Git folder: {e}"))
            .and_then(|_| starting.process())
            .and_then(|()| self.switched_on())
            .and_then(|()| outside.open(&def.id, &name));
        let opened = opened.map_err(|why| {
            let _ = discard_fresh(&self.root, made);
            not(why)
        })?;
        let words = vec![
            format!(
                "the server runs `{}` in a container of its own, with a credential of its own; it knows its \
                 worktree as {WORK}",
                agent.name
            ),
            place.words(),
        ];
        let known_as = Names {
            here: canon(&place.cwd).to_string_lossy().into_owned(),
            there: WORK.to_owned(),
        };
        let caller = origin.conductor.clone();
        let entering = Entering {
            id: format!("{}-{n}", def.id),
            agent: def.id,
            launched: Launched::Outside(opened),
            place,
            tmp: None,
            session: None,
            known_as: Some(known_as),
            open_requests: None,
            mcp_servers: Vec::new(),
            shared_config: shared,
            listen_loopback: false,
            resumes: None,
            limits,
            carried: None,
            words,
        };
        let id = self.enter(entering, Begin::Acp, Starter::Caller(origin), &starting)?;
        self.conducted_by(&id, &caller);
        Ok(id)
    }
}
