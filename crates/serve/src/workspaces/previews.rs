//! The family `preview` (`SPEC-0387` behaviour 43): a person publishes a port of the running workspace
//! for themselves, opens it with a ticket and takes it back. Each connection goes through the
//! workspace's gateway, after the workspace was checked again (behaviour 39), and ends with the
//! workspace, with the publication or with the person's sign-in.

use std::sync::{Arc, Mutex};

use ferris_idea_containers::devcontainer::guard::PortError;
use ferris_idea_host::workspace::STOPPED;
use ferris_idea_netguard::proxy::{AUTH_PATH, Dial, NoWire, Route, Wire};
use ferris_idea_netguard::{Audience, Preview, Visibility, WorkspaceId, auth::TICKET_SECONDS};
use ferris_idea_operations::workspace::State;
use ferris_idea_session::backend::WeakBackend;
use ferris_idea_session::{Backend, Call, ErrorCode, Right, RpcError};
use serde_json::{Value, json};

use super::status::{name_of, not_a_guest};
use super::{Live, Project, Server, lock, person_of, unavailable};
use crate::previews::Desk;

/// Most ports of one workspace published at once.
const MOST: usize = 16;

/// Who published a port.
#[derive(Clone)]
pub(super) struct Published {
    /// Without their name (`SPEC-0386` behaviour 56).
    person: String,
    name: String,
}

/// Binds the methods of `project` on its `backend`. All need `run`: a preview shows what runs.
pub(super) fn bind(backend: &Backend, project: &Arc<Project>) {
    let p = Arc::clone(project);
    let list = move |call: &Call| p.previews(call);
    backend.register("preview", "preview.list", Right::Run, Arc::new(list));
    let p = Arc::clone(project);
    let publish = move |call: &Call| p.publish(call);
    backend.register_audited("preview", "preview.publish", Right::Run, Arc::new(publish));
    let p = Arc::clone(project);
    let remove = move |call: &Call| p.unpublish(call);
    backend.register_audited("preview", "preview.remove", Right::Run, Arc::new(remove));
    let p = Arc::clone(project);
    let open = move |call: &Call| p.open_preview(call);
    backend.register_audited("preview", "preview.open", Right::Run, Arc::new(open));
}

fn invalid(message: &str) -> RpcError {
    RpcError::new(ErrorCode::Invalid, message)
}

/// The port a call names; `visibility` is taken only where `publishes`, and only as `private`.
fn port_of(params: &Value, publishes: bool) -> Result<u16, RpcError> {
    let wrong = || invalid("`port` is a number from 1 to 65535, and nothing else is taken");
    let params = params.as_object().ok_or_else(wrong)?;
    for (key, value) in params {
        match key.as_str() {
            "port" => {}
            "visibility" if publishes => {
                if value != "private" {
                    return Err(invalid(
                        "a preview is `private`, for the person who publishes it; `room` and \
                         `public` do not exist yet",
                    ));
                }
            }
            _ => return Err(wrong()),
        }
    }
    let port = params.get("port").and_then(Value::as_u64);
    let port = port.and_then(|p| u16::try_from(p).ok()).filter(|p| *p != 0);
    port.ok_or_else(wrong)
}

fn preview(workspace: &str, port: u16) -> Result<Preview, RpcError> {
    let workspace = WorkspaceId::new(workspace)
        .map_err(|_| RpcError::new(ErrorCode::Internal, "the workspace has no preview name"))?;
    Ok(Preview { workspace, port })
}

impl Server {
    /// From now on ports can be published at `desk`; without one they cannot.
    pub fn previews(self: &Arc<Self>, desk: Arc<Desk>) {
        let _ = desk.server.set(Arc::downgrade(self));
        let _ = self.desk.set(desk);
    }

    /// The published ports of every running workspace, by project and port.
    pub(crate) fn published(&self, desk: &Desk) -> Vec<Value> {
        let held = lock(&self.held);
        let mut projects: Vec<_> = held.live.iter().collect();
        projects.sort_unstable_by_key(|(name, _)| *name);
        let mut all = Vec::new();
        for (name, live) in projects {
            for (port, by) in &live.published {
                if let Ok(of) = preview(&live.place.workspace, *port) {
                    all.push(
                        json!({"project": name, "port": port, "host": desk.domain.host(&of),
                        "visibility": "private", "by": by.name}),
                    );
                }
            }
        }
        all
    }

