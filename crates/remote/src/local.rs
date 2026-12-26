//! A folder on this computer opened through a backend in this process (`local://`, `SPEC-0317`
//! v12): the window's remote-project code path for a local folder, without a registry merge.
//! Nothing listens: the only channel is a pair of in-memory pipes, there is no reattach socket and
//! no network connection. The host functions of `SPEC-0318` live in a crate above this one; the
//! application installs them once with [`set_host_functions`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, DocumentEdit, DocumentEdited, DocumentRegistry,
    ErrorCode, Reconnected, Recovery, RpcError, Transport, WorkspaceSet, in_process,
};
use serde_json::{Value, json};

use crate::live::ProjectLink;
use crate::project::Unsaved;
use crate::ssh::RemoteError;

/// The host label of this computer.
pub const LOCAL: &str = "local://";

/// The peer written to the backend's audit log.
pub const LOCAL_PEER: &str = "local:window";

/// Binds further method families into a backend.
pub type Setup = Arc<dyn Fn(&Backend) + Send + Sync>;

static HOST_FUNCTIONS: OnceLock<Setup> = OnceLock::new();

/// Installs the host functions every `local://` backend of this process gets (the application
/// does this once at start; a second call changes nothing).
pub fn set_host_functions(setup: Setup) {
    let _ = HOST_FUNCTIONS.set(setup);
}

/// The workspace sets of this process's `local://` folders, one per state folder (`SPEC-0317`
/// v18 detail 18): the folders of all windows that keep their state there share it.
static LOCAL_SETS: OnceLock<Mutex<HashMap<PathBuf, WorkspaceSet>>> = OnceLock::new();

fn local_sets() -> std::sync::MutexGuard<'static, HashMap<PathBuf, WorkspaceSet>> {
    LOCAL_SETS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The canonical form of `folder`, which must be an absolute path to an existing folder
/// (`SPEC-0317` v12 detail 2).
pub fn local_folder(folder: &str) -> Result<PathBuf, RemoteError> {
    let path = Path::new(folder.trim());
    if !path.is_absolute() {
        return Err(RemoteError::Failed(format!(
            "{folder}: the folder must be an absolute path"
        )));
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| RemoteError::Failed(format!("{folder}: {e}")))?;
    if !canonical.is_dir() {
        return Err(RemoteError::Failed(format!("{folder} is not a folder")));
    }
    Ok(canonical)
}

/// A folder on this computer served by a backend in this process.
pub struct LocalProject {
    folder: String,
    backend: Backend,
    session: ClientSession,
    /// The window's listener for paired devices, while it accepts them (`SPEC-0376`); dropped
    /// with the project, which ends the devices' sessions.
    access: Option<crate::accept::WindowAccess>,
    /// The project while it is shared with guests (`SPEC-0323` v29); dropped with the project, which ends
    /// it. Never together with `access`.
    sharing: Option<crate::share::Sharing>,
    /// The room family of this backend, bound when the project is first shared.
    room: Option<ferris_idea_session::room::WindowRoom>,
    /// The set this folder is a workspace of, its state folder and its id; `None` for a backend
    /// of its own (`SPEC-0317` v18 detail 18).
    set: Option<(WorkspaceSet, PathBuf, String)>,
}

impl LocalProject {
    /// Opens `folder` (see [`local_folder`]); the backend's audit log goes to `state_dir` (made
    /// 0700), the window keeps recovery copies in `recovery`, and `setup` (or else the functions
    /// of [`set_host_functions`]) is bound into the backend. The documents mirror into a registry
    /// of the backend's own.
    pub fn open(
        folder: &str,
        state_dir: &Path,
        recovery: Option<PathBuf>,
        setup: Option<Setup>,
    ) -> Result<Self, RemoteError> {
        Self::open_in(
            folder,
            state_dir,
            recovery,
            setup,
            DocumentRegistry::default(),
        )
    }

