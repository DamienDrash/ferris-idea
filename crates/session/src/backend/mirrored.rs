//! Open documents between a self-hosted server and the backend in its workspace (`SPEC-0386`
//! behaviour 65). The server's backend says what its documents are and takes a change that a person's
//! call asks for inside; the backend inside holds them as the server tells it ([`Inside`]), and asks
//! the server for every change instead of making it. The server's half of the way between the two is
//! `host::mirror`.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Backend, Call, Priority, Right, SessionHandle, State};
use crate::docs::{AGENT, Delta, MAX_DOCUMENT, OpenState, SetChange};
use crate::frame::MAX_PAYLOAD;
use crate::hello::random_id;
use crate::ot::Op;
use crate::rpc::{ErrorCode, RpcError};

/// How long a change asked for inside waits for the server.
const ASK: Duration = Duration::from_secs(30);

/// A change of one document that a call inside a workspace asks the server for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposed {
    /// The document.
    pub doc: String,
    /// The revision the ranges refer to.
    pub base: u64,
    /// The ranges.
    pub ops: Vec<Op>,
    /// Whether the call wants it saved.
    #[serde(default)]
    pub save: bool,
}

/// What a backend in a workspace keeps for the documents of its server.
#[derive(Default)]
pub(super) struct Inside {
    /// How the peer that may say what the documents are is named; unset in every other backend.
    from: OnceLock<&'static str>,
    told: Mutex<Told>,
    /// The changes that wait for the server's answer, by the asking session and their number.
    asked: Mutex<HashMap<(String, String), Answer>>,
}

/// Where the server's answer to one change goes.
type Answer = mpsc::Sender<Result<(), RpcError>>;

#[derive(Default)]
struct Told {
    /// The session whose word counts: the last one that began.
    by: Option<String>,
    /// The text of a document so far, until it is opened.
    text: String,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn invalid(message: impl Into<String>) -> RpcError {
    RpcError::new(ErrorCode::Invalid, message)
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, RpcError> {
    v[key]
        .as_str()
        .ok_or_else(|| invalid(format!("`{key}` is missing")))
}

fn number(v: &Value, key: &str) -> Result<u64, RpcError> {
    v[key]
        .as_u64()
        .ok_or_else(|| invalid(format!("`{key}` is missing")))
}

fn flags(v: &Value) -> (bool, bool) {
    (v["modified"] == true, v["programs"] == true)
}

/// The server's side: what its documents are, and a change that comes from inside.
impl Backend {
    /// The open documents with their opening, revision and saved state.
    pub fn open_states(&self) -> Vec<OpenState> {
        let st = self.state();
        st.ws
            .as_ref()
            .map(|w| w.store.open_states())
            .unwrap_or_default()
    }

    /// [`crate::docs::DocStore::delta`].
    pub fn doc_delta(&self, doc: &str, has: Option<(u64, u64)>) -> Option<Delta> {
        self.state().ws.as_ref()?.store.delta(doc, has)
    }

    /// Whether the session `sid` itself has `doc` open.
    pub fn has_open(&self, sid: &str, doc: &str) -> bool {
        let st = self.state();
        let Some((ws, s)) = st.ws.as_ref().zip(st.sessions.get(sid)) else {
            return false;
        };
        ws.store.clients(doc).contains(&s.client)
    }

    /// Changes open documents for `session`, as a call of it asked for in the workspace: all or none,
    /// one undo group, merged with what others typed since each base, by the session's right `edit` as
    /// it is now. In a room it carries the person's name; `agent` says who else it is without one.
    pub fn apply_proposed(
        &self,
        session: &SessionHandle,
        edits: &[Proposed],
        agent: bool,
    ) -> Result<(), RpcError> {
        let sid = session.id();
        if !self.session_rights(sid).contains(&Right::Edit)
            || self.room_seat(sid).is_some_and(|s| s.guest)
        {
            return Err(RpcError::new(
                ErrorCode::NotGranted,
                "not granted: changing a document needs the right `edit`",
            ));
        }
        let named: Vec<_> = edits
            .iter()
            .map(|e| SetChange::Edit {
                path: e.doc.clone(),
                base: None,
                ops: Vec::new(),
            })
            .collect();
        self.may_change(&self.session_rights(sid), &named)?;
        let group = self.0.room.get().map_or(0, |r| r.next_group());
        let mut st = self.state();
        let ws = st
            .ws
            .as_ref()
            .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))?;
        let mut changes = Vec::with_capacity(edits.len());
        for e in edits {
            // Only what is open: a change set would open anything else.
            let size = ws.store.size(&e.doc).ok_or_else(|| {
                RpcError::new(ErrorCode::NotFound, format!("{} is not open", e.doc))
            })?;
            let more: usize = e.ops.iter().map(|o| o.insert.len()).sum();
            if size.saturating_add(more) as u64 > MAX_DOCUMENT {
                return Err(RpcError::new(
                    ErrorCode::TooLarge,
                    format!("{} would be larger than the editor opens", e.doc),
                ));
            }
            changes.push(SetChange::Edit {
                path: e.doc.clone(),
                base: Some(e.base),
                ops: e.ops.clone(),
            });
        }
        let in_room = ws.store.in_room();
        let author = match (in_room, agent) {
            (true, _) => session.client(),
            (false, true) => AGENT,
            (false, false) => "lsp",
        };
        Self::apply_set_in(&mut st, author, group, &changes)?;
        drop(st);
        if !edits.iter().any(|e| e.save) {
            return Ok(());
        }
        if in_room {
            self.autosave_room();
            return Ok(());
        }
        for e in edits.iter().filter(|e| e.save) {
            let Some(d) = self.document(&e.doc) else {
                continue;
            };
            // A file that changed on disk meanwhile is not written over: the edit stays, unsaved.
            let _ = self.doc_save("", &json!({"doc": e.doc, "revision": d.revision}));
        }
        Ok(())
    }
}

