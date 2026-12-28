//! The open documents of a project in its workspace (`SPEC-0386` behaviour 65, M18.7 step 11). The
//! server owns their text; the workspace's backend gets each of them at the server's own revision
//! before a call that may read text goes in, and soon after each change otherwise. A change made
//! inside comes back only as a question of a person's own call, and what becomes of it is decided
//! here. The other half is `Backend::take_documents_from`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use ferris_idea_session::backend::{Proposed, SessionHandle, WeakBackend};
use ferris_idea_session::docs::{Delta, News, OpenState};
use ferris_idea_session::{
    Backend, Call, Connection, DocumentEdit, DocumentEdited, DocumentRegistry, ErrorCode, Op,
    RpcError,
};
use serde_json::{Value, json};

use crate::workspace::{STOPPED, Workspace, lock};

/// How the peer of the server's own session for the documents is named inside, before its id.
pub const PEER: &str = "workspace-documents:";
/// The event with which a call inside asks for a change of open documents.
pub(crate) const PROPOSE: &str = "mirror.propose";
/// How long the workspace may take for one step.
const STEP: Duration = Duration::from_secs(10);
/// How often the server looks for changes nobody asked about.
const LOOK: Duration = Duration::from_millis(100);
/// How long nothing is tried after the workspace did not take a document, so that calls that wait
/// for the same are refused at once.
const PAUSE: Duration = Duration::from_secs(2);
/// The largest piece of a text in one message: six times as many bytes when all are escaped.
const PIECE: usize = 128 << 10;
/// The largest edits in one message; larger ones go as the whole text.
const EDITS: usize = 512 << 10;

/// The methods whose answer depends on the text of open documents, or on whether it is saved.
pub(crate) fn reads_documents(method: &str) -> bool {
    method.starts_with("lsp.")
        || method.starts_with("search.")
        || matches!(
            method,
            "git.checkout"
                | "git.merge"
                | "git.rebase_onto"
                | "git.commit_action"
                | "git.pull"
                | "git.reset_upstream"
        )
        || starts_program(method)
}

/// The methods that start programs, which read files: what is typed is saved before, as far as the
/// room saves by itself.
pub(crate) fn starts_program(method: &str) -> bool {
    matches!(
        method,
        "run.start" | "dap.plan" | "dap.start" | "mcp.call" | "capabilities.call"
    )
}

/// Whether `method` with `params` may change documents in the caller's name (behaviour 65), and then
/// whether an agent's tool does it.
pub(crate) fn edits(method: &str, params: &Value) -> Option<bool> {
    match method {
        "lsp.rename" | "lsp.apply_action" if params["apply"] == true => Some(false),
        "mcp.call" | "capabilities.call" => Some(true),
        _ => None,
    }
}

/// What the workspace has of one document.
#[derive(PartialEq, Eq)]
struct Has {
    state: OpenState,
    /// Whether somebody who may start programs has it open.
    programs: bool,
}

#[derive(Default)]
struct Sent {
    conn: Option<Connection>,
    docs: HashMap<String, Has>,
    /// Documents of an earlier connection that the workspace still holds.
    left: HashSet<String>,
    /// When the workspace last did not take something.
    failed: Option<Instant>,
}

/// The way of one project's documents into its workspace.
pub(crate) struct Mirror {
    backend: WeakBackend,
    workspace: Arc<dyn Workspace>,
    sent: Mutex<Sent>,
}