    /// As [`LocalProject::open`], with the documents mirrored into `registry` — a window's
    /// process registry, which its agents read (`SPEC-0317` v14 detail 2).
    pub fn open_in(
        folder: &str,
        state_dir: &Path,
        recovery: Option<PathBuf>,
        setup: Option<Setup>,
        registry: DocumentRegistry,
    ) -> Result<Self, RemoteError> {
        let folder = local_folder(folder)?;
        let state_dir = ferris_idea_session::reattach::private_dir(state_dir)
            .map_err(|e| RemoteError::Failed(e.to_string()))?;
        let config = BackendConfig {
            build: format!("ferris-idea {}", env!("CARGO_PKG_VERSION")),
            folder: Some(folder.clone()),
            state_dir: Some(state_dir.clone()),
            // Nothing listens: no reattach socket (detail 3).
            run_dir: None,
            peer: LOCAL_PEER.into(),
            registry,
            // This backend runs in the process that owns the window: its paired devices may
            // operate the window with the right `ui` (SPEC-0324 v10 behaviour 8b).
            window_ui: true,
            ..BackendConfig::default()
        };
        // With the host functions of the process, the folder joins the set of its state folder
        // (v18 detail 18); a folder nested in a served one, or one with functions of its own,
        // keeps a backend of its own.
        let joined = match (&setup, HOST_FUNCTIONS.get()) {
            (None, Some(bind)) => join_set(&folder, &state_dir, &config, bind.clone()),
            _ => None,
        };
        let (backend, set) = match joined {
            Some((set, id)) => match set.backend(&id) {
                Some(b) => (b, Some((set, state_dir.clone(), id))),
                None => {
                    return Err(RemoteError::Failed(format!(
                        "{LOCAL}: workspace {id} is gone"
                    )));
                }
            },
            None => {
                let backend = Backend::new(config);
                if let Some(s) = setup.as_ref().or_else(|| HOST_FUNCTIONS.get()) {
                    s(&backend);
                }
                (backend, None)
            }
        };
        let transport = match &set {
            Some((set, _, _)) => owner_channel(set),
            None => channel(&backend),
        };
        let folder = folder.display().to_string();
        let recovery = recovery.map(|dir| Recovery {
            dir,
            host: LOCAL.to_owned(),
            folder: folder.clone(),
        });
        let session = ClientSession::open(
            transport,
            &folder,
            &format!("ferris-idea {}", env!("CARGO_PKG_VERSION")),
            LOCAL,
            recovery,
        )
        .map_err(rpc)?;
        Ok(Self {
            folder,
            backend,
            session,
            access: None,
            sharing: None,
            room: None,
            set,
        })
    }

    /// The new connection of the window: through the set when the folder is a workspace of one.
    fn connect(&self) -> Transport {
        match &self.set {
            Some((set, _, _)) => owner_channel(set),
            None => channel(&self.backend),
        }
    }

    /// The backend serving the session.
    pub fn backend(&self) -> &Backend {
        &self.backend
    }
}

/// Adds `folder` to the set of `state_dir`, or starts that set with it: answers the set and the
/// folder's id, or `None` when the set refuses it (nested, served already, full).
fn join_set(
    folder: &Path,
    state_dir: &Path,
    config: &BackendConfig,
    bind: Setup,
) -> Option<(WorkspaceSet, String)> {
    let mut sets = local_sets();
    if let Some(set) = sets.get(state_dir) {
        let set = set.clone();
        return set.add(folder).ok().map(|id| (set, id));
    }
    let set = WorkspaceSet::build(&[folder.to_path_buf()], config, move |b| bind(b)).ok()?;
    let id = set.workspaces().first()?.id.clone();
    sets.insert(state_dir.to_path_buf(), set.clone());
    Some((set, id))
}

/// A connection of the window, the owner of the process, to `set` (`SPEC-0364` v2 behaviour 17).
fn owner_channel(set: &WorkspaceSet) -> Transport {
    let (window, server) = in_process();
    let s = set.clone();
    std::thread::spawn(move || s.serve_owner(server));
    window
}

impl LocalProject {
    /// The folder leaves its set when the window closes; the set goes with its last folder
    /// (v18 detail 18). Nothing for a backend of its own.
    fn leave_set(&mut self) {
        let Some((set, state_dir, id)) = self.set.take() else {
            return;
        };
        let mut sets = local_sets();
        if set.workspaces().len() > 1 {
            let _ = set.remove(&id);
        } else {
            sets.remove(&state_dir);
            self.backend.retire("closed");
        }
    }
}

impl Drop for LocalProject {
    fn drop(&mut self) {
        self.leave_set();
    }
}

fn channel(backend: &Backend) -> Transport {
    let (window, server) = in_process();
    let b = backend.clone();
    std::thread::spawn(move || b.serve(server));
    window
}

fn rpc(e: RpcError) -> RemoteError {
    RemoteError::Failed(format!("{LOCAL}: {}: {}", e.code.as_str(), e.message))
}

/// Ends `session` after dealing with its unsaved documents as `unsaved` says; answers the names of
/// those documents.
pub(crate) fn close_session(
    session: &mut ClientSession,
    host: &str,
    unsaved: Unsaved,
) -> Result<Vec<String>, RemoteError> {
    let open: Vec<String> = session
        .docs()
        .filter(|d| d.modified || d.pending() > 0)
        .map(|d| d.doc.clone())
        .collect();
    match unsaved {
        Unsaved::Refuse if !open.is_empty() => {
            return Err(RemoteError::Failed(format!(
                "{} unsaved: {}; nothing was closed",
                open.len(),
                open.join(", ")
            )));
        }
        Unsaved::Save => {
            for doc in &open {
                session.save(doc, false).map_err(|e| {
                    RemoteError::Failed(format!("{host}: {}: {}", e.code.as_str(), e.message))
                })?;
            }
        }
        _ => {}
    }
    let _ = session.bye();
    Ok(open)
}