/// The side in the workspace.
impl Backend {
    /// Takes the documents from the server's session, whose peer name begins with `from`: binds
    /// `mirror.*`. From then on [`Backend::propose`] asks the server for changes.
    pub fn take_documents_from(&self, from: &'static str) {
        if self.0.mirrored.from.set(from).is_err() {
            return;
        }
        self.told("mirror.begin", |sid, _, told, st| {
            // One that began before says nothing any more, also not what is still on its way.
            *told = Told {
                by: Some(sid.to_owned()),
                text: String::new(),
            };
            let store = st.ws.as_ref().map(|w| &w.store);
            let docs: Vec<String> = store
                .map(|s| s.ids().into_iter().filter(|d| s.mirrored(d).is_some()))
                .into_iter()
                .flatten()
                .collect();
            Ok(json!({ "docs": docs }))
        });
        self.told("mirror.text", |_, p, told, _| {
            told.text.push_str(text(p, "text")?);
            Ok(Value::Null)
        });
        self.told("mirror.open", |_, p, told, st| {
            let whole = std::mem::take(&mut told.text);
            let (modified, programs) = flags(p);
            let at = (number(p, "revision")?, modified, programs);
            let hash = store(st)?.mirror_open(text(p, "doc")?, &whole, at)?;
            Ok(json!({ "hash": hash }))
        });
        self.told("mirror.edit", |_, p, _, st| {
            let edits: Vec<Vec<Op>> = serde_json::from_value(p["edits"].clone())
                .map_err(|_| invalid("`edits` are not edit ranges"))?;
            let from = number(p, "from")?;
            let (revision, hash) =
                store(st)?.mirror_edit(text(p, "doc")?, from, &edits, flags(p))?;
            Ok(json!({ "revision": revision, "hash": hash }))
        });
        self.told("mirror.close", |_, p, _, st| {
            store(st)?.mirror_close(text(p, "doc")?);
            Ok(Value::Null)
        });
        // The answer to a change goes to the session that asked, over its own connection.
        let done = |call: &Call| {
            let b = call.session.backend_now().ok_or_else(gone)?;
            let key = (
                call.session.id().to_owned(),
                text(&call.params, "n")?.to_owned(),
            );
            let waiting = lock(&b.0.mirrored.asked).remove(&key);
            let result = match call.params["error"].as_str() {
                None => Ok(()),
                Some(why) => Err(RpcError::new(ErrorCode::Conflict, why)),
            };
            if let Some(tx) = waiting {
                let _ = tx.send(result);
            }
            Ok(Value::Null)
        };
        self.register(
            "mirror",
            "mirror.done",
            Right::View,
            std::sync::Arc::new(done),
        );
    }

    fn told(
        &self,
        method: &'static str,
        act: impl Fn(&str, &Value, &mut Told, &mut State) -> Result<Value, RpcError>
        + Send
        + Sync
        + 'static,
    ) {
        let handler = move |call: &Call| {
            let b = call.session.backend_now().ok_or_else(gone)?;
            let sid = call.session.id();
            let mut told = lock(&b.0.mirrored.told);
            let from = b.0.mirrored.from.get().copied().unwrap_or("\0");
            if !call.peer.starts_with(from)
                || (method != "mirror.begin" && told.by.as_deref() != Some(sid))
            {
                return Err(RpcError::new(
                    ErrorCode::NotGranted,
                    "only the server says what its documents are",
                ));
            }
            act(sid, &call.params, &mut told, &mut b.state())
        };
        self.register("mirror", method, Right::Edit, std::sync::Arc::new(handler));
    }

    /// Whether the open documents here are those of a server ([`Backend::take_documents_from`]).
    pub fn takes_documents(&self) -> bool {
        self.0.mirrored.from.get().is_some()
    }

    /// Whether `doc` is a document of the server this backend's workspace belongs to.
    pub fn is_mirrored(&self, doc: &str) -> bool {
        let st = self.state();
        st.ws
            .as_ref()
            .is_some_and(|w| w.store.mirrored(doc).is_some())
    }

    /// Asks the server to change its documents for the call `session` makes, all or none, and waits:
    /// after `Ok` the documents here have the change. Nothing changes here before the server did it.
    pub fn propose(&self, session: &SessionHandle, edits: &[Proposed]) -> Result<(), RpcError> {
        let n = random_id();
        let params = json!({ "n": n, "edits": edits });
        // One event is one frame; the rest is for its envelope.
        if serde_json::to_vec(&params).map_or(true, |v| v.len() > MAX_PAYLOAD - 4096) {
            return Err(RpcError::new(
                ErrorCode::TooLarge,
                "the change of the open documents is larger than 1 MiB; nothing was changed",
            ));
        }
        let key = (session.id().to_owned(), n);
        let (tx, rx) = mpsc::channel();
        lock(&self.0.mirrored.asked).insert(key.clone(), tx);
        let mut st = self.state();
        st.notify(
            session.id(),
            "mirror.propose",
            params,
            Priority::Interactive,
        );
        drop(st);
        let answer = rx.recv_timeout(ASK);
        lock(&self.0.mirrored.asked).remove(&key);
        answer.unwrap_or_else(|_| {
            Err(RpcError::new(
                ErrorCode::Unavailable,
                "the server did not say whether it changed the open documents",
            ))
        })
    }
}

fn gone() -> RpcError {
    RpcError::new(ErrorCode::Unavailable, "the backend is gone")
}

fn store(st: &mut State) -> Result<&mut crate::docs::DocStore, RpcError> {
    let ws = st.ws.as_mut();
    ws.map(|w| &mut w.store)
        .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "no workspace"))
}