impl Mirror {
    /// Begins to follow the documents of `backend` while `workspace` runs.
    pub fn new(backend: &Backend, workspace: Arc<dyn Workspace>) -> Arc<Self> {
        let me = Arc::new(Self {
            backend: backend.downgrade(),
            workspace,
            sent: Mutex::default(),
        });
        let weak: Weak<Self> = Arc::downgrade(&me);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(LOOK);
                let Some(me) = weak.upgrade() else { return };
                let Some(b) = me.backend.upgrade() else {
                    return;
                };
                let known = lock(&me.sent).conn.is_some();
                if (known || !b.open_states().is_empty()) && me.workspace.running() {
                    // A call that needs the documents tries again and says why.
                    let _ = me.sync();
                }
            }
        });
        me
    }

    /// Brings the workspace to what the server's documents are now, or says why it cannot; then what
    /// it has is unknown and the next time everything goes in anew.
    pub fn sync(&self) -> Result<(), RpcError> {
        let Some(b) = self.backend.upgrade() else {
            return Err(refused("the project is closed"));
        };
        let mut sent = lock(&self.sent);
        if sent.failed.is_some_and(|at| at.elapsed() < PAUSE) {
            return Err(refused("it did not a moment ago"));
        }
        let mut again = sent.conn.is_some();
        loop {
            let Err(e) = self.bring(&b, &mut sent) else {
                sent.failed = None;
                return Ok(());
            };
            if let Some(c) = sent.conn.take() {
                c.close();
            }
            // A backend that was replaced takes them over a new connection; one that does not answer
            // is not asked twice.
            if again && e.code != ErrorCode::DeadlineExceeded {
                again = false;
                continue;
            }
            if e.message == STOPPED {
                return Err(e);
            }
            sent.failed = Some(Instant::now());
            return Err(refused(&e.message));
        }
    }

    fn bring(&self, b: &Backend, sent: &mut Sent) -> Result<(), RpcError> {
        let conn = match &sent.conn {
            Some(c) if c.alive() => c.clone(),
            _ => {
                let conn = self.workspace.documents()?;
                sent.conn = Some(conn.clone());
                sent.docs.clear();
                let held = conn.call("mirror.begin", json!({}), STEP)?;
                let held = held["docs"].as_array().into_iter().flatten();
                sent.left = held.filter_map(|d| d.as_str().map(str::to_owned)).collect();
                conn
            }
        };
        let now = b.open_states();
        let open: HashSet<&str> = now.iter().map(|s| s.doc.as_str()).collect();
        let had = sent.docs.keys().chain(&sent.left);
        let gone: HashSet<String> = had
            .filter(|d| !open.contains(d.as_str()))
            .cloned()
            .collect();
        for doc in gone {
            conn.call("mirror.close", json!({ "doc": doc }), STEP)?;
            sent.docs.remove(&doc);
        }
        sent.left.clear();
        for state in now {
            let programs = b.open_with(&state.doc, &crate::PROGRAM_RIGHTS);
            let has = sent.docs.get(&state.doc);
            if has.is_some_and(|h| h.state == state && h.programs == programs) {
                continue;
            }
            let has = has.map(|h| (h.state.opened, h.state.revision));
            // Closed meanwhile: the next time it goes.
            let Some(delta) = b.doc_delta(&state.doc, has) else {
                continue;
            };
            let from = has.map_or(0, |(_, r)| r);
            let state = if edited(&conn, from, &delta, programs)? {
                delta.state
            } else {
                let whole = match delta.news {
                    News::Text(_) => Some(delta),
                    News::Edits(_) => b.doc_delta(&state.doc, None),
                };
                let Some(whole) = whole else { continue };
                opened(&conn, &whole, programs)?;
                whole.state
            };
            sent.docs.insert(state.doc.clone(), Has { state, programs });
        }
        Ok(())
    }

    /// Makes the change that `params` of [`PROPOSE`] asks for in the name of `to`, brings it inside
    /// and tells the asking call over `conn`. `false` when it is no question at all.
    pub fn propose(
        &self,
        conn: &Connection,
        to: &SessionHandle,
        params: &Value,
        by: &Editing,
    ) -> bool {
        let Some(n) = params["n"].as_str().filter(|n| n.len() <= 64) else {
            return false;
        };
        let Ok(edits) = serde_json::from_value::<Vec<Proposed>>(params["edits"].clone()) else {
            return false;
        };
        let done = by.under_way(|agent| {
            let b = self
                .backend
                .upgrade()
                .ok_or_else(|| refused("it is closed"))?;
            b.apply_proposed(to, &edits, agent)
        });
        let asked = done.is_some();
        let done = match done {
            // The call goes on with the text it changed.
            Some(Ok(())) => self.sync(),
            Some(Err(e)) => Err(e),
            None => Err(RpcError::new(
                ErrorCode::NotGranted,
                "no call that changes documents is under way; nothing was changed",
            )),
        };
        let error = done.err().map(|e| e.message);
        let _ = conn.call("mirror.done", json!({ "n": n, "error": error }), STEP);
        asked
    }
}

fn refused(why: &str) -> RpcError {
    RpcError::new(
        ErrorCode::Unavailable,
        format!("workspace-failed: the workspace does not hold the open documents: {why}"),
    )
}

/// Sends `delta` as edits; `false` when the whole text must go instead.
fn edited(conn: &Connection, from: u64, delta: &Delta, programs: bool) -> Result<bool, RpcError> {
    let News::Edits(edits) = &delta.news else {
        return Ok(false);
    };
    let s = &delta.state;
    let params = json!({
        "doc": s.doc, "from": from, "edits": edits, "modified": s.modified, "programs": programs,
    });
    if serde_json::to_vec(&params).map_or(true, |v| v.len() > EDITS) {
        return Ok(false);
    }
    match conn.call("mirror.edit", params, STEP) {
        Ok(v) => Ok(v["revision"] == s.revision && v["hash"] == delta.hash),
        // It has another text than it should: it gets the right one.
        Err(e) if conn.alive() && e.code != ErrorCode::DeadlineExceeded => Ok(false),
        Err(e) => Err(e),
    }
}

