//! A workspace set (`SPEC-0364`, M10.4): several folders served by one process, each a [`Backend`]
//! of its own with exactly one folder. A connection reaches one workspace, chosen by its
//! `session.hello`; nothing of one workspace is reachable through another, and a paired device
//! opens only the workspaces it was granted, with the rights in both its device rights and the
//! grant.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::backend::{Backend, BackendConfig, Call, Peer, Right};
use crate::frame::{Frame, read_frame};
use crate::rpc::{ErrorCode, Message, RpcError};
use crate::transport::Transport;

/// The most folders one process serves (`SPEC-0364` behaviour 16).
pub const MAX_WORKSPACES: usize = 16;

/// The reason of a hello for a workspace the device may not open, or that is not served.
pub const NOT_SERVED: &str = "workspace-not-served";
/// The reason of a hello that names no workspace while several are served.
pub const AMBIGUOUS: &str = "workspace-ambiguous";
/// The reason a session ends when its workspace grant is removed.
pub const GRANT_REMOVED: &str = "workspace-grant-removed";

/// The workspaces a paired device may open (`SPEC-0364` behaviours 11, 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grants {
    /// A device paired before grants existed: the only workspace of a set of one, none otherwise.
    Legacy,
    /// The canonical folders it was granted, each with its rights.
    Only(Vec<(PathBuf, Vec<Right>)>),
}

impl Grants {
    /// The rights of a device with `device` rights in the workspace at `root` of a set of `count`
    /// workspaces; `None` when it may not open it.
    pub fn rights_in(
        &self,
        root: Option<&Path>,
        device: &[Right],
        count: usize,
    ) -> Option<Vec<Right>> {
        match self {
            Self::Legacy => (count == 1).then(|| device.to_vec()),
            Self::Only(list) => {
                let root = root?;
                let (_, granted) = list.iter().find(|(folder, _)| folder == root)?;
                Some(
                    Right::ALL
                        .iter()
                        .copied()
                        .filter(|r| device.contains(r) && granted.contains(r))
                        .collect(),
                )
            }
        }
    }
}

/// One workspace of a set.
pub struct Workspace {
    /// Its id (`SPEC-0364` behaviour 2).
    pub id: String,
    /// Its canonical folder; `None` for a backend without a fixed folder.
    pub root: Option<PathBuf>,
    /// The backend that serves it.
    pub backend: Backend,
}

impl Workspace {
    fn name(&self) -> Option<String> {
        self.root
            .as_ref()
            .and_then(|r| r.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    }
}

/// A refused first message: its id, the error, the reason and what was asked for.
type Refused = (Option<Value>, RpcError, &'static str, Option<String>);

struct Inner {
    workspaces: Vec<Workspace>,
    hello_timeout: Duration,
    state_dir: Option<PathBuf>,
    /// The grants of every device that opened a session, by its peer name.
    grants: Mutex<HashMap<String, Grants>>,
}

/// Several workspaces behind one listener; cheap to clone.
#[derive(Clone)]
pub struct WorkspaceSet(Arc<Inner>);

impl From<Backend> for WorkspaceSet {
    /// A set of the one workspace `backend` serves (its fixed folder, if it has one).
    fn from(backend: Backend) -> Self {
        let config = backend.config();
        let root = config
            .folder
            .as_ref()
            .and_then(|f| std::fs::canonicalize(f).ok());
        let id = config.workspace.clone().unwrap_or_else(|| {
            root.as_deref().map_or_else(
                || "workspace".to_owned(),
                |r| workspace_ids(&[r])[0].clone(),
            )
        });
        let (hello_timeout, state_dir) = (config.hello_timeout, config.state_dir.clone());
        Self::assemble(
            vec![Workspace { id, root, backend }],
            hello_timeout,
            state_dir,
        )
    }
}

/// The ids of `roots`, in order (`SPEC-0364` behaviour 2).
pub fn workspace_ids(roots: &[&Path]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(roots.len());
    for root in roots {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let mut base: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '-'
                }
            })
            .take(40)
            .collect();
        if base.is_empty() {
            base = "workspace".into();
        }
        let mut id = base.clone();
        let mut n = 2;
        while out.contains(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        out.push(id);
    }
    out
}