impl ProjectLink for LocalProject {
    fn session(&mut self) -> &mut ClientSession {
        &mut self.session
    }

    fn session_ref(&self) -> &ClientSession {
        &self.session
    }

    fn reconnect(&mut self) -> Result<Reconnected, RemoteError> {
        // The backend lives as long as this project, so the session resumes on it (detail 5).
        match self.session.resume(self.connect()) {
            Ok(r) => Ok(r),
            Err(e) if matches!(e.code, ErrorCode::NotFound | ErrorCode::Denied) => {
                self.session.replace_backend(self.connect()).map_err(rpc)
            }
            Err(e) => Err(rpc(e)),
        }
    }

    fn break_connection(&mut self) {
        self.session.drop_connection();
    }

    fn agent_change(&mut self, edits: &[DocumentEdit]) -> Result<Vec<DocumentEdited>, String> {
        self.backend.agent_change(edits)
    }

    fn accept_devices(
        &mut self,
        access: crate::accept::Access,
    ) -> Result<std::net::SocketAddr, crate::accept::AcceptError> {
        if let Some(on) = self.access.as_ref().filter(|a| a.state().is_some()) {
            return Err(crate::accept::AcceptError::AlreadyOn(on.addr()));
        }
        if self.sharing.as_ref().is_some_and(|s| s.state().is_some()) {
            return Err(crate::accept::AcceptError::Shared);
        }
        let on = crate::accept::WindowAccess::start(&self.backend, access)?;
        let addr = on.addr();
        self.access = Some(on);
        Ok(addr)
    }

    fn remote_access(&self) -> Option<crate::accept::AccessState> {
        let shared = self.sharing.as_ref().and_then(|s| s.state());
        shared.or_else(|| {
            self.access
                .as_ref()
                .and_then(crate::accept::WindowAccess::state)
        })
    }

    fn share(
        &mut self,
        access: crate::accept::Access,
    ) -> Result<std::net::SocketAddr, crate::share::ShareError> {
        if let Some(on) = self.sharing.as_ref().filter(|s| s.state().is_some()) {
            return Err(crate::accept::AcceptError::AlreadyOn(on.addr()).into());
        }
        // One listener (behaviour 107): the person's own devices leave first.
        self.stop_access(crate::accept::ACCESS_OFF);
        let backend = &self.backend;
        let room = (self.room).get_or_insert_with(|| crate::share::window_room(backend));
        let name = Path::new(&self.folder).file_name();
        let name = name.map_or_else(|| "project".into(), |n| n.to_string_lossy());
        let on = crate::share::Sharing::start(backend, room, &name, access)?;
        let addr = on.addr();
        self.sharing = Some(on);
        Ok(addr)
    }

    fn sharing(&self) -> Option<&crate::share::Sharing> {
        self.sharing.as_ref().filter(|s| s.state().is_some())
    }

    fn stop_access(&mut self, why: &str) {
        if let Some(on) = self.access.take() {
            on.stop(why);
        }
        if let Some(on) = self.sharing.take() {
            on.stop(why);
        }
    }

    fn close(&mut self, unsaved: Unsaved) -> Result<Vec<String>, RemoteError> {
        let closed = close_session(&mut self.session, LOCAL, unsaved)?;
        // The devices' sessions end with the window's (`SPEC-0376` behaviour 12).
        self.stop_access(crate::accept::WINDOW_CLOSED);
        self.leave_set();
        Ok(closed)
    }

    fn describe(&mut self) -> Value {
        self.session.pump(Duration::ZERO);
        json!({
            "host": LOCAL,
            "folder": self.folder,
            "state": if self.session.connected() { "connected" } else { "disconnected" },
            "backend": {
                "version": self.session.info.build,
                "platform": self.session.info.platform,
                "installed": "in process",
                "session": self.session.info.session,
            },
            "pending_edits": self.session.pending_edits(),
            "unsaved": self.session.docs().filter(|d| d.modified || d.pending() > 0)
                .map(|d| d.doc.clone()).collect::<Vec<_>>(),
        })
    }

    fn connection_log(&self) -> Vec<String> {
        self.session.log.clone()
    }

    fn host(&self) -> String {
        LOCAL.to_owned()
    }

    fn folder(&self) -> String {
        self.folder.clone()
    }
}
