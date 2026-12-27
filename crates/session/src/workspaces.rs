//! A workspace set (`SPEC-0364`, M10.4): several folders served by one process, each a [`Backend`]
//! of its own with exactly one folder. A connection reaches one workspace, chosen by its
//! `session.hello`; nothing of one workspace is reachable through another, and a paired device
//! opens only the workspaces it was granted, with the rights in both its device rights and the
//! grant.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::backend::{Backend, BackendConfig, Call, Peer, Right, SignIn};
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
/// The reason a session ends when its workspace is removed from the set (`SPEC-0364` v2
/// behaviour 21).
pub const REMOVED: &str = "workspace-removed";

/// What a set gives every backend it makes: host families, the project room.
type Bind = Arc<dyn Fn(&Backend) + Send + Sync>;

/// The workspaces a paired device may open (`SPEC-0364` behaviours 11, 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grants {
    /// A device paired before grants existed: the only workspace of a set of one, none otherwise.
    Legacy,
    /// The process owner (`--stdio`, the `--wss` owner credential): every workspace of the set
    /// with its own rights (`SPEC-0364` v2 behaviours 17, 18).
    All,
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
            Self::All => Some(device.to_vec()),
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
#[derive(Clone)]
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
    workspaces: RwLock<Vec<Workspace>>,
    /// The settings of a workspace added later, and what binds its backend (`SPEC-0364` v2).
    base: BackendConfig,
    bind: Bind,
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
        let base = BackendConfig {
            folder: None,
            workspace: None,
            ..config.clone()
        };
        Self::assemble(
            vec![Workspace { id, root, backend }],
            base,
            Arc::new(|_: &Backend| {}),
        )
    }
}

/// The ids of `roots`, in order (`SPEC-0364` behaviour 2).
pub fn workspace_ids(roots: &[&Path]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(roots.len());
    for root in roots {
        let id = next_id(root, &out);
        out.push(id);
    }
    out
}

