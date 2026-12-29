//! The AI relay of a self-hosted server (`SPEC-0386` behaviours 68 and 68g to 68i): made before anything
//! listens, reached from each running agent through its gateway, with the keys that people hand
//! over for as long as they are signed in. A key is never in a record, an answer or an event.

use std::sync::{Arc, Weak};
use std::time::Duration;

use ferris_idea_netguard::relay::hub::{Record, Recorder, Relay};
use ferris_idea_netguard::relay::provider::Upstream;
use ferris_idea_netguard::relay::{Refusal, Zeroizing};
use ferris_idea_operations::ai_use::AiUse;
use ferris_idea_operations::org::AiMode;
use ferris_idea_operations::selfhost::SelfHostConfig;
use ferris_idea_session::backend::Call;
use ferris_idea_session::{Backend, ErrorCode, Right, RpcError};
use ferris_idea_web::fetch;
use serde_json::{Value, json};

use super::status::not_a_guest;
use super::{Held, Project, Server, lock, person_of};
use crate::previews::May;

/// How often the server looks whether everyone whose key it holds is still signed in.
const LOOK: Duration = Duration::from_millis(500);

/// Makes the relay with what takes its records.
pub type MakeRelay = Box<dyn FnOnce(Recorder) -> Result<Relay, String> + Send>;

/// The relay and who may use it.
pub(super) struct Desk {
    pub relay: Arc<Relay>,
    pub may: May,
}

/// Everything the relay of `config` needs, read and checked; `None` when AI is off or nobody can start a
/// workspace. The error ends the server's start and holds no secret.
pub fn relay(config: &SelfHostConfig) -> Result<Option<MakeRelay>, String> {
    let org = config.organisation.clone();
    if org.ai == AiMode::Off || !config.starts_workspaces() {
        return Ok(None);
    }
    let paid = match &org.ai {
        AiMode::Capped { key, .. } => {
            let key = Zeroizing::new(
                key.read()
                    .map_err(|e| format!("organisation.ai_key: {e}"))?,
            );
            let usage = config.data_dir.join("usage");
            let ledger = usage.join("ai");
            for dir in [&usage, &ledger] {
                ferris_idea_session::reattach::private_dir(dir).map_err(|e| e.to_string())?;
            }
            Some((key, AiUse::open(&ledger)?))
        }
        _ => None,
    };
    let tls = fetch::native_roots().and_then(|roots| fetch::client(roots, true));
    let upstream = Upstream::new(tls.map_err(|e| format!("the way to the AI providers: {e}"))?);
    Ok(Some(Box::new(move |record| {
        Relay::new(org, paid, upstream, record)
    })))
}

fn refused(why: &Refusal) -> RpcError {
    let code = match why.status {
        400 => ErrorCode::Invalid,
        403 => ErrorCode::NotGranted,
        _ => ErrorCode::Unavailable,
    };
    RpcError::new(code, why.to_string())
}

impl Server {
    /// From now on the agents' AI requests go to the relay that `make` makes, for people whom `may`
    /// admits.
    pub fn relay(self: &Arc<Self>, may: May, make: MakeRelay) -> Result<(), String> {
        let me = Arc::downgrade(self);
        let relay = make(Arc::new(move |r| {
            // Without a server there is no log, so nothing leaves.
            me.upgrade().is_some_and(|me| me.record(r))
        }))?;
        let relay = Arc::new(relay);
        let (kept, admitted) = (Arc::downgrade(&relay), Arc::clone(&may));
        if self.relay.set(Desk { relay, may }).is_err() {
            return Err("the server has a relay already".into());
        }
        std::thread::spawn(move || forget(&kept, &admitted));
        Ok(())
    }

    /// Records a request (behaviour 68h); `false` when that was not possible, which ends its agent.
    fn record(self: &Arc<Self>, r: &Record) -> bool {
        // What a program inside can send without end is counted, not written one by one.
        if r.person.is_empty() || r.code == "ai_limit" {
            let mut held = lock(&self.held);
            let Held { agents, live, .. } = &mut *held;
            let of = agents.get(&r.workspace).map(|a| a.project());
            if let Some(live) = of.and_then(|project| live.get_mut(project)) {
                live.dropped.0 += 1;
            }
            return true;
        }
        let target = format!(
            "{}: agent {}, {} {}, {} bytes sent, {} received, {} units",
            r.project, r.workspace, r.provider, r.kind, r.sent, r.received, r.units
        );
        let outcome = if r.code.is_empty() {
            r.status.to_string()
        } else {
            r.code.clone()
        };
        let written = (self.audit)(&r.person, "ai.request", &target, &outcome);
        if !written {
            let agent = lock(&self.held).agents.get(&r.workspace).cloned();
            if let Some(agent) = agent {
                self.end_agent(&agent, "its requests cannot be recorded");
            }
        }
        written
    }
}