/// Sends the whole text of `delta`.
fn opened(conn: &Connection, delta: &Delta, programs: bool) -> Result<(), RpcError> {
    let News::Text(text) = &delta.news else {
        return Err(refused("its text is missing"));
    };
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let mut at = rest.len().min(PIECE);
        while !rest.is_char_boundary(at) {
            at -= 1;
        }
        let (piece, next) = rest.split_at(at);
        conn.call("mirror.text", json!({ "text": piece }), STEP)?;
        rest = next;
    }
    let s = &delta.state;
    let params = json!({
        "doc": s.doc, "revision": s.revision, "modified": s.modified, "programs": programs,
    });
    let answer = conn.call("mirror.open", params, STEP)?;
    if answer["hash"] != delta.hash {
        return Err(refused("it answered with another text"));
    }
    Ok(())
}

/// The calls of one person under way that may change documents: how many of a language server, and
/// how many of an agent's tools.
#[derive(Default)]
pub(crate) struct Editing(Mutex<(usize, usize)>);

impl Editing {
    /// A call begins; it ends when the answer is dropped.
    pub fn begin(self: &Arc<Self>, agent: bool) -> Under {
        let mut n = lock(&self.0);
        *(if agent { &mut n.1 } else { &mut n.0 }) += 1;
        Under(Arc::clone(self), agent)
    }

    /// Runs `act` when a call is under way, which does not end meanwhile.
    fn under_way<T>(&self, act: impl FnOnce(bool) -> T) -> Option<T> {
        let n = lock(&self.0);
        (*n != (0, 0)).then(|| act(n.0 == 0))
    }
}

/// One call of [`Editing`].
pub(crate) struct Under(Arc<Editing>, bool);

impl Drop for Under {
    fn drop(&mut self) {
        let mut n = lock(&self.0.0);
        *(if self.1 { &mut n.1 } else { &mut n.0 }) -= 1;
    }
}

/// The open documents of the server as an agent's tool inside changes them: for the call of one
/// person, by asking the server.
#[derive(Clone)]
pub struct Editors {
    backend: Backend,
    session: SessionHandle,
}

impl Editors {
    /// For `call`; `None` in a backend whose documents are its own.
    pub(crate) fn of(call: &Call) -> Option<Self> {
        let backend = call.session.backend_now()?;
        backend.takes_documents().then(|| Self {
            backend,
            session: call.session.clone(),
        })
    }

    /// The session of the call.
    pub(crate) fn session(&self) -> &SessionHandle {
        &self.session
    }

    /// Makes `edits` on the server, all or none, and waits until they are here; the state of each
    /// document after it, or the refused file and why. An edit made on another revision than the
    /// document has here is refused, as an editor refuses it (`SPEC-0220` behaviour 8).
    pub fn change(&self, edits: &[DocumentEdit]) -> Result<Vec<DocumentEdited>, (PathBuf, String)> {
        let first = edits.first().map(|e| e.path.clone()).unwrap_or_default();
        let root = self.backend.root().unwrap_or_default();
        let mut asked = Vec::with_capacity(edits.len());
        for e in edits {
            asked.push(self.asked(&root, e).map_err(|why| (e.path.clone(), why))?);
        }
        let done = self.backend.propose(&self.session, &asked);
        done.map_err(|e| (first, e.message))?;
        let states = self.backend.open_states();
        let after = |p: &Proposed| {
            let s = states.iter().find(|s| s.doc == p.doc);
            // Closed on the server since: then what was asked for is all that is known.
            s.map_or((p.base, false), |s| (s.revision, s.modified))
        };
        let after = asked.iter().map(after);
        Ok(after
            .map(|(revision, modified)| DocumentEdited { revision, modified })
            .collect())
    }

    fn asked(&self, root: &Path, e: &DocumentEdit) -> Result<Proposed, String> {
        let states = self.backend.open_states();
        let mut docs = states.into_iter().map(|s| s.doc);
        let doc = docs
            .find(|d| DocumentRegistry::key(&root.join(d)) == e.path)
            .ok_or("the file is no longer open in an editor")?;
        let now = self.backend.document(&doc);
        let now = now.ok_or("the file is no longer open in an editor")?;
        if now.revision != e.revision {
            return Err(format!(
                "the file changed in the editor meanwhile (revision {} instead of {}); read it again",
                now.revision, e.revision
            ));
        }
        let ops = ferris_idea_session::reformat_edits(&now.text, &e.text);
        let ops = ops.into_iter().map(|(range, insert)| Op {
            at: range.start,
            delete: range.len(),
            insert,
        });
        Ok(Proposed {
            doc,
            base: e.revision,
            ops: ops.collect(),
            save: e.save,
        })
    }
}
