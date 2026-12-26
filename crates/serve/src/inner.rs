//! The backend inside a workspace's container (`SPEC-0386` behaviours 58–60, M18.7 step 8):
//! `ferris-idea-serve serve <folder> --workspace --run-dir <dir>` binds the families of
//! `SPEC-0318` and listens on one Unix socket in a folder of its own. Each connection is one
//! `serve --attach workspace`, which the server has the engine run, and one person's inner session:
//! it has the rights and the seat its hello names, and everything it started ends with it. There
//! is no audit log, no reattaching and no port here.

use std::path::Path;
use std::process::ExitCode;

use ferris_idea_core::agent_host::outside::Offered;
use ferris_idea_session::Right;
use ferris_idea_session::hello::{MAJOR, PROTOCOL};
use serde_json::{Value, json};

/// The id `serve --attach` takes for a new inner session: the name of the socket.
pub const ATTACH: &str = ferris_idea_session::reattach::WORKSPACE;
/// The parameter of `session.hello` that names the person's session.
const KEY: &str = "inner";

/// A person's session as the hello of an inner session names it (behaviour 60).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seat {
    /// The opaque id, 32 hex digits: no name and no address goes in (behaviour 56).
    pub id: String,
    /// The rights, repeated inside as a second check that nothing relies on.
    pub rights: Vec<Right>,
    /// Whether the person has a seat in the project's room, and so sees what is shared there.
    pub member: bool,
    /// Whether this is no person but the server itself, which says what its open documents are
    /// (behaviour 65).
    pub documents: bool,
    /// The agents that the server's file defines, and nothing else of them (behaviour 67a).
    pub agents: Vec<Offered>,
}

impl Seat {
    /// The parameters of `session.hello` for this session in the workspace folder `project`.
    pub fn hello(&self, project: &str) -> Value {
        let rights: Vec<_> = self.rights.iter().map(|r| r.name()).collect();
        json!({
            "protocol": PROTOCOL, "majors": [MAJOR], "client": "server", "project": project,
            "build": ferris_idea_core::release::version_line(),
            KEY: {
                "id": self.id, "rights": rights, "member": self.member, "documents": self.documents,
                "agents": self.agents,
            },
        })
    }

    /// Reads the session of a hello. A missing or unknown part refuses: there is no session
    /// without an owner and no right by default.
    fn read(hello: &Value) -> Result<Self, String> {
        let seat = &hello[KEY];
        let id = seat["id"].as_str().unwrap_or_default();
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("`{KEY}.id` is not 32 hex digits"));
        }
        let member = seat["member"].as_bool();
        let named = seat["rights"].as_array().into_iter().flatten();
        let rights = named.map(|n| {
            Right::ALL
                .into_iter()
                .find(|r| Some(r.name()) == n.as_str())
        });
        let documents = seat["documents"].as_bool();
        let agents = seat["agents"].as_array().and_then(|all| {
            let text = |a: &Value, key: &str| a[key].as_str().map(str::to_owned);
            let one = |a| text(a, "id").zip(text(a, "name"));
            let one = |a| one(a).map(|(id, name)| Offered { id, name });
            all.iter().map(one).collect::<Option<Vec<_>>>()
        });
        let agents = agents.ok_or_else(|| format!("`{KEY}` names no `agents`"))?;
        match (rights.collect::<Option<Vec<_>>>(), member.zip(documents)) {
            (Some(rights), Some((member, documents))) if seat["rights"].is_array() => Ok(Self {
                id: id.to_owned(),
                rights,
                member,
                documents,
                agents,
            }),
            _ => Err(format!(
                "`{KEY}` names no known rights, no `member` or no `documents`"
            )),
        }
    }

    /// The name the backend knows the session's peer by.
    fn peer(&self) -> String {
        let place = match (self.documents, self.member) {
            (true, _) => ferris_idea_host::mirror::PEER,
            (false, true) => MEMBER,
            (false, false) => ALONE,
        };
        format!("{place}{}", self.id)
    }
}