    /// Takes back every port of a workspace that ends.
    pub(super) fn unpublish_all(&self, workspace: &str) {
        if let (Some(desk), Ok(workspace)) = (self.desk.get(), WorkspaceId::new(workspace)) {
            let _one = lock(&desk.changing);
            for preview in desk.proxy.published(&workspace) {
                desk.proxy.remove(&preview);
            }
        }
    }
}

impl Project {
    fn desk(&self) -> Result<&Arc<Desk>, RpcError> {
        let off = "previews are off; the server's operator sets [previews] in its file";
        self.server.desk.get().ok_or_else(|| unavailable(off))
    }

    /// The desk and the person who calls, who must be signed in on the server.
    fn publisher(&self, call: &Call) -> Result<(&Arc<Desk>, String), RpcError> {
        not_a_guest(call)?;
        let desk = self.desk()?;
        let person = person_of(&call.peer).to_owned();
        if !self.access(desk, &person)() {
            return Err(RpcError::new(
                ErrorCode::NotGranted,
                "a preview needs a person who is signed in on this server and may run something",
            ));
        }
        Ok((desk, person))
    }

    /// What `read` finds in the workspace while it runs.
    fn running<T>(&self, read: impl FnOnce(&mut Live) -> T) -> Result<T, RpcError> {
        let mut held = lock(&self.server.held);
        let runs = held.list.state(&self.name) == State::Running;
        let live = held.live.get_mut(&self.name).filter(|_| runs);
        live.map(read).ok_or_else(|| unavailable(STOPPED))
    }

    fn shown(desk: &Desk, of: &Preview, by: &Published, person: &str) -> Value {
        json!({"port": of.port, "host": desk.domain.host(of), "visibility": "private",
            "by": by.name, "mine": by.person == person})
    }