impl WorkspaceSet {
    /// A set of `folders`, each a backend with `base`'s settings and that folder, given to `bind`
    /// before anything is served (host families, the project room). Refused, naming the folder,
    /// for a missing folder, a file, a duplicate, a nested folder or more than
    /// [`MAX_WORKSPACES`] (`SPEC-0364` behaviour 3).
    pub fn build(
        folders: &[PathBuf],
        base: &BackendConfig,
        bind: impl Fn(&Backend),
    ) -> Result<Self, String> {
        if folders.is_empty() {
            return Err("a workspace set needs at least one folder".into());
        }
        if folders.len() > MAX_WORKSPACES {
            return Err(format!(
                "{} folders given; one process serves at most {MAX_WORKSPACES}",
                folders.len()
            ));
        }
        let mut roots: Vec<PathBuf> = Vec::with_capacity(folders.len());
        for folder in folders {
            let root =
                std::fs::canonicalize(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            if !root.is_dir() {
                return Err(format!("{} is not a folder", folder.display()));
            }
            if roots.contains(&root) {
                return Err(format!("{} is given twice", folder.display()));
            }
            roots.push(root);
        }
        for (i, inner) in roots.iter().enumerate() {
            if let Some(outer) = roots
                .iter()
                .enumerate()
                .find(|(j, o)| *j != i && inner.starts_with(o))
                .map(|(_, o)| o)
            {
                return Err(format!(
                    "{} is inside {} (nested): a session of the outer folder would reach it \
                     without its grant; serve only one of them",
                    folders[i].display(),
                    outer.display()
                ));
            }
        }
        let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
        let ids = workspace_ids(&refs);
        let workspaces = roots
            .into_iter()
            .zip(ids)
            .map(|(root, id)| {
                let backend = Backend::new(BackendConfig {
                    folder: Some(root.clone()),
                    workspace: Some(id.clone()),
                    ..base.clone()
                });
                bind(&backend);
                Workspace {
                    id,
                    root: Some(root),
                    backend,
                }
            })
            .collect();
        Ok(Self::assemble(
            workspaces,
            base.hello_timeout,
            base.state_dir.clone(),
        ))
    }

    fn assemble(
        workspaces: Vec<Workspace>,
        hello_timeout: Duration,
        state_dir: Option<PathBuf>,
    ) -> Self {
        let inner = Arc::new(Inner {
            workspaces,
            hello_timeout,
            state_dir,
            grants: Mutex::default(),
        });
        for ws in &inner.workspaces {
            let weak = Arc::downgrade(&inner);
            ws.backend.register(
                "workspace",
                "workspace.list",
                Right::View,
                Arc::new(move |call: &Call| list(&weak, call)),
            );
        }
        Self(inner)
    }

    /// The workspaces, in command-line order.
    pub fn workspaces(&self) -> &[Workspace] {
        &self.0.workspaces
    }

    /// The backend of workspace `id`.
    pub fn backend(&self, id: &str) -> Option<&Backend> {
        self.0
            .workspaces
            .iter()
            .find(|w| w.id == id)
            .map(|w| &w.backend)
    }

    /// Ends every session of the devices whose name starts with `prefix` (revocation).
    pub fn end_sessions_of(&self, prefix: &str) {
        for ws in &self.0.workspaces {
            ws.backend.end_sessions_of(prefix);
        }
    }

    /// Ends those sessions with `why` in the log.
    pub fn end_sessions_why(&self, prefix: &str, why: &str) {
        for ws in &self.0.workspaces {
            ws.backend.end_sessions_why(prefix, why);
        }
    }

    /// Posts a notice to every session of every workspace.
    pub fn post_notice(&self, kind: &str, title: &str, detail: Option<&str>) {
        for ws in &self.0.workspaces {
            ws.backend.post_notice(kind, title, detail);
        }
    }

    /// Applies a device's rights and grants to its live sessions (`SPEC-0364` behaviour 14): a
    /// session whose grant is gone ends with [`GRANT_REMOVED`], one whose rights narrowed ends,
    /// one whose rights widened is told. Answers whether any session ended.
    pub fn apply_device(&self, prefix: &str, device: &[Right], grants: &Grants) -> bool {
        if let Ok(mut known) = self.0.grants.lock() {
            for (name, g) in known.iter_mut() {
                if name.starts_with(prefix) {
                    *g = grants.clone();
                }
            }
        }
        let count = self.0.workspaces.len();
        let mut ended = false;
        for ws in &self.0.workspaces {
            match grants.rights_in(ws.root.as_deref(), device, count) {
                None => {
                    let before = ws.backend.sessions();
                    ws.backend.end_sessions_why(prefix, GRANT_REMOVED);
                    ended |= ws.backend.sessions() < before;
                }
                Some(rights) => ended |= ws.backend.set_rights_of(prefix, &rights),
            }
        }
        ended
    }

    /// Serves one connection of a paired device: its first message chooses the workspace
    /// (`SPEC-0364` behaviours 4–7); the workspace's backend serves the rest with the device's
    /// rights there. A refused hello is answered and the connection closed.
    pub fn serve_device(&self, transport: Transport, peer: Peer, grants: Grants) {
        let Transport {
            mut reader,
            mut writer,
            closer,
        } = transport;
        let started = Arc::new(AtomicBool::new(false));
        {
            let (started, closer, limit) = (
                Arc::clone(&started),
                Arc::clone(&closer),
                self.0.hello_timeout,
            );
            std::thread::spawn(move || {
                let t0 = Instant::now();
                while t0.elapsed() < limit {
                    if started.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if !started.load(Ordering::SeqCst) {
                    closer();
                }
            });
        }
        let first = match read_frame(&mut reader) {
            Ok(Some(f)) => f,
            _ => {
                started.store(true, Ordering::SeqCst);
                closer();
                return;
            }
        };
        started.store(true, Ordering::SeqCst);
        match self.route(&first, &peer, &grants) {
            Ok((i, frame, rights)) => {
                if let Ok(mut known) = self.0.grants.lock() {
                    known.insert(peer.name.clone(), grants);
                }
                let peer = Peer {
                    name: peer.name,
                    rights,
                };
                let transport = Transport {
                    reader,
                    writer,
                    closer,
                };
                self.0.workspaces[i]
                    .backend
                    .serve_opened(transport, frame, Some(peer));
            }
            Err(refused) => {
                let (id, e, reason, asked) = *refused;
                self.audit(&peer.name, asked.as_deref(), e.code.as_str(), reason);
                if let Some(id) = id
                    && let Ok(bytes) =
                        Frame::message(Message::Response { id, result: Err(e) }.to_text()).encode()
                {
                    let _ = writer.write_all(&bytes);
                    let _ = writer.flush();
                }
                closer();
            }
        }
    }

    /// The workspace a first frame goes to, the frame to hand on and the device's rights there.
    fn route(
        &self,
        first: &Frame,
        peer: &Peer,
        grants: &Grants,
    ) -> Result<(usize, Frame, Vec<Right>), Box<Refused>> {
        let all = &self.0.workspaces;
        let count = all.len();
        let rights_at = |i: usize| grants.rights_in(all[i].root.as_deref(), &peer.rights, count);
        let Some(Ok(Message::Request { id, method, params })) = first.text().map(Message::parse)
        else {
            return Err(Box::new((
                None,
                RpcError::new(ErrorCode::Invalid, "the first frame is not a request"),
                "malformed",
                None,
            )));
        };
        if method == "session.resume" {
            // The workspace that holds the session answers; every other one would not know it.
            let sid = params["session"].as_str().unwrap_or_default();
            let i = all
                .iter()
                .position(|w| w.backend.has_session(sid))
                .unwrap_or(0);
            let rights = rights_at(i).unwrap_or_default();
            return Ok((i, first.clone(), rights));
        }
        if method != "session.hello" {
            return Err(Box::new((
                Some(id),
                RpcError::new(
                    ErrorCode::Invalid,
                    format!("first message {method:?} is not hello or resume"),
                ),
                "malformed",
                None,
            )));
        }
        // Only the workspaces this device may open are looked at, so that no answer tells it
        // anything about the others (`SPEC-0364` behaviour 6).
        let granted: Vec<usize> = (0..count).filter(|i| rights_at(*i).is_some()).collect();
        let by_id = params.get("workspace").and_then(Value::as_str);
        let by_path = params["project"].as_str().filter(|p| !p.is_empty());
        let asked = by_id.or(by_path).map(str::to_owned);
        let not_served = || {
            (
                Some(id.clone()),
                RpcError::new(
                    ErrorCode::Denied,
                    format!("{NOT_SERVED}: this listener serves no such workspace for this device"),
                )
                .hint(
                    "ask the host's owner to grant this device the workspace \
                     (ferris-idea serve --grant-workspace <fingerprint> <folder> <rights>)",
                ),
                NOT_SERVED,
                asked.clone(),
            )
        };
        let find_id = |w: &str| granted.iter().copied().find(|i| all[*i].id == w);
        let find_path = |p: &str| {
            let literal = granted.iter().copied().find(|i| {
                all[*i].root.as_deref() == Some(Path::new(p))
                    || all[*i].backend.config().folder.as_deref() == Some(Path::new(p))
            });
            literal.or_else(|| {
                let canonical = std::fs::canonicalize(p).ok()?;
                granted
                    .iter()
                    .copied()
                    .find(|i| all[*i].root.as_ref() == Some(&canonical))
            })
        };
        let chosen = match (by_id.map(find_id), by_path.map(find_path)) {
            (Some(None), _) | (_, Some(None)) => return Err(Box::new(not_served())),
            (Some(Some(i)), Some(Some(j))) if i != j => {
                return Err(Box::new((
                    Some(id),
                    RpcError::new(
                        ErrorCode::Invalid,
                        "`workspace` and `project` name different workspaces",
                    )
                    .hint("name the workspace once, by `workspace` or by `project`"),
                    "workspace-mismatch",
                    asked,
                )));
            }
            (Some(Some(i)), _) | (None, Some(Some(i))) => i,
            (None, None) if granted.len() == 1 => granted[0],
            (None, None) if granted.is_empty() => return Err(Box::new(not_served())),
            (None, None) => {
                let ids: Vec<&str> = granted.iter().map(|i| all[*i].id.as_str()).collect();
                return Err(Box::new((
                    Some(id),
                    RpcError::new(
                        ErrorCode::Invalid,
                        format!(
                            "{AMBIGUOUS}: this listener serves several workspaces; name one by \
                             `workspace`"
                        ),
                    )
                    .hint(format!(
                        "the workspaces this device may open: {}",
                        ids.join(", ")
                    )),
                    AMBIGUOUS,
                    None,
                )));
            }
        };
        let Some(rights) = rights_at(chosen) else {
            return Err(Box::new(not_served()));
        };
        // The backend checks the folder against its own; it gets the workspace's path.
        let mut params = params;
        if let Some(root) = &all[chosen].root {
            params["project"] = json!(root.display().to_string());
        }
        let frame = Frame::message(Message::Request { id, method, params }.to_text());
        Ok((chosen, frame, rights))
    }

    fn audit(&self, peer: &str, asked: Option<&str>, outcome: &str, reason: &str) {
        let Some(dir) = &self.0.state_dir else {
            return;
        };
        let remote = dir.join("remote");
        if crate::reattach::private_dir(dir).is_err()
            || crate::reattach::private_dir(&remote).is_err()
        {
            return;
        }
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let line = json!({
            "time": time, "peer": peer, "method": "session.hello", "path": asked,
            "outcome": outcome, "reason": reason, "workspace": Value::Null,
        })
        .to_string();
        if let Err(e) = crate::reattach::append_private(&remote.join("audit.jsonl"), &line) {
            eprintln!("ferris-idea serve: audit log: {e}");
        }
    }
}

/// `workspace.list` (`SPEC-0364` behaviour 8): the workspaces the calling session's device may
/// open; every workspace for a session that is not a device's.
fn list(set: &Weak<Inner>, call: &Call) -> Result<Value, RpcError> {
    let inner = set
        .upgrade()
        .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "the workspace set ended"))?;
    let backend = call
        .session
        .backend_now()
        .ok_or_else(|| RpcError::new(ErrorCode::Unavailable, "the backend ended"))?;
    let peer = backend.session_peer(call.session.id());
    let grants = inner.grants.lock().ok().and_then(|g| g.get(&peer).cloned());
    let rights = backend.session_rights(call.session.id());
    let count = inner.workspaces.len();
    let own = backend.config().workspace.clone();
    let items: Vec<Value> = inner
        .workspaces
        .iter()
        .filter(|w| {
            grants
                .as_ref()
                .is_none_or(|g| g.rights_in(w.root.as_deref(), &rights, count).is_some())
        })
        .map(|w| {
            json!({
                "id": w.id,
                "name": w.name(),
                "current": own.as_deref() == Some(w.id.as_str()),
            })
        })
        .collect();
    Ok(json!({ "workspaces": items }))
}
