//! The family `container` (`SPEC-0386` behaviour 52): what a project's people learn about its
//! workspace, and the start and stop they ask for. Everything beyond the state, the step of a start and
//! the time of the end needs the right `run`, since it may hold words of the engine or the project.

use std::sync::Arc;

use ferris_idea_operations::activity::SuspendReason;
use ferris_idea_operations::last_start::Change;
use ferris_idea_operations::month::rfc3339;
use ferris_idea_operations::workspace::{Cause, State};
use ferris_idea_session::{Backend, Call, ErrorCode, Right, RpcError};
use serde_json::{Value, json};

use super::{Held, Project, STARTING, Server, cause_text, lock};

/// The start of a workspace as its people see it; it stays until the next one.
pub(super) struct Begun {
    /// What is being done now.
    pub step: &'static str,
    /// The image it runs, by digest.
    pub image: String,
    /// Who asked, by their name; the list on the disk has only their id (behaviour 56).
    pub by: String,
    /// Who asked for its stop, by their name too.
    pub stopped_by: Option<String>,
    /// What differs from the project's last start (behaviour 53).
    pub changes: Vec<Change>,
}

/// The name in a peer, `person:<id>:<name>` or `device:<fingerprint>:<name>`, else the peer.
pub(super) fn name_of(peer: &str) -> &str {
    let known = peer.starts_with("person:") || peer.starts_with("device:");
    peer.splitn(3, ':')
        .nth(2)
        .filter(|name| known && !name.is_empty())
        .unwrap_or(if known { "someone" } else { peer })
}

/// Why a running workspace ends next.
pub(super) fn end_name(why: SuspendReason) -> &'static str {
    match why {
        SuspendReason::Idle => "idle",
        SuspendReason::MaxRuntime => "longest-runtime",
    }
}

/// Binds `container.status`, `container.plan`, `container.start` and `container.stop` of `project` on its `backend`.
pub(super) fn bind(backend: &Backend, project: &Arc<Project>) {
    let p = Arc::clone(project);
    let status = move |call: &Call| {
        plain(call)?;
        Ok(p.status(&call.rights))
    };
    backend.register(
        "container",
        "container.status",
        Right::View,
        Arc::new(status),
    );
    let p = Arc::clone(project);
    let plan = move |call: &Call| {
        plain(call)?;
        p.plan_for(&call.peer, &call.rights)
    };
    backend.register("container", "container.plan", Right::Run, Arc::new(plan));
    let p = Arc::clone(project);
    let start = move |call: &Call| {
        plain(call)?;
        match p.start_for(&call.peer, &call.rights) {
            Err(e) if e.message != STARTING => Err(e),
            _ => Ok(p.status(&call.rights)),
        }
    };
    backend.register_audited("container", "container.start", Right::Run, Arc::new(start));
    let p = Arc::clone(project);
    let stop = move |call: &Call| {
        plain(call)?;
        p.stop_for(&call.peer, &call.rights)?;
        Ok(p.status(&call.rights))
    };
    backend.register_audited("container", "container.stop", Right::Run, Arc::new(stop));
}

/// Refuses a guest of the room.
pub(super) fn not_a_guest(call: &Call) -> Result<(), RpcError> {
    let backend = call.session.backend_now();
    let seat = backend.and_then(|b| b.room_seat(call.session.id()));
    if seat.is_some_and(|s| s.guest) {
        return Err(RpcError::new(
            ErrorCode::NotGranted,
            "a guest of the room gets files, documents and the room only",
        ));
    }
    Ok(())
}

/// Refuses a guest of the room and any parameter.
fn plain(call: &Call) -> Result<(), RpcError> {
    not_a_guest(call)?;
    match &call.params {
        Value::Null => Ok(()),
        Value::Object(p) if p.is_empty() => Ok(()),
        _ => Err(RpcError::new(
            ErrorCode::Invalid,
            "`container` methods take no parameter",
        )),
    }
}

impl Project {
    /// The workspace's state for a session with `rights`.
    pub fn status(&self, rights: &[Right]) -> Value {
        let (view, run) = self.server.states(&self.name);
        if rights.contains(&Right::Run) {
            run
        } else {
            view
        }
    }