const MEMBER: &str = "workspace-member:";
const ALONE: &str = "workspace:";

/// The open documents of the server as the editors of an agent's tools (behaviour 65): there is no
/// window in a workspace, so every other question to one stays without an answer.
#[cfg(feature = "mcp")]
pub(crate) struct ServersEditors(pub ferris_idea_host::mirror::Editors);

/// The server's agents for the tools of a person's call (behaviour 67b).
#[cfg(feature = "mcp")]
pub(crate) struct Agents {
    desk: std::sync::Arc<ferris_idea_host::agent_way::Desk>,
    /// What a person's hello said.
    offered: std::sync::Arc<std::sync::Mutex<Vec<Offered>>>,
}

#[cfg(feature = "mcp")]
impl Agents {
    /// The server for the call that `editors` are of.
    pub fn of(
        &self,
        editors: &ferris_idea_host::mirror::Editors,
    ) -> ferris_idea_host::agent_outside::Server {
        let offered = self.offered.lock();
        let offered = offered.unwrap_or_else(std::sync::PoisonError::into_inner);
        ferris_idea_host::agent_outside::Server::of(editors, &self.desk, offered.clone())
    }
}

#[cfg(feature = "mcp")]
mod editors {
    use std::path::PathBuf;

    use ferris_idea_mcp::window::{
        PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window,
    };
    use ferris_idea_session::{DocumentEdit, DocumentEdited};
    use tokio::sync::oneshot::Sender;

    impl Window for super::ServersEditors {
        fn ask(&self, _: PermissionRequest, _: Sender<PermissionAnswer>) {}
        fn pending_work(&self, _: Sender<PendingWork>) {}
        fn quit(&self, _: QuitMode, _: Sender<Result<(), String>>) {}

        fn edit_document(&self, edit: DocumentEdit, reply: Sender<Result<DocumentEdited, String>>) {
            let editors = self.0.clone();
            // It waits for the server; this runs on the tool's own thread.
            std::thread::spawn(move || {
                let done = editors.change(&[edit]).map_err(|(_, why)| why);
                let one = |all: Vec<DocumentEdited>| all.first().copied().ok_or_else(String::new);
                let _ = reply.send(done.and_then(one));
            });
        }

        fn edit_documents(
            &self,
            change: ferris_idea_editor::documents::DocumentChange,
            reply: Sender<Result<Vec<DocumentEdited>, (PathBuf, String)>>,
        ) {
            let editors = self.0.clone();
            std::thread::spawn(move || {
                let _ = reply.send(editors.change(&change.edits));
            });
        }
    }
}

/// Runs the backend of `folder` until the process ends; `run_dir` must not exist yet.
#[cfg(unix)]
pub(crate) fn run(folder: &Path, run_dir: &Path) -> ExitCode {
    let listener = match unix::listen(run_dir) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {}: {e}", run_dir.display());
            return ExitCode::from(2);
        }
    };
    let offered = std::sync::Arc::default();
    let backend = match unix::backend(folder, &offered) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: {}: {e}", folder.display());
            return ExitCode::from(2);
        }
    };
    eprintln!("ferris-idea serve: the workspace's backend is ready");
    unix::accept(&listener, &backend, &offered);
    ExitCode::FAILURE
}

/// A workspace needs a Unix socket.
#[cfg(not(unix))]
pub(crate) fn run(_: &Path, _: &Path) -> ExitCode {
    eprintln!("error: --workspace needs a Unix system");
    ExitCode::FAILURE
}

#[cfg(unix)]
mod unix {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use ferris_idea_core::agent_host::outside::Offered;
    use ferris_idea_session::backend::{
        Backend, Peer, RoomLink, RoomSeat, SessionHandle, WeakBackend,
    };
    use ferris_idea_session::frame::{Frame, read_frame};
    use ferris_idea_session::{
        BackendConfig, ErrorCode, Message, Right, RpcError, Transport, reattach,
    };
    use serde_json::Value;