/// Forgets the keys of everyone who is not signed in any more, as long as the relay lives.
fn forget(relay: &Weak<Relay>, may: &May) {
    loop {
        std::thread::sleep(LOOK);
        let Some(relay) = relay.upgrade() else {
            return;
        };
        for person in relay.holders() {
            if !may(&person) {
                relay.leave(&person);
            }
        }
    }
}

impl Project {
    /// The relay; the refusal of behaviour 13 when AI is off.
    pub(super) fn ai(&self) -> Result<&Desk, RpcError> {
        self.server.relay.get().ok_or_else(|| {
            let org = &self.server.config.organisation;
            let why = format!(
                "ai_off: AI is switched off for organisation {}",
                org.id.as_str()
            );
            RpcError::new(ErrorCode::Unavailable, why)
        })
    }

    fn ai_status(&self, call: &Call) -> Result<Value, RpcError> {
        not_a_guest(call)?;
        if call.params.as_object().is_none_or(|p| !p.is_empty()) && !call.params.is_null() {
            return Err(RpcError::new(
                ErrorCode::Invalid,
                "`ai.status` takes no parameter",
            ));
        }
        let org = &self.server.config.organisation;
        let desk = self.server.relay.get();
        let keys = desk.map(|d| d.relay.keys_of(person_of(&call.peer)));
        Ok(json!({
            "mode": org.ai.name(),
            "providers": org.ai_providers,
            "counted": matches!(org.ai, AiMode::Capped { .. }),
            "keys": keys.unwrap_or_default(),
        }))
    }

    /// Takes or takes back the caller's key (behaviour 68i).
    fn ai_key(&self, call: &Call) -> Result<Value, RpcError> {
        not_a_guest(call)?;
        let invalid = |why: &str| RpcError::new(ErrorCode::Invalid, why);
        let known = |p: &serde_json::Map<String, Value>| {
            p.len() == 2 && p.contains_key("provider") && p.contains_key("key")
        };
        let shape = "`ai.key` takes `provider` and `key`, a text or null";
        if !call.params.as_object().is_some_and(known) {
            return Err(invalid(shape));
        }
        let provider = call.params["provider"]
            .as_str()
            .ok_or_else(|| invalid(shape))?;
        let desk = self.ai()?;
        let person = person_of(&call.peer);
        // Before anything is kept, so no key stays whose person cannot be watched.
        if !(desk.may)(person) {
            return Err(RpcError::new(
                ErrorCode::NotGranted,
                "a key needs a person who is signed in on this server and may run something",
            ));
        }
        // Before anything is said about it: no other word of the caller goes into a record.
        let allowed = &self.server.config.organisation.ai_providers;
        if !allowed.iter().any(|p| p == provider) {
            let why = "ai_provider: this provider is not in organisation.ai_providers";
            return Err(RpcError::new(ErrorCode::NotGranted, why));
        }
        let outcome = if call.params["key"].is_null() {
            "taken back"
        } else {
            "given"
        };
        if !(self.server.audit)(&call.peer, "ai.key", provider, outcome) {
            return Err(RpcError::new(
                ErrorCode::Unavailable,
                "the audit log cannot be written, so the key is not kept",
            ));
        }
        match &call.params["key"] {
            Value::Null => {
                desk.relay.take_back(person, provider);
            }
            Value::String(key) => {
                let key = Zeroizing::new(key.clone());
                let set = desk.relay.set_key(person, provider, key);
                set.map_err(|why| refused(&why))?;
            }
            _ => return Err(invalid(shape)),
        }
        Ok(json!({ "keys": desk.relay.keys_of(person) }))
    }
}

/// Binds `ai.status` and `ai.key` of `project`, which the server answers itself.
pub(super) fn bind(backend: &Backend, project: &Arc<Project>) {
    let p = Arc::clone(project);
    let status = move |call: &Call| p.ai_status(call);
    backend.register("ai", "ai.status", Right::View, Arc::new(status));
    let p = Arc::clone(project);
    let key = move |call: &Call| p.ai_key(call);
    backend.register_audited("ai", "ai.key", Right::Agents, Arc::new(key));
}