/// The id of `root` among the ids `taken` (`SPEC-0364` behaviour 2): ids in use never change.
fn next_id(root: &Path, taken: &[String]) -> String {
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
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

impl WorkspaceSet {
    /// A set of `folders`, each a backend with `base`'s settings and that folder, given to `bind`
    /// before anything is served (host families, the project room). Refused, naming the folder,
    /// for a missing folder, a file, a duplicate, a nested folder or more than
    /// [`MAX_WORKSPACES`] (`SPEC-0364` behaviour 3).
    pub fn build(
        folders: &[PathBuf],
        base: &BackendConfig,
        bind: impl Fn(&Backend) + Send + Sync + 'static,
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
        let base = BackendConfig {
            folder: None,
            workspace: None,
            ..base.clone()
        };
        Ok(Self::assemble(workspaces, base, Arc::new(bind)))
    }

    fn assemble(workspaces: Vec<Workspace>, base: BackendConfig, bind: Bind) -> Self {
        let inner = Arc::new(Inner {
            hello_timeout: base.hello_timeout,
            state_dir: base.state_dir.clone(),
            workspaces: RwLock::new(Vec::new()),
            base,
            bind,
            grants: Mutex::default(),
        });
        for ws in &workspaces {
            register_list(&inner, &ws.backend);
        }
        *inner.workspaces.write().unwrap_or_else(|e| e.into_inner()) = workspaces;
        Self(inner)
    }

    /// The workspaces now, in the order they were given and added.
    pub fn workspaces(&self) -> Vec<Workspace> {
        self.0
            .workspaces
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The backend of workspace `id`.
    pub fn backend(&self, id: &str) -> Option<Backend> {
        self.workspaces()
            .into_iter()
            .find(|w| w.id == id)
            .map(|w| w.backend)
    }

    /// Adds `folder` as a workspace while the set is served (`SPEC-0364` v2 behaviour 20):
    /// refused, naming the folder, as behaviour 3 says against the current set. Answers its id;
    /// the ids in use stay.
    pub fn add(&self, folder: &Path) -> Result<String, String> {
        let added = self.try_add(folder);
        let (target, outcome) = match &added {
            Ok(id) => (id.clone(), "added"),
            Err(_) => (folder.display().to_string(), "refused"),
        };
        self.audit_event("workspace.add", Some(&target), outcome);
        let root = added.as_ref().ok().and(std::fs::canonicalize(folder).ok());
        if let Some(root) = root {
            self.changed(&root);
        }
        added
    }

    fn try_add(&self, folder: &Path) -> Result<String, String> {
        let root =
            std::fs::canonicalize(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        if !root.is_dir() {
            return Err(format!("{} is not a folder", folder.display()));
        }
        let mut list = self.0.workspaces.write().unwrap_or_else(|e| e.into_inner());
        if list.len() >= MAX_WORKSPACES {
            return Err(format!(
                "{} cannot be added: one process serves at most {MAX_WORKSPACES} folders",
                folder.display()
            ));
        }
        for w in list.iter() {
            let Some(other) = w.root.as_deref() else {
                continue;
            };
            if other == root {
                return Err(format!("{} is served already", folder.display()));
            }
            if root.starts_with(other) || other.starts_with(&root) {
                return Err(format!(
                    "{} and the served {} are nested: a session of the outer folder would reach \
                     the inner one without its grant",
                    folder.display(),
                    other.display()
                ));
            }
        }
        let taken: Vec<String> = list.iter().map(|w| w.id.clone()).collect();
        let id = next_id(&root, &taken);
        let backend = Backend::new(BackendConfig {
            folder: Some(root.clone()),
            workspace: Some(id.clone()),
            ..self.0.base.clone()
        });
        (self.0.bind)(&backend);
        register_list(&self.0, &backend);
        list.push(Workspace {
            id: id.clone(),
            root: Some(root),
            backend,
        });
        Ok(id)
    }

    /// Removes the workspace with id or folder `key` (`SPEC-0364` v2 behaviour 21): its sessions
    /// end with [`REMOVED`]; the last workspace stays. Answers its id.
    pub fn remove(&self, key: &str) -> Result<String, String> {
        let removed = self.try_remove(key);
        let (target, outcome) = match &removed {
            Ok(w) => (w.id.clone(), "removed"),
            Err(_) => (key.to_owned(), "refused"),
        };
        self.audit_event("workspace.remove", Some(&target), outcome);
        let w = removed?;
        w.backend.retire(REMOVED);
        if let Some(root) = &w.root {
            self.changed(root);
        }
        Ok(w.id)
    }

    fn try_remove(&self, key: &str) -> Result<Workspace, String> {
        let canonical = std::fs::canonicalize(key).ok();
        let mut list = self.0.workspaces.write().unwrap_or_else(|e| e.into_inner());
        let i = list
            .iter()
            .position(|w| {
                w.id == key
                    || w.root.as_deref() == Some(Path::new(key))
                    || (canonical.is_some() && w.root == canonical)
            })
            .ok_or_else(|| format!("no workspace {key} is served"))?;
        if list.len() == 1 {
            return Err(format!(
                "{key} is the last workspace: a set keeps one workspace"
            ));
        }
        Ok(list.remove(i))
    }

    /// After the set changed around `root` (`SPEC-0364` v2 behaviours 22, 24): devices without a
    /// grant list keep a workspace only in a set of one; the sessions whose `workspace.list`
    /// changes are told `workspace.changed`; guests and other devices hear nothing.
    fn changed(&self, root: &Path) {
        let all = self.workspaces();
        let grants = self.0.grants.lock().map(|g| g.clone()).unwrap_or_default();
        if all.len() > 1 {
            for (name, g) in &grants {
                if *g == Grants::Legacy {
                    for w in &all {
                        w.backend.end_sessions_why(name, GRANT_REMOVED);
                    }
                }
            }
        }
        for w in &all {
            w.backend
                .notify_where("workspace.changed", json!({}), |peer| match peer {
                    None => true,
                    Some(name) => grants.get(name).is_some_and(|g| match g {
                        Grants::All => true,
                        Grants::Only(list) => list.iter().any(|(f, _)| f == root),
                        Grants::Legacy => false,
                    }),
                });
        }
    }

    /// Ends every session of the devices whose name starts with `prefix` (revocation).
    pub fn end_sessions_of(&self, prefix: &str) {
        for ws in &self.workspaces() {
            ws.backend.end_sessions_of(prefix);
        }
    }

    /// Takes from the revoked device with `fingerprint` the hosted agents it started in any project
    /// of this process (`SPEC-0324` v12 behaviour 9b).
    pub fn release_agents_of(&self, fingerprint: &str) {
        ferris_idea_core::agent_host::release_device(fingerprint);
    }

    /// Ends those sessions with `why` in the log.
    pub fn end_sessions_why(&self, prefix: &str, why: &str) {
        for ws in &self.workspaces() {
            ws.backend.end_sessions_why(prefix, why);
        }
    }

    /// Posts a notice to every session of every workspace.
    pub fn post_notice(&self, kind: &str, title: &str, detail: Option<&str>) {
        for ws in &self.workspaces() {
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
        let all = self.workspaces();
        let count = all.len();
        let mut ended = false;
        for ws in &all {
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
        self.serve_routed(transport, peer, None, grants, false);
    }

    /// As [`WorkspaceSet::serve_device`] for a person signed in on the server, whose connection came
    /// with `sign_in` (`SPEC-0323` v26 behaviour 102).
    pub fn serve_person(&self, transport: Transport, peer: Peer, sign_in: SignIn, grants: Grants) {
        self.serve_routed(transport, peer, Some(sign_in), grants, false);
    }

    /// Serves one connection of the process owner (`serve --stdio`, `SPEC-0364` v2 behaviour 17):
    /// its hello chooses any workspace of the set, and the session has the owner's rights there.
    pub fn serve_owner(&self, transport: Transport) {
        let peer = Peer {
            name: self
                .workspaces()
                .first()
                .map_or_else(|| "local".to_owned(), |w| w.backend.config().peer.clone()),
            rights: Right::ALL.to_vec(),
        };
        self.serve_routed(transport, peer, None, Grants::All, true);
    }

    /// The canonical folder of the workspace whose project room has `link` as a live anonymous
    /// link (`SPEC-0364` v2 behaviour 18).
    pub fn anonymous_link_root(&self, link: &str) -> Option<PathBuf> {
        self.workspaces()
            .into_iter()
            .find(|w| w.backend.anonymous_link_live(link))
            .and_then(|w| w.root)
    }

    /// The number of live sessions in all workspaces.
    pub fn sessions(&self) -> usize {
        self.workspaces().iter().map(|w| w.backend.sessions()).sum()
    }

    /// Waits until every workspace that ever had a session has none, or `limit` passed.
    pub fn wait_idle(&self, limit: Duration) -> bool {
        let deadline = Instant::now().checked_add(limit);
        loop {
            if self.workspaces().iter().any(|w| w.backend.sessions() > 0) {
                let left = deadline.map_or(limit, |d| d.saturating_duration_since(Instant::now()));
                if left.is_zero() {
                    return false;
                }
                std::thread::sleep(left.min(Duration::from_millis(200)));
                continue;
            }
            return true;
        }
    }

    /// Whether the audit lines go to a sealed log (`SPEC-0385` behaviour 52).
    pub fn sealed_audit(&self) -> bool {
        self.workspaces()
            .first()
            .is_some_and(|w| w.backend.config().audit.is_some())
    }

    /// Writes one line to the shared audit log (through the first workspace's backend).
    pub fn audit_event(&self, method: &str, target: Option<&str>, outcome: &str) {
        if let Some(w) = self.workspaces().first() {
            w.backend.audit_event(method, target, outcome);
        }
    }

    /// The same for something done to a device ([`Backend::device_event`]).
    pub fn device_event(&self, method: &str, target: Option<&str>, outcome: &str) {
        if let Some(w) = self.workspaces().first() {
            w.backend.device_event(method, target, outcome);
        }
    }

    /// Serves a connection routed by its first message; `owner` sessions run as the backend's
    /// own peer (no device), the others as `peer`.
    fn serve_routed(
        &self,
        transport: Transport,
        peer: Peer,
        sign_in: Option<SignIn>,
        grants: Grants,
        owner: bool,
    ) {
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
        let all = self.workspaces();
        match self.route(&all, &first, &peer, &grants) {
            Ok((i, frame, rights)) => {
                if let Ok(mut known) = self.0.grants.lock() {
                    known.insert(peer.name.clone(), grants);
                }
                let peer = (!owner).then_some(Peer {
                    name: peer.name,
                    rights,
                });
                let transport = Transport {
                    reader,
                    writer,
                    closer,
                };
                all[i]
                    .backend
                    .serve_signed_in(transport, frame, peer, sign_in);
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
        all: &[Workspace],
        first: &Frame,
        peer: &Peer,
        grants: &Grants,
    ) -> Result<(usize, Frame, Vec<Right>), Box<Refused>> {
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

/// Registers `workspace.list` on a backend of the set.
fn register_list(inner: &Arc<Inner>, backend: &Backend) {
    let weak = Arc::downgrade(inner);
    backend.register(
        "workspace",
        "workspace.list",
        Right::View,
        Arc::new(move |call: &Call| list(&weak, call)),
    );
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
    let all = inner
        .workspaces
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let count = all.len();
    let own = backend.config().workspace.clone();
    let items: Vec<Value> = all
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