    use super::{ATTACH, MEMBER, Seat};

    /// The first message must arrive within this time.
    const HELLO: Duration = Duration::from_secs(10);
    /// How often the backend looks by itself for changed files, the repository and listening ports.
    const QUIET: Duration = Duration::from_secs(2);

    /// The socket in a new folder only this user can enter. A folder that exists is refused:
    /// something else may have put it there.
    pub(super) fn listen(run_dir: &Path) -> std::io::Result<UnixListener> {
        std::fs::DirBuilder::new().mode(0o700).create(run_dir)?;
        let socket = reattach::socket_path(run_dir, ATTACH);
        let listener = UnixListener::bind(&socket)?;
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
        Ok(listener)
    }

    /// The agents that a person's hello named.
    pub(super) type Known = Arc<Mutex<Vec<Offered>>>;

    #[cfg_attr(not(feature = "mcp"), allow(unused_variables))]
    pub(super) fn backend(folder: &Path, offered: &Known) -> std::io::Result<Backend> {
        let backend = Backend::new(BackendConfig {
            build: ferris_idea_core::release::version_line(),
            folder: Some(folder.canonicalize()?),
            // A session without the rights of a hello has none.
            rights: Vec::new(),
            // A closed connection ends the session, and with it all it started.
            reattach: Duration::ZERO,
            // An open terminal alone is no work (behaviour 69): what the backend does by itself stays
            // far below a second of processor time a minute, however large the project.
            watch_interval: QUIET,
            watch_rest: 200,
            peer: "workspace".into(),
            registry: ferris_idea_editor::documents::DocumentRegistry::global().clone(),
            ..BackendConfig::default()
        });
        // SPEC-0348 behaviour 38a: no agent's process ever starts here, whoever asks.
        ferris_idea_core::agent_host::nested::refuse_starts(
            "on a server an AI agent starts only in a container of its own, when a person asks for it"
                .into(),
        );
        ferris_idea_host::bind(
            &backend,
            ferris_idea_host::HostOptions {
                #[cfg(feature = "mcp")]
                mcp: Some(Arc::new(crate::ServeMcp {
                    agents: Some(super::Agents {
                        desk: ferris_idea_host::agent_way::Desk::bind(&backend),
                        offered: Arc::clone(offered),
                    }),
                })),
                debug_hold: Duration::ZERO,
                end_jobs: true,
                poll: QUIET,
                rest: 200,
                ..ferris_idea_host::HostOptions::default()
            },
        );
        backend.take_documents_from(ferris_idea_host::mirror::PEER);
        backend.attach_room(Arc::new(Seats(backend.downgrade())));
        Ok(backend)
    }