    /// The start does `step` now.
    pub(super) fn step(&self, step: &'static str) {
        if let Some(begun) = lock(&self.server.held).begun.get_mut(&self.name) {
            begun.step = step;
        }
        self.server.changed(&self.name, None);
    }
}

impl Server {
    /// The state of the workspace of `project`: for every session, and for one with `run`.
    fn states(&self, project: &str) -> (Value, Value) {
        let mut held = lock(&self.held);
        let Held {
            list,
            books,
            live,
            begun,
            ..
        } = &mut *held;
        let state = list.state(project);
        let begun = begun.get(project);
        let (name, reason) = match &state {
            State::Stopped => ("stopped", None),
            State::Starting => ("starting", None),
            State::Running => ("running", None),
            // None is taken over from the server before this one: it is being removed.
            State::Checking => ("stopping", None),
            State::Stopping(Cause::Person(_)) => {
                let who = begun.and_then(|b| b.stopped_by.as_deref());
                let who = who.unwrap_or("someone");
                ("stopping", Some(format!("asked for by {who}")))
            }
            State::Stopping(cause) => ("stopping", Some(cause_text(cause))),
            State::Failed(why) => ("failed", Some(why.clone())),
        };
        let mut view = json!({"state": name});
        if let (State::Starting, Some(begun)) = (&state, begun) {
            view["step"] = begun.step.into();
        }
        if let Some((why, at)) = list.ends(project) {
            view["ends"] = json!({"at": rfc3339(at), "why": end_name(why)});
        }
        let mut run = view.clone();
        if let Some(reason) = reason {
            run["reason"] = reason.into();
        }
        if let (false, Some(begun)) = (state == State::Stopped, begun) {
            run["image"] = begun.image.clone().into();
            run["starter"] = begun.by.clone().into();
            run["changes"] = json!(begun.changes);
        }
        if let Some(live) = live.get(project) {
            run["runtime"] = live.started.runtime.clone().into();
            if state == State::Running {
                run["folder"] = live.place.folder.clone().into();
            }
        }
        let c = &self.config;
        let egress = c.egress_allow.iter();
        run["egress"] = egress
            .map(|e| json!({"host": e.host, "port": e.port}))
            .collect();
        run["vcpus"] = c.vcpus.into();
        run["memory_mib"] = c.memory_mib.into();
        if let Some(meter) = books.even_unwritten() {
            let used = meter.used_by(project, self.now());
            run["use"] =
                json!({"vcpu_seconds": used.vcpu_seconds, "mib_seconds": used.mib_seconds});
        }
        (view, run)
    }

    /// Tells the people of `project` its workspace's state, each by their rights; with a `notice` only
    /// those who may run something (behaviour 69). In order, so the last one said is the state.
    pub(super) fn changed(&self, project: &str, notice: Option<&Value>) {
        let _in_order = lock(&self.telling);
        let served = lock(&self.projects)
            .get(project)
            .and_then(std::sync::Weak::upgrade);
        let backend = served
            .as_ref()
            .and_then(|p| p.backend.get())
            .and_then(ferris_idea_session::backend::WeakBackend::upgrade);
        let Some(backend) = backend else {
            return;
        };
        let (view, mut run) = self.states(project);
        if let (Some(Value::Object(notice)), Some(run)) = (notice, run.as_object_mut()) {
            run.extend(notice.clone());
        }
        backend.notify_by_rights("container.changed", |rights| {
            if rights.contains(&Right::Run) {
                Some(run.clone())
            } else {
                notice.is_none().then(|| view.clone())
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::name_of;

    /// Behaviour 52: people are named by their name, and an id is never shown for one.
    #[test]
    fn who_started_it_is_named_without_an_id() {
        assert_eq!(name_of("person:7f3a:Ada: Lovelace"), "Ada: Lovelace");
        assert_eq!(name_of("device:ab12:Ada's iPad"), "Ada's iPad");
        assert_eq!(name_of("person:7f3a"), "someone");
        assert_eq!(name_of("owner"), "owner");
    }
}