    fn previews(&self, call: &Call) -> Result<Value, RpcError> {
        not_a_guest(call)?;
        if call.params.as_object().is_none_or(|p| !p.is_empty()) && !call.params.is_null() {
            return Err(invalid("`preview.list` takes no parameter"));
        }
        let Some(desk) = self.server.desk.get() else {
            return Ok(json!({"on": false, "previews": []}));
        };
        let all = self.running(|l| (l.place.workspace.clone(), l.published.clone()));
        // Nothing is published while nothing runs.
        let (workspace, published) = all.unwrap_or_default();
        let person = person_of(&call.peer);
        let shown = published.iter().map(|(port, by)| {
            Ok::<_, RpcError>(Self::shown(desk, &preview(&workspace, *port)?, by, person))
        });
        let shown = shown.collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"on": true, "previews": shown}))
    }

    /// Publishes a port for the caller alone. Publishing it again changes nothing.
    fn publish(&self, call: &Call) -> Result<Value, RpcError> {
        let port = port_of(&call.params, true)?;
        let (desk, person) = self.publisher(call)?;
        let _one = lock(&desk.changing);
        let (workspace, before, count) = self.running(|l| {
            let before = l.published.get(&port).cloned();
            (l.place.workspace.clone(), before, l.published.len())
        })?;
        let of = preview(&workspace, port)?;
        match before {
            Some(by) if by.person == person => return Ok(Self::shown(desk, &of, &by, &person)),
            Some(_) => {
                return Err(RpcError::new(
                    ErrorCode::Conflict,
                    "another person published this port",
                ));
            }
            None if count >= MOST => {
                return Err(unavailable(format!(
                    "a workspace publishes at most {MOST} ports; remove one first"
                )));
            }
            None => {}
        }
        // What cannot be recorded does not happen.
        if !(self.server.audit)(&call.peer, "preview.publish", &self.target(port), "private") {
            return Err(unavailable("the audit log does not take the record"));
        }
        let by = Published {
            person: person.clone(),
            name: name_of(&call.peer).to_owned(),
        };
        let shown = Self::shown(desk, &of, &by, &person);
        self.running(|live| {
            let route = Route {
                dial: dial(self.access(desk, &person), live, port),
                visibility: Visibility::Private,
                audience: Audience {
                    owner: person.clone(),
                    room: Default::default(),
                },
            };
            live.published.insert(port, by);
            // Under the lock: a workspace that ends takes back what its list held before.
            desk.proxy.publish(of, route);
        })?;
        Ok(shown)
    }

    /// Takes a port back and closes its connections. Whoever may stop the workspace may do this too.
    fn unpublish(&self, call: &Call) -> Result<Value, RpcError> {
        let port = port_of(&call.params, false)?;
        not_a_guest(call)?;
        self.desk()?;
        if !self.take_back(port, |_| true, &call.peer, "removed")? {
            return Err(RpcError::new(
                ErrorCode::NotFound,
                "this port is not published",
            ));
        }
        Ok(json!({"port": port}))
    }

    /// A ticket for the caller's own preview: the page posts it to `url` as the form field `ticket`.
    fn open_preview(&self, call: &Call) -> Result<Value, RpcError> {
        let port = port_of(&call.params, false)?;
        let (desk, person) = self.publisher(call)?;
        let (workspace, by) =
            self.running(|l| (l.place.workspace.clone(), l.published.get(&port).cloned()))?;
        // Another person's port gives the answer of one that is not published.
        by.filter(|by| by.person == person).ok_or_else(|| {
            RpcError::new(ErrorCode::NotFound, "you have not published this port")
        })?;
        let host = desk.domain.host(&preview(&workspace, port)?);
        let ticket = desk.keys.ticket(&host, &person, crate::identity::now());
        let ticket = ticket.map_err(|e| unavailable(e.to_string()))?;
        Ok(
            json!({"url": format!("https://{host}{AUTH_PATH}"), "ticket": ticket,
            "seconds": TICKET_SECONDS}),
        )
    }

    /// Takes back the ports whose person is signed in no more, or may run nothing any more.
    pub(super) fn withdraw(&self, seen: &Live) {
        let Some(desk) = self.server.desk.get() else {
            return;
        };
        for (port, by) in &seen.published {
            if !self.access(desk, &by.person)() {
                let same = |now: &Published| now.person == by.person;
                let _ = self.take_back(*port, same, "server", "its person may use it no more");
            }
        }
    }

    fn take_back(
        &self,
        port: u16,
        which: impl Fn(&Published) -> bool,
        peer: &str,
        outcome: &str,
    ) -> Result<bool, RpcError> {
        let desk = self.desk()?;
        let _one = lock(&desk.changing);
        let gone = self.running(|l| {
            l.published.get(&port).filter(|by| which(by))?;
            l.published.remove(&port);
            Some(l.place.workspace.clone())
        })?;
        let Some(workspace) = gone else {
            return Ok(false);
        };
        desk.proxy.remove(&preview(&workspace, port)?);
        // Closing needs no record to be allowed.
        (self.server.audit)(peer, "preview.remove", &self.target(port), outcome);
        Ok(true)
    }

    /// Whether `person` may use their previews now: signed in, and allowed to run something in this
    /// project, whether they are connected or not. A project that is not served any more allows nobody.
    fn access(&self, desk: &Desk, person: &str) -> impl Fn() -> bool + Send + Sync + use<> {
        let (may, person) = (Arc::clone(&desk.may), person.to_owned());
        let backend = self.backend.get().cloned();
        move || {
            let here = backend.as_ref().and_then(WeakBackend::upgrade);
            may(&person) && here.is_some_and(|b| b.person_may(&person, Right::Run))
        }
    }

    fn target(&self, port: u16) -> String {
        format!("{}: port {port}", self.name)
    }
}

/// The way to `port` of the workspace `live`, as long as `access` allows it.
fn dial(access: impl Fn() -> bool + Send + Sync + 'static, live: &Live, port: u16) -> Dial {
    let ports = Arc::clone(&live.guarded.ports);
    let workspace = live.place.workspace.clone();
    let said = Mutex::new(String::new());
    Arc::new(move || {
        if !access() {
            return Err(NoWire::Refused);
        }
        match ports.connect(port) {
            Ok(wire) => {
                let end = wire.end;
                Ok(Wire {
                    reader: Box::new(wire.reader),
                    writer: Box::new(wire.writer),
                    end: Arc::new(move || end.end()),
                })
            }
            Err(PortError::Busy) => Err(NoWire::Busy),
            Err(why) => {
                // For the operator, once: a browser asks again and again, and it holds the
                // workspace's own words.
                let (why, mut said) = (why.to_string(), lock(&said));
                if *said != why {
                    eprintln!("ferris-idea serve: a preview of workspace {workspace}: {why:?}");
                    *said = why;
                }
                Err(NoWire::Silent)
            }
        }
    })
}