    pub(super) fn accept(listener: &UnixListener, backend: &Backend, offered: &Known) {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let uid = reattach::peer_uid(&stream).unwrap_or(u32::MAX);
            if reattach::check_peer(uid, reattach::own_uid()).is_err() {
                continue;
            }
            let (backend, offered) = (backend.clone(), Arc::clone(offered));
            std::thread::spawn(move || {
                if let Err(e) = serve(stream, &backend, &offered) {
                    eprintln!("ferris-idea serve: a connection ended: {e}");
                }
            });
        }
    }

    /// Reads who the hello is for, then hands the connection to the backend as that session.
    fn serve(mut stream: UnixStream, backend: &Backend, offered: &Known) -> std::io::Result<()> {
        stream.set_read_timeout(Some(HELLO))?;
        let first = read_frame(&mut stream).map_err(std::io::Error::other)?;
        let first = first.ok_or(std::io::ErrorKind::UnexpectedEof)?;
        let seat = match first.text().map(Message::parse) {
            Some(Ok(Message::Request { id, method, params })) if method == "session.hello" => {
                Seat::read(&params).map_err(|why| (id, why))
            }
            _ => return Err(std::io::Error::other("the first frame is no session.hello")),
        };
        let seat = match seat {
            Ok(seat) => seat,
            Err((id, why)) => return refuse(&mut stream, id, why),
        };
        stream.set_read_timeout(None)?;
        // The server's own connections name none.
        if !seat.agents.is_empty() {
            *offered.lock().unwrap_or_else(PoisonError::into_inner) = seat.agents.clone();
        }
        let (reader, closing) = (stream.try_clone()?, stream.try_clone()?);
        let transport = Transport {
            reader: Box::new(reader),
            writer: Box::new(stream),
            closer: Arc::new(move || {
                let _ = closing.shutdown(std::net::Shutdown::Both);
            }),
        };
        let peer = Peer {
            name: seat.peer(),
            rights: seat.rights,
        };
        backend.serve_opened(transport, first, Some(peer));
        Ok(())
    }

    fn refuse(stream: &mut UnixStream, id: Value, why: String) -> std::io::Result<()> {
        let result = Err(RpcError::new(ErrorCode::Invalid, why));
        let answer = Frame::message(Message::Response { id, result }.to_text());
        stream.write_all(&answer.encode().map_err(std::io::Error::other)?)
    }

    /// The people whose hello named a seat in the project's room. The room itself stays in the
    /// server; names shown to others come from there too, never from here (behaviour 64).
    struct Seats(WeakBackend);

    impl RoomLink for Seats {
        fn workspace(&self, _: &Path) -> Option<(ferris_idea_session::docs::StoreSink, PathBuf)> {
            None
        }

        fn exists(&self) -> bool {
            false
        }

        fn gate(&self, _: &Backend, _: &SessionHandle, _: &str, _: &str) -> Result<(), RpcError> {
            Ok(())
        }

        fn next_group(&self) -> u64 {
            0
        }

        fn anonymous_link_live(&self, _: &Path, _: &str) -> bool {
            false
        }

        fn seat(&self, sid: &str) -> Option<RoomSeat> {
            let peer = self.0.upgrade()?.session_peer(sid);
            let id = peer.strip_prefix(MEMBER)?;
            Some(RoomSeat {
                name: id.to_owned(),
                client: id.to_owned(),
                guest: false,
            })
        }

        fn while_granted(&self, sid: &str, right: Right, act: &mut dyn FnMut()) -> bool {
            // Rights inside never change while a session lives (behaviour 60).
            let held = self.seat(sid).is_some()
                && self
                    .0
                    .upgrade()
                    .is_some_and(|b| b.session_rights(sid).contains(&right));
            if held {
                act();
            }
            held
        }

        fn notify_members(&self, method: &'static str, params: Value, except: &str) {
            if let Some(b) = self.0.upgrade() {
                let except = b.session_peer(except);
                b.notify_where(method, params, |peer| {
                    peer.is_some_and(|p| p.starts_with(MEMBER) && p != except)
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0386` behaviour 60: a hello gives exactly what it names; one that names nothing, an
    /// unknown right or a readable id is no session.
    #[test]
    fn a_hello_names_its_session_or_is_refused() {
        let seat = Seat {
            id: "0123456789abcdef0123456789abcdef".into(),
            rights: vec![Right::View, Right::Run],
            member: true,
            documents: false,
            agents: vec![Offered {
                id: "claude".into(),
                name: "Claude".into(),
            }],
        };
        let hello = seat.hello("/work");
        assert_eq!(hello["project"], "/work");
        assert_eq!(Seat::read(&hello), Ok(seat));
        for (key, bad) in [
            ("id", json!("ada")),
            ("id", json!(null)),
            ("rights", json!(["view", "root"])),
            ("rights", json!([1])),
            ("rights", json!(null)),
            ("member", json!("yes")),
            ("documents", json!(null)),
            ("agents", json!(null)),
            ("agents", json!([{"id": "claude"}])),
        ] {
            let mut wrong = hello.clone();
            wrong[KEY][key] = bad.clone();
            assert!(Seat::read(&wrong).is_err(), "{key} {bad}");
        }
        assert!(Seat::read(&json!({ "project": "/work" })).is_err());
    }
}
