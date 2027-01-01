//! A remote project in a project window (`SPEC-0317` v3): Remote Development opens a folder of an
//! SSH host; the window's project tree lists the host folder through `fs.*`, its editors hold the
//! session's documents (`doc.*`: typing applied at once, saving on the host, the host's changes
//! merged in), the title and the status bar name the host, and the connection widget follows the
//! supervisor of [`LiveProject`] through Connected, Reconnecting and Disconnected. After a crash of
//! the window, opening the project again offers the recovery copies.
//!
//! Nothing of the project is read or written on this machine: the window stands for the host
//! folder with a folder of its own state (`<settings>/remote/projects/<key>/<name>`, 0700), which
//! also takes the window's own files (tool window layout, recent files).

use ferris_idea_i18n::protected;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_core::file_ops::DeletePlan;
use ferris_idea_i18n::t;
use ferris_idea_remote::{
    ConnState, DocState, DocSync, Follow, LiveProject, Restored, Synced, Timing, WORKSPACE_CHANGED,
    Workspace,
};
use ferris_idea_session::{ErrorCode, RecoveryCopy, RpcError};
use gpui::{
    AnyWindowHandle, App, AppContext, Context, Entity, Global, Window, div, prelude::*, px,
};
use serde_json::{Value, json};

use super::{WorkbenchView, c, status_widget};
use crate::palette::Palette;
use crate::project_tree::{ProjectTree, RemoteListing};
use crate::status_note_model::StatusAnswer;
use crate::tips::Tipped;

/// How long a save that somebody waits for tries a busy session again, all its files together
/// (`SPEC-0317` v31 detail 38).
pub(super) const BUSY: Duration = Duration::from_secs(2);

/// Where remote projects keep the window's state — stand-in folders, recovery copies, the recent
/// remote projects; the self-test points it into its own folder. Default: `<settings>/remote`.
pub struct RemoteStateDir(pub PathBuf);

impl Global for RemoteStateDir {}

/// The state folder of remote projects.
pub fn state_dir(cx: &App) -> Option<PathBuf> {
    match cx.try_global::<RemoteStateDir>() {
        Some(d) => Some(d.0.clone()),
        None => ferris_idea_core::user_config_dir().map(|d| d.join("remote")),
    }
}

/// Recovery copies of remote documents (`SPEC-0317` behaviour 13).
pub fn recovery_dir(base: &Path) -> PathBuf {
    base.join("recovery")
}

/// The recent remote projects (behaviour 1, SEC-10: host and folder only, 0600).
pub fn recent_file(base: &Path) -> PathBuf {
    ferris_idea_remote::recent_remote_file(base)
}

/// The folder of this machine that stands for `folder` on `host` in the window.
pub fn stand_in(base: &Path, host: &str, folder: &str) -> PathBuf {
    let key = ferris_idea_session::ot::str_hash(&format!("{host}\n{folder}"));
    base.join("projects")
        .join(key)
        .join(stand_in_name(folder, cfg!(windows)))
}

/// The host as a window title shows it: `local://` is "This Computer" (`SPEC-0317` v12 detail 5).
fn shown_host(host: &str) -> String {
    if host == ferris_idea_remote::local::LOCAL {
        t!("frame-this-computer")
    } else {
        host.to_owned()
    }
}

/// The title of the window of `live`: folder name and host (behaviour 6).
fn title_of(live: &LiveProject) -> String {
    format!(
        "{} — {}",
        folder_name(&live.folder()),
        shown_host(&live.host())
    )
}

fn folder_name(folder: &str) -> String {
    ferris_idea_remote::folder_name(folder)
        .unwrap_or("/")
        .to_owned()
}

/// The name of the stand-in folder for `folder`: its own, unless this is Windows and the name of a
/// folder elsewhere would lead out of the place it is joined to (`C:`, a `\`) or not be kept.
fn stand_in_name(folder: &str, windows: bool) -> String {
    let name = folder_name(folder);
    let refused = name.contains(['/', '\\'])
        || ferris_idea_session::paths::windows_name_problem(&name).is_some();
    if windows && refused {
        return "project".into();
    }
    name
}

/// What a stop at a file of a remote project needs (`SPEC-0322` v5 behaviour 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExecutionStep {
    /// The frame is outside the project: nothing opens here.
    Nothing,
    /// The editor is there.
    MarkNow,
    /// The document is already on its way; only the line changes.
    MarkOnArrival,
    /// The document has to be opened through the session first.
    OpenThenMark,
}

fn execution_point_step(inside: bool, has_editor: bool, on_its_way: bool) -> ExecutionStep {
    match (inside, has_editor, on_its_way) {
        (false, ..) => ExecutionStep::Nothing,
        (true, true, _) => ExecutionStep::MarkNow,
        (true, false, true) => ExecutionStep::MarkOnArrival,
        (true, false, false) => ExecutionStep::OpenThenMark,
    }
}

/// Drops the waiting execution points of files other than `keep`; true when `keep`'s document is
/// already on its way (with any waiting place, so it is not opened twice).
fn forget_other_execution_points(
    places: &mut HashMap<PathBuf, super::remote_host::PendingPlace>,
    keep: &Path,
) -> bool {
    places.retain(|p, place| {
        p == keep || !matches!(place, super::remote_host::PendingPlace::Execution(_))
    });
    places.contains_key(keep)
}

/// Windows of open remote projects, by `host|folder`.
#[derive(Default)]
struct RemoteWindows(HashMap<String, AnyWindowHandle>);

impl Global for RemoteWindows {}

/// The windows of remote projects still open.
pub(crate) fn remote_windows(cx: &App) -> Vec<AnyWindowHandle> {
    let open = cx.windows();
    cx.try_global::<RemoteWindows>()
        .map(|m| m.0.values().filter(|w| open.contains(w)).copied().collect())
        .unwrap_or_default()
}

/// Closes a remote project's window after this update; after the last one the Welcome window is
/// there (`SPEC-0094` v11 behaviour 9).
fn close_window(window: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        crate::project_windows::welcome_before_the_last_goes(&[window], cx);
        let _ = window.update(cx, |_, window, _| window.remove_window());
    });
}

fn key(host: &str, folder: &str) -> String {
    format!("{host}|{folder}")
}

/// One open document of the remote project.
struct Doc {
    sync: DocSync,
    /// When the editor and the replica have to meet again.
    follow: Follow,
    /// Saving asks first: the host file changed since the window's text was based on it.
    confirm: bool,
}

/// The remote project of a window.
pub(super) struct RemoteWindow {
    pub(super) live: LiveProject,
    listing: RemoteListing,
    pub(super) stand_in: PathBuf,
    /// The window's state of the host functions: terminals, runs, ports, trust (`SPEC-0318` v2).
    pub(super) host: super::remote_host::HostState,
    docs: HashMap<PathBuf, Doc>,
    states: HashMap<String, DocState>,
    listing_now: HashSet<PathBuf>,
    /// Folders asked for again while their listing was on its way: that answer may be older
    /// than the change that made the tree ask, so they are listed once more.
    listing_again: HashSet<PathBuf>,
    shown_generation: u64,
    /// The project room as the window shows it (`SPEC-0323` v5).
    pub(super) room: super::room::RoomState,
    /// The terminals of paired devices the window shows (`SPEC-0376` behaviour 9b).
    pub(super) device_terms: Vec<super::device_runs::DeviceTerm>,
    /// The workspaces of the host's set this session may open (`SPEC-0364` v2 behaviours 8, 24);
    /// empty when the backend serves no set.
    workspaces: Vec<Workspace>,
    /// Files of a `local://` folder this window opened from disk, not as documents of the store,
    /// because a file property action changed them (`SPEC-0317` v16.2 detail 14).
    on_disk: HashSet<PathBuf>,
    /// Documents asked for whose text has not arrived yet.
    opening: HashSet<PathBuf>,
    /// The agents at work on the host (`SPEC-0393` behaviour 31).
    pub(super) agents: super::host_agents::HostAgents,
    /// The kept copies have not been offered yet (`SPEC-0317` v30 detail 36).
    offer_due: bool,
}

impl Drop for RemoteWindow {
    fn drop(&mut self) {
        // A window that goes without closing its project still ends the session; recovery copies
        // of unsaved text stay (behaviour 11, 13).
        ferris_idea_remote::ports::close_all(&self.live.host(), &self.live.folder());
        if self.live.state() != ConnState::Closed {
            let live = self.live.clone();
            std::thread::spawn(move || {
                let _ = live.close(ferris_idea_remote::Unsaved::Discard);
            });
        }
    }
}

/// Opens `live` in a project window of its own (`SPEC-0317` v3 behaviours 5–6); the project is
/// published for agents (behaviour 20). Returns the window.
pub fn open_live_window(live: LiveProject, cx: &mut App) -> Result<AnyWindowHandle, String> {
    let host = live.host();
    let folder = live.folder();
    if let Some(w) = cx
        .try_global::<RemoteWindows>()
        .and_then(|m| m.0.get(&key(&host, &folder)).copied())
        && w.update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return Ok(w);
    }
    let base = state_dir(cx).ok_or("no settings folder for remote projects")?; // not-shown: an MCP answer; crate_words words it in the form
    // A folder on this computer is the window's root itself (`SPEC-0317` v15 detail 1); another
    // host's folder gets an empty stand-in of its own.
    let local = host == ferris_idea_remote::local::LOCAL;
    let root = if local {
        PathBuf::from(&folder)
    } else {
        stand_in(&base, &host, &folder)
    };
    let private = if local {
        vec![base.clone()]
    } else {
        vec![base.clone(), root.clone()]
    };
    for dir in private {
        ferris_idea_session::reattach::private_dir(&dir).map_err(|e| e.to_string())?;
    }
    let title = title_of(&live);
    let options = crate::project_windows::window_options(&title, cx);
    let shown = live.clone();
    let handle = cx
        .open_window_sync(options, move |window, cx| {
            crate::x11_wake::until_first_frame(window);
            window.set_window_title(&title);
            let bench = cx.new(|cx| WorkbenchView::new_remote(shown.clone(), &root, cx));
            let handle = window.window_handle();
            bench.update(cx, |b, cx| {
                b.set_room_window(handle);
                b.watch_window(window, cx);
            });
            window.focus(&bench.read(cx).start_focus(cx), cx);
            // Its question before closing serves the button drawn in the window, too.
            let window = &mut crate::window_buttons::Asking(window);
            crate::appearance::watch_os_appearance(window);
            let weak = bench.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                let closes = weak
                    .update(cx, |b, cx| b.remote_should_close(window, cx))
                    .unwrap_or(true);
                if closes {
                    let this = window.window_handle();
                    crate::project_windows::welcome_before_the_last_goes(&[this], cx);
                }
                closes
            });
            bench
        })
        .map_err(|e| e.to_string())?;
    live.publish();
    cx.default_global::<RemoteWindows>()
        .0
        .insert(key(&host, &folder), handle.into());
    Ok(handle.into())
}

fn rpc_text(e: &RpcError) -> String {
    e.message.clone()
}

impl WorkbenchView {
    /// A project window on a remote project: the tree and the editors go through `live`.
    pub(super) fn new_remote(live: LiveProject, root: &Path, cx: &mut Context<Self>) -> Self {
        let local = live.host() == ferris_idea_remote::local::LOCAL;
        let mut b = Self::new(root, cx);
        // Nothing of the project runs on this machine; its stand-in folder holds no code. A
        // `local://` window's root is the folder itself and keeps its Safe Mode (v15 detail 1).
        if !local {
            b.safe_mode = false;
        }
        let listing = RemoteListing::default();
        b.tree = ProjectTree::remote(root, listing.clone());
        b.remote_project = Some(RemoteWindow {
            live,
            listing,
            stand_in: root.to_path_buf(),
            docs: HashMap::new(),
            states: HashMap::new(),
            listing_now: HashSet::new(),
            listing_again: HashSet::new(),
            shown_generation: u64::MAX,
            host: super::remote_host::HostState::default(),
            room: super::room::RoomState::default(),
            device_terms: Vec::new(),
            workspaces: Vec::new(),
            on_disk: HashSet::new(),
            opening: HashSet::new(),
            agents: Default::default(),
            offer_due: true,
        });
        // Host terminals live with their session (`SPEC-0318` v2 detail 2): no saved tabs. The
        // shells of a `local://` window are this machine's and come back (`SPEC-0317` v27).
        b.terminals_restored = !local;
        if let Some(r) = &b.remote_project {
            r.live.set_window_root(root);
        }
        cx.on_app_quit(|this, _| {
            this.remote_bye();
            async {}
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if this.update(cx, |b, cx| b.remote_tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        b
    }

    /// Whether the project's files are on another machine (`SPEC-0317` v15 detail 2): a remote
    /// project not on this computer. A `local://` window's files are this machine's, so what
    /// works on files here works in it.
    pub fn files_elsewhere(&self) -> bool {
        self.remote_project
            .as_ref()
            .is_some_and(|r| r.live.host() != ferris_idea_remote::local::LOCAL)
    }

    /// Cut, Copy, Copy… and Paste of files where the project's files are on another machine:
    /// refused with the reason in the status bar (answers true). A `local://` window's files are
    /// here and move and copy as in a local window (`SPEC-0317` v16 detail 11).
    pub(super) fn transfer_elsewhere(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.files_elsewhere() {
            return false;
        }
        self.status = Some(t!("remote-no-clipboard"));
        cx.notify();
        true
    }

    /// After a file operation of this window: the folders of `paths`, and `paths` themselves,
    /// are listed again, so a remote project's tree shows the change at once instead of after
    /// the backend's file watcher (`SPEC-0317` v16 detail 11). Nothing in a local window.
    pub(super) fn relist(&self, paths: &[PathBuf]) {
        let Some(r) = &self.remote_project else {
            return;
        };
        for p in paths {
            r.listing.forget(p);
            if let Some(parent) = p.parent() {
                r.listing.forget(parent);
            }
        }
    }

    /// The open document `old` of a `local://` folder was moved or renamed to `new` on disk by a
    /// file operation of this window: its tabs stay where they are in every group, with their
    /// views and undo steps (`SPEC-0317` v21 detail 24, `SPEC-0275` behaviour 21).
    pub(super) fn store_tab_follows(
        &mut self,
        old: &Path,
        new: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editors.contains_key(new) || !self.tabs_under(new).is_empty() {
            // A tab of a file that was deleted behind the window's back goes by this name: it
            // stays, with what was typed into it.
            self.close_tabs_under(old, window, cx);
            self.open(new, window, cx);
            return;
        }
        self.follow_renamed_file(old, new, cx);
        for view in self
            .editors
            .get(new)
            .cloned()
            .into_iter()
            .chain(self.twins(new))
        {
            view.update(cx, |e, cx| e.redetect_language(cx));
        }
        self.recent.touch(new);
        self.recent.save(&self.root);
        self.focus_active(window, cx);
        cx.notify();
    }

    /// `old`, moved to `new` on disk, is open from disk in a `local://` window: it opens from disk
    /// at its new name too, as a file keeps the way it was opened while it is open (`SPEC-0317`
    /// v16.2 detail 14).
    pub(super) fn stays_on_disk(&mut self, old: &Path, new: &Path) {
        let open = self.editors.contains_key(old);
        if let Some(r) = self.remote_project.as_mut()
            && (r.on_disk.remove(old) || open)
        {
            r.on_disk.insert(new.to_path_buf());
        }
    }

    /// The backend moved the open document `from` to `to` for another member (`SPEC-0317` v26
    /// detail 29): its views follow in every group with their text, undo steps and unsaved changes.
    fn remote_doc_moved(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        let Some(new) = self.remote_local_path(to) else {
            return;
        };
        let taken = self.editors.contains_key(&new);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let old = r.docs.iter().find(|(_, d)| d.sync.doc == from);
        let Some(old) = old.map(|(p, _)| p.clone()) else {
            return;
        };
        let Some(mut d) = r.docs.remove(&old).filter(|_| !taken) else {
            // A project room moved it over a deleted file this window still shows: that tab is the
            // document's now, and this one keeps its text and says so when it is saved.
            return;
        };
        d.sync.doc = to.to_owned();
        r.docs.insert(new.clone(), d);
        self.follow_renamed_file(&old, &new, cx);
        let view = self.editors.get(&new).cloned();
        for view in view.into_iter().chain(self.twins(&new)) {
            view.update(cx, |e, cx| e.redetect_language(cx));
        }
        self.recent.touch(&new);
        self.recent.save(&self.root);
    }

    /// The document of `from`, whose editor already goes by `to`, becomes the store's document of
    /// `to` (`SPEC-0317` v20 detail 20): the one at the old name is closed, and the editor's
    /// unsaved changes go to the new one. Without unsaved changes the editor takes the file's
    /// text, which may have changed with the move (a package line). Nothing for other files.
    pub(super) fn store_doc_follows(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        let (Some(rel), Some(editor)) = (self.remote_rel(to), self.editors.get(to).cloned()) else {
            return;
        };
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        if r.on_disk.remove(from) {
            r.on_disk.insert(to.to_path_buf());
        }
        let Some(old) = r.docs.remove(from) else {
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        let unsaved = old.sync.modified || text != old.sync.synced;
        let live = r.live.clone();
        live.with(|l| {
            let s = l.session();
            let _ = s.close_doc(&old.sync.doc);
            if let Some(copies) = s.recovery() {
                copies.remove(&old.sync.doc);
            }
        });
        match live.open_doc(&rel) {
            Ok((_, _, _, mut sync)) => {
                if !unsaved {
                    sync.synced = text;
                }
                r.docs.insert(
                    to.to_path_buf(),
                    Doc {
                        // Met below; a busy session is met by the next look.
                        follow: Follow::new(u64::MAX),
                        sync,
                        confirm: false,
                    },
                );
                self.remote_sync(to, cx);
            }
            Err(e) => {
                // The store cannot hold it: the editor saves the file itself, so nothing typed
                // is lost.
                r.on_disk.insert(to.to_path_buf());
                editor.update(cx, |e, _| e.set_remote_document(false));
                self.status = Some(format!("{rel}: {}", rpc_text(&e)));
            }
        }
    }

    /// Whether `path` opens as a document of the window's backend (`SPEC-0317` v15 detail 3):
    /// every file of a remote project, and a file of a `local://` folder; a file outside it (a
    /// scratch file) opens as on a local window.
    ///
    /// A file of a `local://` folder is a document of the store only when the store can hold it
    /// as it is: writable UTF-8 text without a byte order mark, for which no other encoding was
    /// chosen; any other file of the folder opens from disk as in a local window, and so does one
    /// a file property action took out of the store (`SPEC-0317` v16.2 detail 14). A file keeps
    /// the way it was opened while it is open.
    pub(super) fn store_document(&self, path: &Path) -> bool {
        let Some(r) = &self.remote_project else {
            return false;
        };
        if self.files_elsewhere() {
            return true;
        }
        if !path.starts_with(&r.stand_in) || r.on_disk.contains(path) {
            return false;
        }
        if r.docs.contains_key(path) {
            return true;
        }
        let from_disk = self.editors.contains_key(path) || !self.tabs_under(path).is_empty();
        !from_disk && store_holds(path)
    }

    /// Takes the open document `path` of a `local://` folder out of the store before a file
    /// property action changes the file (`SPEC-0317` v16.2 detail 14): its tabs close and it
    /// opens again from disk, as in a local window. Refused, with the reason, while it has
    /// unsaved changes. Nothing to do for a file that is not a document of the store.
    pub(super) fn store_to_disk(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if self.files_elsewhere() || self.remote_doc_name(path).is_none() {
            return Ok(());
        }
        if self.remote_unsaved(path) {
            return Err(t!(
                "remote-save-first",
                name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ));
        }
        if let Some(r) = self.remote_project.as_mut() {
            r.on_disk.insert(path.to_path_buf());
        }
        let active = self.active_path().as_deref() == Some(path);
        self.close_tabs_under(path, window, cx);
        // The document leaves the store now, not at the next poll: the editor opened from disk
        // below must not be kept in step with it.
        self.release_doc(path);
        self.open(path, window, cx);
        if !active {
            window.focus(&self.tree_focus, cx);
        }
        Ok(())
    }

    /// Closes the document `path` in the session now, with whatever is unsaved in it; nothing in a
    /// local window.
    pub(super) fn release_doc(&mut self, path: &Path) {
        if let Some(r) = self.remote_project.as_mut()
            && let Some(d) = r.docs.remove(path)
        {
            r.states.remove(&d.sync.doc);
            let live = r.live.clone();
            std::thread::spawn(move || {
                let _ = live.with(|l| l.session().close_doc(&d.sync.doc));
            });
        }
    }

    /// Takes the documents `paths` out of the window, so nothing meets them any more.
    fn take_docs(&mut self, paths: &[PathBuf]) -> Option<(LiveProject, Vec<String>)> {
        let r = self.remote_project.as_mut()?;
        let docs: Vec<String> = paths
            .iter()
            .filter_map(|p| r.docs.remove(p))
            .map(|d| d.sync.doc)
            .collect();
        for doc in &docs {
            r.states.remove(doc);
        }
        (!docs.is_empty()).then(|| (r.live.clone(), docs))
    }

    /// Closes the documents `paths`, whose tabs closed with Don't Save, and removes their recovery
    /// copies (`SPEC-0317` v30 detail 37); nothing in a local window.
    pub(super) fn remote_drop_docs(&mut self, paths: &[PathBuf]) {
        if let Some((live, docs)) = self.take_docs(paths) {
            std::thread::spawn(move || {
                live.with(|l| {
                    for doc in &docs {
                        let _ = l.session().close_doc(doc);
                    }
                });
                live.discard_docs(&docs);
            });
        }
    }

    /// Removes the recovery copies of the documents `asked`, which the person chose not to save
    /// when this window closes (`SPEC-0317` v30 detail 37); waits at most 2 s for the session. A
    /// copy that is not gone by then is offered again.
    pub(super) fn remote_discard_asked(&mut self, asked: &[PathBuf]) {
        let Some((live, docs)) = self.take_docs(asked) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            live.discard_docs(&docs);
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(Duration::from_secs(2));
    }

    /// The remote project of this window, if it is one (host label and folder on the host).
    pub fn remote_project(&self) -> Option<(String, String)> {
        self.remote_project
            .as_ref()
            .map(|r| (r.live.host(), r.live.folder()))
    }

    /// The live project of this window (self-test, agents).
    pub fn remote_live(&self) -> Option<LiveProject> {
        self.remote_project.as_ref().map(|r| r.live.clone())
    }

    /// The window title of a remote project: folder name and host (behaviour 6).
    pub fn remote_title(&self) -> Option<String> {
        self.remote_project.as_ref().map(|r| title_of(&r.live))
    }

    /// The connection widget's text and tooltip, as the status bar shows them (behaviour 6).
    pub fn remote_widget_text(&self) -> Option<(String, String)> {
        let r = self.remote_project.as_ref()?;
        let host = r.live.host();
        let state = r.live.state();
        let pending: usize = r.states.values().map(|s| s.pending).sum();
        let waiting = r.states.values().any(|s| s.save_requested);
        let mut text = widget_text(&state, &host);
        let mut tip = widget_tip(&state, &host, pending);
        if let Some(why) = &r.room.removed {
            text = t!("remote-widget-removed", host = &host);
            tip = why.clone();
        }
        if waiting {
            text.push_str(&format!(" · {}", t!("remote-widget-pending")));
            tip.push_str(&format!("\n{}", t!("remote-tip-pending")));
        }
        Some((text, tip))
    }

    /// The files of this window that are documents of the backend.
    pub(super) fn remote_doc_paths(&self) -> Vec<PathBuf> {
        let docs = self.remote_project.as_ref().map(|r| r.docs.keys());
        docs.into_iter().flatten().cloned().collect()
    }

    /// What the project tree shows beside the project name (self-test, `SPEC-0317` v6 detail 11).
    pub fn tree_root_label(&self) -> String {
        crate::chrome::root_label(
            &self.root,
            std::env::var_os("HOME").map(PathBuf::from).as_deref(),
            self.remote_folders().as_ref(),
        )
    }

    /// Marks 0-based `line` of `path` as a stop of the debugged program (self-test).
    pub fn selftest_show_execution_point(
        &mut self,
        path: &Path,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_execution_point(path, line, window, cx);
    }

    /// The role the project tree shows for the folder at `path` (tests; `SPEC-0049` v2).
    pub fn tree_folder_info(
        &self,
        path: &Path,
    ) -> Option<ferris_idea_core::buildtools::FolderInfo> {
        self.tree.role_of(path).cloned()
    }

    /// The project's source folders as the tree knows them (tests; `SPEC-0332` v2 behaviour 13a).
    pub fn tree_source_roots(&self) -> Vec<PathBuf> {
        self.tree.source_roots()
    }

    /// The names of the project tree's visible rows (self-test).
    pub fn tree_row_names(&self) -> Vec<String> {
        self.tree.rows().into_iter().map(|r| r.name).collect()
    }

    /// The local path in the window of `rel` (a path relative to the host folder).
    pub fn remote_local_path(&self, rel: &str) -> Option<PathBuf> {
        let r = self.remote_project.as_ref()?;
        Some(if rel == "." || rel.is_empty() {
            r.stand_in.clone()
        } else {
            r.stand_in.join(rel)
        })
    }

    /// The stand-in folder and the folder on the host it stands for: popups show the host's
    /// paths, never the stand-in's (`SPEC-0317` v5 window detail 10). `None` for a folder of this
    /// computer: its paths are shown as in a local window, with `~` (v27).
    pub(super) fn remote_folders(&self) -> Option<(PathBuf, String)> {
        let r = self.remote_project.as_ref()?;
        if !self.files_elsewhere() {
            return None;
        }
        Some((r.stand_in.clone(), r.live.folder()))
    }

    /// Whether the text of one of `paths` is still on its way.
    pub(super) fn remote_opening(&self, paths: &[PathBuf]) -> bool {
        self.remote_project
            .as_ref()
            .is_some_and(|r| paths.iter().any(|p| r.opening.contains(p)))
    }

    /// Whether the document at `path` is still on its way: a project served by a backend, this
    /// computer's too, opens its files in the background. The view is notified when it is there or
    /// could not be opened.
    pub fn document_opening(&self, path: &Path) -> bool {
        self.remote_opening(&[path.to_path_buf()])
    }

    /// Whether any document is still on its way.
    pub(super) fn remote_opens_any(&self) -> bool {
        self.remote_project
            .as_ref()
            .is_some_and(|r| !r.opening.is_empty())
    }

    pub(super) fn remote_rel(&self, path: &Path) -> Option<String> {
        let r = self.remote_project.as_ref()?;
        let rel = path.strip_prefix(&r.stand_in).ok()?;
        let s = rel.to_string_lossy().replace('\\', "/");
        Some(if s.is_empty() { ".".into() } else { s })
    }

    /// The session's name of the open remote document at `path` (`SPEC-0317` v14 detail 3).
    pub(super) fn remote_doc_name(&self, path: &Path) -> Option<String> {
        let r = self.remote_project.as_ref()?;
        r.docs.get(path).map(|d| d.sync.doc.clone())
    }

    /// Whether `path` is a remote document with unsaved changes or edits not acknowledged yet.
    pub(super) fn remote_unsaved(&self, path: &Path) -> bool {
        let Some(r) = &self.remote_project else {
            return false;
        };
        r.docs.get(path).is_some_and(|d| {
            r.states
                .get(&d.sync.doc)
                .is_some_and(|s| s.modified || s.pending > 0)
        })
    }

    /// Unsaved files of this window's remote project as `host:folder/file`, those on this computer
    /// by their path (quitting and closing name them, behaviour 11).
    pub fn remote_unsaved_names(&self, cx: &gpui::App) -> Vec<String> {
        let Some(r) = &self.remote_project else {
            return Vec::new();
        };
        let (host, folder) = (r.live.host(), r.live.folder());
        let mut out: Vec<String> = self
            .unsaved_docs(r, cx)
            .map(|(p, d)| {
                if self.files_elsewhere() {
                    format!("{host}:{}/{}", folder.trim_end_matches('/'), d.sync.doc)
                } else {
                    ferris_idea_core::verbatim::shown(p)
                }
            })
            .collect();
        out.sort();
        out
    }

    /// The documents of `r` with unsaved changes.
    fn unsaved_docs<'a>(
        &'a self,
        r: &'a RemoteWindow,
        cx: &'a gpui::App,
    ) -> impl Iterator<Item = (&'a PathBuf, &'a Doc)> {
        r.docs.iter().filter(move |(p, d)| {
            self.editors
                .get(*p)
                .is_some_and(|e| e.read(cx).is_modified())
                || r.states
                    .get(&d.sync.doc)
                    .is_some_and(|s| s.modified || s.pending > 0)
        })
    }

    /// The files [`Self::remote_unsaved_names`] names: what an answer to its question is about.
    pub(super) fn remote_unsaved_paths(&self, cx: &gpui::App) -> Vec<PathBuf> {
        self.remote_project
            .as_ref()
            .map(|r| self.unsaved_docs(r, cx).map(|(p, _)| p.clone()).collect())
            .unwrap_or_default()
    }

    /// Remote Development… (`Remote.OpenProject`, the project popup; `SPEC-0317` v3 behaviour 1):
    /// the Remote Host window chooses a host and a folder and lists the recent remote projects.
    pub fn open_remote_development(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let recent = state_dir(cx)
            .map(|b| ferris_idea_remote::load_recent_remote(&recent_file(&b)))
            .unwrap_or_default();
        let view = self.ensure_remote(window, cx);
        view.update(cx, |v, cx| v.set_project_mode(true, recent, cx));
        self.show_remote = true;
        window.focus(&view.read(cx).field_focus(cx), cx);
        cx.notify();
    }

    /// Opens `folder` of `host` as a remote project (behaviours 2–5): connect, find or bring the
    /// backend, start it, open the session — then a project window of its own.
    pub fn remote_open_project(&mut self, host: String, folder: String, cx: &mut Context<Self>) {
        self.remote_open_project_then(host, folder, |_, _| {}, cx);
    }

    /// As [`Self::remote_open_project`], then `done` with the project's state or the reason.
    pub fn remote_open_project_then(
        &mut self,
        host: String,
        folder: String,
        done: impl FnOnce(Result<Value, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        if !ferris_idea_remote::bootstrap::absolute_folder(&folder) {
            done(
                Err("the folder must be an absolute path on the host".into()), // not-shown: an MCP answer; crate_words words it in the form
                cx,
            );
            return;
        }
        let spec = match ferris_idea_remote::HostSpec::parse(&host) {
            Ok(s) => s,
            Err(e) => {
                done(Err(e.to_string()), cx);
                return;
            }
        };
        // A folder on this computer is known by its canonical form (`SPEC-0317` v12 detail 2).
        let folder = match &spec {
            ferris_idea_remote::HostSpec::Local => {
                match ferris_idea_remote::local::local_folder(&folder) {
                    Ok(f) => f.display().to_string(),
                    Err(e) => {
                        done(Err(e.to_string()), cx);
                        return;
                    }
                }
            }
            _ => folder,
        };
        // A first pairing runs before anything opens; the code goes no further than this.
        let code = ferris_idea_remote::HostSpec::pairing_code(&host);
        if let (ferris_idea_remote::HostSpec::Paired { address }, Some(code)) = (&spec, code) {
            let (address, label) = (address.clone(), spec.label());
            self.remote_pair_then(
                address,
                code,
                move |this, paired, cx| match paired {
                    Ok(_) => this.remote_open_project_then(label, folder, done, cx),
                    Err(e) => done(Err(e), cx),
                },
                cx,
            );
            return;
        }
        let host = spec.label();
        if let Some(shown) = open_already(&spec, &folder, &self.remote_extra, cx) {
            done(shown, cx);
            return;
        }
        let Some(base) = state_dir(cx) else {
            done(Err("no settings folder for remote projects".into()), cx); // not-shown: an MCP answer; crate_words words it in the form
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.remote_opening = Some(stop.clone());
        if let Some(v) = &self.remote_view {
            let text = t!("remote-opening-project", folder = &folder, host = &host);
            v.update(cx, |v, cx| v.show_busy(text, cx));
        }
        let weak = cx.entity().downgrade();
        let shown_folder = folder.clone();
        start_remote_open(
            spec,
            folder,
            base,
            self.remote_extra.clone(),
            self.remote_backend_dir.clone(),
            stop,
            move |result, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.remote_opening = None;
                    let view = this.remote_view.clone();
                    match &result {
                        Ok(_) => {
                            if let Some(v) = &view {
                                v.update(cx, |v, cx| v.clear_busy(cx));
                            }
                            this.status = Some(t!(
                                "remote-opened-project",
                                folder = &shown_folder,
                                host = &host
                            ));
                        }
                        // Escape already said so (behaviour 3).
                        Err(e) if e == STOPPED => {}
                        Err(e) => {
                            if let Some(v) = &view {
                                let shown = e.clone();
                                v.update(cx, |v, cx| v.show_error(shown, cx));
                            }
                        }
                    }
                    cx.notify();
                });
                done(result, cx);
            },
            cx,
        );
    }

    /// Pairs with the listener at `address` (`SPEC-0321` behaviour 17): the handshake in the
    /// background, then the six digits in a dialog. Only a click pins the host's key; declining
    /// or closing the dialog stores nothing on either side.
    pub fn remote_pair_then(
        &mut self,
        address: String,
        code: String,
        done: impl FnOnce(&mut Self, Result<String, String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if let Some(v) = &self.remote_view {
            let text = t!("remote-pairing", address = &address);
            v.update(cx, |v, cx| v.show_busy(text, cx));
        }
        let target = address.clone();
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_remote::paired::begin_pairing(&target, &code) });
        cx.spawn(async move |this, cx| {
            let pending = match task.await {
                Ok(p) => p,
                Err(e) => {
                    let _ = this.update(cx, |this, cx| {
                        if let Some(v) = &this.remote_view {
                            let text = e.to_string();
                            v.update(cx, |v, cx| v.show_error(text, cx));
                        }
                        done(this, Err(e.to_string()), cx);
                    });
                    return;
                }
            };
            let digits = pending.digits().to_owned();
            let fingerprint = pending.host_fingerprint();
            let answer = cx.update(|cx| {
                let target = cx
                    .active_window()
                    .or_else(|| cx.windows().into_iter().next())?;
                target
                    .update(cx, |_, window, cx| {
                        window.activate_window();
                        window.prompt(
                            gpui::PromptLevel::Warning,
                            protected!("remote-asks-pair", address = &address).as_str(),
                            Some(&crate::language::asked(format!(
                                "{}\n\n{}",
                                protected!("remote-asks-digits", digits = &digits),
                                protected!("remote-asks-key", fingerprint = &fingerprint)
                            ))),
                            &pairing_buttons(),
                            cx,
                        )
                    })
                    .ok()
            });
            let confirmed = match answer {
                Some(prompt) => matches!(prompt.await, Ok(0)),
                None => false,
            };
            let outcome = if confirmed {
                cx.background_executor()
                    .spawn(async move {
                        ferris_idea_remote::paired::finish_pairing(pending)
                            .map_err(|e| e.to_string())
                    })
                    .await
            } else {
                pending.decline();
                Err(protected!("remote-asks-declined").into())
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.remote_view {
                    match &outcome {
                        Ok(_) => v.update(cx, |v, cx| v.clear_busy(cx)),
                        Err(e) => {
                            let text = e.clone();
                            v.update(cx, |v, cx| v.show_error(text, cx));
                        }
                    }
                }
                done(this, outcome, cx);
            });
        })
        .detach();
    }

    /// Escape while a remote project opens (behaviour 3).
    pub fn remote_cancel_open(&mut self, cx: &mut Context<Self>) {
        if let Some(stop) = self.remote_opening.take() {
            stop.store(true, Ordering::SeqCst);
            if let Some(v) = &self.remote_view {
                v.update(cx, |v, cx| v.show_error(t!("remote-opening-stopped"), cx));
            }
        }
        cx.notify();
    }

    /// Opens the remote document at `path` (behaviour 8) in the background, then its editor.
    pub(super) fn remote_open_doc(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(rel), Some(r)) = (self.remote_rel(path), &self.remote_project) else {
            return;
        };
        if let Some(d) = r.docs.get(path)
            && let Some(e) = self.editors.get(path).cloned()
        {
            let _ = d;
            window.focus(&e.read(cx).focus(), cx);
            return;
        }
        let live = r.live.clone();
        let host = live.host();
        if let Some(r) = self.remote_project.as_mut() {
            r.opening.insert(path.to_path_buf());
        }
        let opening = t!("remote-opening-file", file = &rel, host = &host);
        self.status = Some(opening.clone());
        let task = cx
            .background_executor()
            .spawn(async move { live.open_doc(&rel).map_err(|e| (rel, e)) });
        let handle = window.window_handle();
        let local = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            let opened = task.await;
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if let Some(r) = this.remote_project.as_mut() {
                        r.opening.remove(&local);
                    }
                    match opened {
                        Ok((_, text, _, sync)) => {
                            if let Some(r) = this.remote_project.as_mut() {
                                r.docs.insert(
                                    local.clone(),
                                    Doc {
                                        follow: Follow::new(0),
                                        sync,
                                        confirm: false,
                                    },
                                );
                            }
                            // A line said since the open began (a file operation whose
                            // tab follows, `SPEC-0317` v16 detail 12) stays.
                            let said = this.status.clone().filter(|s| *s != opening);
                            this.open_with_text(&local, text, window, cx);
                            if said.is_some() {
                                this.status = said;
                            }
                            // A search result opened it: go to its place now.
                            let place = this
                                .remote_project
                                .as_mut()
                                .and_then(|r| r.host.pending_place.remove(&local));
                            if let (Some(place), Some(e)) = (place, this.editors.get(&local)) {
                                e.update(cx, |e, cx| place.apply(e, cx));
                            }
                            let rev = this.editors.get(&local).map(|e| e.read(cx).revision());
                            if let (Some(r), Some(rev)) = (this.remote_project.as_mut(), rev)
                                && let Some(d) = r.docs.get_mut(&local)
                            {
                                d.follow = Follow::new(rev);
                            }
                        }
                        Err((rel, e)) => {
                            if let Some(r) = this.remote_project.as_mut() {
                                r.host.pending_place.remove(&local);
                            }
                            let why = t!(
                                "remote-open-failed",
                                file = &rel,
                                host = &host,
                                why = crate::crate_words::said(&rpc_text(&e))
                            );
                            this.set_answer(StatusAnswer::failure(why), cx);
                        }
                    }
                    this.arrange_restored(window, cx);
                    this.remote_offer_when_settled(window, cx);
                    cx.notify();
                });
            });
        })
        .detach();
    }

    /// Opens the remote document at `path` and puts the caret on 0-based `line` and `column` once
    /// it is there (a jump from ⌘B to another remote file).
    pub(super) fn remote_open_at(
        &mut self,
        path: &Path,
        line: usize,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remote_pend(
            path,
            super::remote_host::PendingPlace::GoTo(line, Some(column)),
        );
        self.remote_open_doc(path, window, cx);
    }

    /// Shows where the program stopped in `path` of this remote project (`SPEC-0322` v5 behaviour
    /// 14): at once in an open editor, else when the document has arrived. A place of another file
    /// that was still on its way is out of date. A frame outside the project opens nothing.
    pub(super) fn remote_show_execution_point(
        &mut self,
        path: &Path,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inside = self.remote_rel(path).is_some_and(|rel| rel != ".");
        let has_editor = self.editors.contains_key(path);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let waiting = forget_other_execution_points(&mut r.host.pending_place, path);
        match execution_point_step(inside, has_editor, waiting) {
            ExecutionStep::Nothing => {}
            ExecutionStep::MarkNow => {
                self.open(path, window, cx);
                if let Some(editor) = self.editors.get(path) {
                    editor.update(cx, |e, cx| {
                        e.go_to_line(line, cx);
                        e.set_execution_line(Some(line), cx);
                    });
                }
            }
            ExecutionStep::MarkOnArrival => {
                self.remote_pend(path, super::remote_host::PendingPlace::Execution(line));
            }
            ExecutionStep::OpenThenMark => {
                self.remote_pend(path, super::remote_host::PendingPlace::Execution(line));
                self.remote_open_doc(path, window, cx);
            }
        }
    }

    /// The debug session ended: a document still on its way gets no execution point.
    pub(super) fn remote_forget_execution_point(&mut self) {
        if let Some(r) = self.remote_project.as_mut() {
            r.host
                .pending_place
                .retain(|_, p| !matches!(p, super::remote_host::PendingPlace::Execution(_)));
        }
    }

    /// The user typed into a remote document: its edit goes to the session at once.
    pub(super) fn remote_edited(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.remote_sync(path, cx);
    }

    /// Meets the editor of `path` with the session's replica (behaviour 9); never waits.
    pub(super) fn remote_sync(&mut self, path: &Path, cx: &mut Context<Self>) {
        let _ = self.remote_meet(path, false, cx);
    }

    /// As [`Self::remote_sync`]; with `agent` the replica's change is an agent's, which the
    /// editor takes as one undo step (`SPEC-0317` v14 detail 5), not as another client's text.
    /// Answers false when the session was busy, so that nothing met.
    pub(super) fn remote_meet(&mut self, path: &Path, agent: bool, cx: &mut Context<Self>) -> bool {
        self.remote_meet_by(path, agent, cx, |live, sync, text| {
            live.sync_doc(sync, text)
        })
    }

    /// As [`Self::remote_meet`], the texts met by `meet`.
    fn remote_meet_by(
        &mut self,
        path: &Path,
        agent: bool,
        cx: &mut Context<Self>,
        meet: impl FnOnce(&LiveProject, &mut DocSync, &str) -> Result<Synced, RpcError>,
    ) -> bool {
        let Some(editor) = self.editors.get(path).cloned() else {
            return true;
        };
        let Some(r) = self.remote_project.as_mut() else {
            return true;
        };
        let Some(d) = r.docs.get_mut(path) else {
            return true;
        };
        let text = editor.read(cx).state.buffer.text();
        let outcome = meet(&r.live, &mut d.sync, &text);
        match &outcome {
            Ok(Synced::Apply(ops)) => {
                let ranges: Vec<(std::ops::Range<usize>, String)> = ops
                    .iter()
                    .map(|o| (o.at..o.at + o.delete, o.insert.clone()))
                    .collect();
                if agent {
                    let mut text: Vec<char> = editor.read(cx).state.buffer.text().chars().collect();
                    for (range, insert) in ranges.iter().rev() {
                        let end = range.end.min(text.len());
                        text.splice(range.start.min(end)..end, insert.chars());
                    }
                    let new: String = text.into_iter().collect();
                    editor.update(cx, |e, cx| e.apply_reformat(&new, cx));
                } else {
                    editor.update(cx, |e, cx| e.merge_ranges(&ranges, cx));
                }
                if editor.read(cx).state.buffer.text() != d.sync.synced {
                    // The editor could not take the change (it refused an edit): it shows the
                    // session's text, which holds both sides.
                    let synced = d.sync.synced.clone();
                    editor.update(cx, |e, cx| {
                        let caret = e.caret();
                        e.set_text(&synced, cx);
                        e.select_range(caret..caret, cx);
                    });
                }
            }
            Ok(Synced::Same | Synced::Busy) => {}
            Err(e) => {
                let name = d.sync.doc.clone();
                self.status = Some(format!("{name}: {}", rpc_text(e)));
            }
        }
        let Some(r) = self.remote_project.as_mut() else {
            return true;
        };
        let Some(d) = r.docs.get_mut(path) else {
            return true;
        };
        let met = !matches!(outcome, Ok(Synced::Busy));
        let state = r.states.get(&d.sync.doc).copied();
        d.follow.met(
            &outcome,
            &mut d.sync,
            editor.read(cx).revision(),
            state.as_ref(),
        );
        // Saved on the host (by this window, after a resume, or by another client) and the editor
        // shows exactly that text: the tab is no longer marked.
        if !d.sync.modified
            && editor.read(cx).is_modified()
            && editor.read(cx).state.buffer.text() == d.sync.synced
        {
            editor.update(cx, |e, cx| e.mark_saved(cx));
            // The views in the other groups are saved with it.
            self.mirror(path, None, &[], cx);
        }
        met
    }

    /// One look of the window at its remote project: folder listings, file tree events, the
    /// documents' states, the editors' text and the connection widget.
    fn remote_tick(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        if r.live.state() == ConnState::Closed {
            // Closed by an agent (`remote_project_close`) or another way: the window goes.
            let k = key(&r.live.host(), &r.live.folder());
            let handle = cx
                .try_global::<RemoteWindows>()
                .and_then(|m| m.0.get(&k).copied());
            {
                let m = cx.default_global::<RemoteWindows>();
                m.0.remove(&k);
            }
            if let Some(h) = handle {
                close_window(h, cx);
            }
            return;
        }
        self.follow_host_agents(cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        // What the host's functions announced (SPEC-0318): diagnostics of the documents, Git moves.
        let events = r.live.take_host_events();
        if !events.is_empty() {
            self.remote_host_events(events, cx);
        }
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        // Folders the tree asked for (behaviour 7).
        for dir in r.listing.take_wanted() {
            if !r.listing_now.insert(dir.clone()) {
                r.listing_again.insert(dir);
                continue;
            }
            let rel = dir
                .strip_prefix(&r.stand_in)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            let rel = if rel.is_empty() { ".".to_owned() } else { rel };
            let live = r.live.clone();
            let task = cx
                .background_executor()
                .spawn(async move { live.list(&rel) });
            cx.spawn(async move |this, cx| {
                let listed = task.await;
                let _ = this.update(cx, |this, cx| {
                    let Some(r) = this.remote_project.as_mut() else {
                        return;
                    };
                    r.listing_now.remove(&dir);
                    match listed {
                        Ok(entries) => {
                            let entries = entries
                                .iter()
                                .filter_map(|e| {
                                    Some((e["kind"] == "dir", e["name"].as_str()?.to_owned()))
                                })
                                .collect();
                            r.listing.put(dir.clone(), entries);
                            if r.listing_again.remove(&dir) {
                                r.listing.forget(&dir);
                            }
                            this.tree = this.tree.reloaded();
                        }
                        // Disconnected: asked again once the connection is back.
                        Err(e) if e.code == ErrorCode::Unavailable => {}
                        Err(e) => {
                            let why = t!(
                                "remote-list-failed",
                                why = crate::crate_words::said(&e.message)
                            );
                            this.set_answer(StatusAnswer::failure(why), cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        // Files created, changed, renamed or deleted on the host (behaviour 7).
        if let Some((events, stale)) = r.live.take_tree_events() {
            let mut reload = stale;
            if stale && let Ok(mut d) = r.listing.dirs.lock() {
                d.clear();
            }
            for e in &events {
                for k in ["path", "from"] {
                    let Some(p) = e.get(k).and_then(Value::as_str) else {
                        continue;
                    };
                    let local = r.stand_in.join(p);
                    let parent = local.parent().unwrap_or(&r.stand_in).to_path_buf();
                    r.listing.forget(&parent);
                    r.listing.forget(&local);
                    reload = true;
                }
            }
            if reload {
                self.tree = self.tree.reloaded();
                cx.notify();
            }
        }
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        for (from, to) in r.live.take_doc_renames() {
            self.remote_doc_moved(&from, &to, cx);
        }
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        if let Some(states) = r.live.doc_states() {
            let refused = states
                .iter()
                .find(|(id, s)| s.refused && !r.states.get(*id).is_some_and(|old| old.refused));
            if let Some((doc, _)) = refused {
                self.status = Some(t!("remote-edits-refused", file = doc));
            }
            r.states = states;
        }
        // Documents whose editor was closed are closed in the session too.
        let gone: Vec<PathBuf> = r
            .docs
            .keys()
            .filter(|p| !self.editors.contains_key(*p))
            .cloned()
            .collect();
        for p in gone {
            if let Some(d) = r.docs.remove(&p) {
                let live = r.live.clone();
                let unsaved = r
                    .states
                    .get(&d.sync.doc)
                    .is_some_and(|s| s.modified || s.pending > 0);
                if !unsaved {
                    std::thread::spawn(move || {
                        let _ = live.with(|l| l.session().close_doc(&d.sync.doc));
                    });
                }
            }
        }
        let due: Vec<PathBuf> = r
            .docs
            .iter()
            .filter(|(p, d)| {
                let rev = self.editors.get(*p).map(|e| e.read(cx).revision());
                let state = r.states.get(&d.sync.doc);
                d.follow.due(&d.sync, rev, state)
            })
            .map(|(p, _)| p.clone())
            .collect();
        for p in due {
            self.remote_sync(&p, cx);
        }
        self.remote_host_tick(cx);
        self.room_tick(cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let generation = r.live.generation();
        if generation != r.shown_generation {
            r.shown_generation = generation;
            // Reconnected: folders not listed during the break are asked for again.
            if matches!(r.live.state(), ConnState::Connected { .. }) {
                // The tree follows the host's files (behaviour 7): subscribed when the window
                // opens and again after a new backend (a resumed session keeps it; the call is
                // idempotent).
                let live = r.live.clone();
                cx.background_executor()
                    .spawn(async move {
                        let _ = live.call("fs.watch", json!({ "exclude": [] }));
                    })
                    .detach();
                self.tree = self.tree.reloaded();
                // A new backend may serve another set.
                self.remote_load_workspaces(cx);
            }
            cx.notify();
        }
    }

    /// The ids of the workspaces of the backend's set this window may open, its own included;
    /// empty when the backend serves no set (tests; `SPEC-0317` v18 detail 18).
    pub fn remote_workspace_ids(&self) -> Vec<String> {
        self.remote_project
            .as_ref()
            .map(|r| r.workspaces.iter().map(|w| w.id.clone()).collect())
            .unwrap_or_default()
    }

    /// Asks the host which workspaces this session may open (`workspace.list`, `SPEC-0364` v2
    /// behaviour 24): when the window opens, after a new backend and on `workspace.changed`. The
    /// window only shows the set; it changes only through the host's control socket (behaviour 23).
    fn remote_load_workspaces(&mut self, cx: &mut Context<Self>) {
        let Some(r) = &self.remote_project else {
            return;
        };
        let live = r.live.clone();
        let task = cx
            .background_executor()
            .spawn(async move { live.workspaces() });
        cx.spawn(async move |this, cx| {
            // Not reachable now: the next new backend or change asks again.
            let Ok(listed) = task.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let Some(r) = this.remote_project.as_mut() else {
                    return;
                };
                r.workspaces = listed.unwrap_or_default();
                // Agents read the same list through `remote_projects` (read only).
                r.live.set_window_part("workspaces", json!(r.workspaces));
                cx.notify();
            });
        })
        .detach();
    }

    /// The session's document of the file `path`.
    pub(super) fn remote_doc(&self, path: &Path) -> Option<(LiveProject, String)> {
        let r = self.remote_project.as_ref()?;
        Some((r.live.clone(), r.docs.get(path)?.sync.doc.clone()))
    }

    /// The documents whose text on the host is not the one theirs is based on.
    pub(super) fn remote_changed_files(&self) -> Vec<PathBuf> {
        let Some(r) = &self.remote_project else {
            return Vec::new();
        };
        let changed =
            |d: &Doc| d.confirm || r.states.get(&d.sync.doc).is_some_and(|s| s.disk_changed);
        let docs = r.docs.iter().filter(|(_, d)| changed(d));
        docs.map(|(p, _)| p.clone()).collect()
    }

    /// ⌘S on a remote document (behaviour 10): saved on the host; a host file that changed since
    /// asks (v32 detail 39); while disconnected the save waits and says so.
    pub(super) fn remote_save(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.save_on_host(path, false, None, window, cx);
    }

    /// Saves over the text with the hash `over` the user was asked about.
    pub(super) fn remote_save_over(
        &mut self,
        path: &Path,
        over: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_on_host(path, true, over, window, cx);
    }

    fn save_on_host(
        &mut self,
        path: &Path,
        overwrite: bool,
        over: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remote_sync(path, cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let host = r.live.host();
        let Some(d) = r.docs.get_mut(path) else {
            // Never a silent success: the text is only in the editor, whose tab stays modified.
            self.status = Some(t!(
                "remote-save-not-open",
                file = path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy(),
                host = host
            ));
            cx.notify();
            return;
        };
        let id = d.sync.doc.clone();
        let changed = r.states.get(&id).is_some_and(|s| s.disk_changed) || d.confirm;
        if changed && !overwrite {
            self.ask_about_changes(vec![path.to_path_buf()], window, cx);
            return;
        }
        let live = r.live.clone();
        self.status = Some(t!("remote-saving", file = &id, host = &host));
        let task = cx.background_executor().spawn({
            let id = id.clone();
            async move {
                let saved = live.save_over(&id, overwrite, over.as_deref());
                saved.map(|_| live.take_history_gap())
            }
        });
        let asked = path.to_path_buf();
        let editor = self.editors.get(path).map(gpui::Entity::entity_id);
        cx.spawn_in(window, async move |this, cx| {
            let saved = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let on_host = saved.is_ok();
                // Whether the file still differs is known at once, not with the next look.
                if let Some(r) = this.remote_project.as_mut()
                    && let Some(states) = r.live.doc_states()
                {
                    r.states = states;
                }
                let plain = matches!(saved, Ok(None));
                // The file may have moved meanwhile, and its editor with it.
                let now = |(_, e): &(&PathBuf, &Entity<_>)| Some(e.entity_id()) == editor;
                let local = this.editors.iter().find(now);
                let local = local.map_or(asked, |(p, _)| p.clone());
                let doc = this
                    .remote_project
                    .as_mut()
                    .and_then(|r| r.docs.get_mut(&local));
                let said = match saved {
                    Ok(gap) => {
                        if let Some(d) = doc {
                            d.confirm = false;
                        }
                        match gap {
                            Some(gap) => StatusAnswer::failure(t!("remote-no-history", why = gap)),
                            None => StatusAnswer::outcome(t!("remote-saved")),
                        }
                    }
                    Err(e) if e.code == ErrorCode::Conflict => {
                        this.status = None;
                        this.remote_sync(&local, cx);
                        return this.ask_about_changes(vec![local], window, cx);
                    }
                    Err(e) if e.code == ErrorCode::Unavailable => {
                        StatusAnswer::failure(crate::crate_words::said(&e.message))
                    }
                    Err(e) => StatusAnswer::failure(t!(
                        "remote-save-failed",
                        file = &id,
                        host = &host,
                        why = crate::crate_words::said(&e.message)
                    )),
                };
                this.set_answer(said.clone(), cx);
                this.remote_sync(&local, cx);
                if !plain {
                    // Why the save or its history entry failed stays in the status bar.
                    this.set_answer(said, cx);
                }
                if on_host {
                    this.remote_saved_for_hot_swap(&local, cx);
                    // The file is written now: what a save starts where the files are here
                    // (`SPEC-0317` v25 detail 26).
                    if !this.files_elsewhere() {
                        this.saved_here(&local, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A Java source saved on the host is built for the running Debug session's hot swap, as a
    /// local save is (`SPEC-0091` v27 behaviour 37, `SPEC-0322`): only once the host has it, so
    /// that the build there sees the saved text. Its errors hold back the reload (v13).
    fn remote_saved_for_hot_swap(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(view) = self.debug_view.clone() else {
            return;
        };
        let editor = self.editors.get(path).map(gpui::Entity::downgrade);
        view.update(cx, |v, cx| {
            if let Some(e) = editor {
                v.watch_errors_of(path.to_path_buf(), e);
            }
            v.sources_saved(vec![path.to_path_buf()], cx);
        });
    }

    /// Saves the document `path` now, waiting for the host (quitting, closing its tab with Save): the
    /// text its editor shows, or none of it (`SPEC-0317` v31 detail 38). A busy session is tried
    /// again until `until`. Returns whether nothing of it is unsaved; `None` for a file without a
    /// document.
    pub(super) fn remote_save_now(
        &mut self,
        path: &Path,
        until: Instant,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let r = self.remote_project.as_ref()?;
        let d = r.docs.get(path)?;
        let (live, doc, confirm) = (r.live.clone(), d.sync.doc.clone(), d.confirm);
        // The states are the last poll's: what was typed since shows only in the editor.
        let editor = self.editors.get(path);
        let unsaved = editor.is_some_and(|e| e.read(cx).is_modified())
            || r.states
                .get(&doc)
                .is_none_or(|s| s.modified || s.pending > 0);
        if unsaved && confirm {
            // Only an answer to the question writes over it (v32 detail 39).
            return Some(false);
        }
        if unsaved {
            if editor.is_some() {
                // The editor is marked saved there, only when the saved text is the one it shows.
                self.remote_meet_by(path, false, cx, |live, sync, text| {
                    live.save_editor(sync, text, false, until)
                });
            } else {
                let _ = live.save(&doc, false);
            }
            // Why it was not saved is in the states: a busy session is asked again, as for the save.
            let mut states = live.doc_states();
            while states.is_none() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(2));
                states = live.doc_states();
            }
            let r = self.remote_project.as_mut()?;
            if let Some(states) = states {
                r.states = states;
            } else if let Some(d) = r.docs.get(path).filter(|d| !d.sync.modified)
                && let Some(s) = r.states.get_mut(&d.sync.doc)
            {
                // Busy again: this much is known of the document just saved.
                (s.modified, s.pending) = (false, 0);
            }
        }
        Some(!self.doc_modified(path, cx))
    }

    /// Saves every remote document now, waiting for the host (quitting with Save All), and the
    /// files the window holds without one. Documents that stay unsaved are named by
    /// [`Self::remote_unsaved_names`], the other files are returned.
    pub(super) fn remote_save_all_now(&mut self, cx: &mut Context<Self>) -> Vec<PathBuf> {
        let paths: Vec<PathBuf> = self
            .remote_project
            .as_ref()
            .map(|r| r.docs.keys().cloned().collect())
            .unwrap_or_default();
        let until = Instant::now() + BUSY;
        for p in paths {
            self.remote_save_now(&p, until, cx);
        }
        for path in self.unsaved_without_doc(cx) {
            let editor = self.editors.get(&path).cloned();
            if let Some(editor) = editor.or_else(|| self.twins(&path).into_iter().next()) {
                editor.update(cx, |e, cx| e.save_quietly(cx));
            }
        }
        self.unsaved_without_doc(cx)
    }

    /// The unsaved files closing this window would lose: the documents of its backend, and the
    /// files it holds without one (a scratch file, a file in another encoding), which save
    /// themselves.
    fn unsaved_at_close(&self, cx: &App) -> Vec<String> {
        let mut names = self.remote_unsaved_names(cx);
        names.extend(
            self.unsaved_without_doc(cx)
                .iter()
                .map(|p| ferris_idea_core::verbatim::shown(p)),
        );
        names
    }

    /// The files with unsaved changes this window holds without a document of its backend.
    fn unsaved_without_doc(&self, cx: &App) -> Vec<PathBuf> {
        let Some(r) = &self.remote_project else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> = self
            .editors
            .iter()
            .chain(self.groups.iter().flat_map(|g| g.editors.iter()))
            .filter(|(p, e)| !r.docs.contains_key(*p) && e.read(cx).is_modified())
            .map(|(p, _)| p.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// What this window's editors hold unsaved: the files on this computer, wherever they lie, by
    /// the key of the registry of open documents, and the names of those on another computer
    /// (`SPEC-0094` v12 behaviour 7).
    pub(super) fn unsaved_held(&self, cx: &App) -> (Vec<PathBuf>, Vec<String>) {
        let mut here = self.unsaved_without_doc(cx);
        let mut elsewhere = Vec::new();
        if self.files_elsewhere() {
            elsewhere = self.remote_unsaved_names(cx);
        } else {
            here.extend(self.remote_unsaved_paths(cx));
        }
        let here = here
            .iter()
            .map(|p| ferris_idea_editor::documents::DocumentRegistry::key(p))
            .collect();
        (here, elsewhere)
    }

    /// Closing a remote project's window (behaviour 11): asks about unsaved files in a question
    /// drawn in the window (`SPEC-0281` v2 behaviour 6), then ends the session. Returns whether the
    /// window may close now.
    fn remote_should_close(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        let unsaved = self.unsaved_at_close(cx);
        let ending = self.agents_ending_on_host();
        // On this computer it is Close Project, which asks about what runs and about agents.
        let work = if self.files_elsewhere() {
            Vec::new()
        } else {
            self.work_of_the_window(cx)
        };
        let here = !self.files_elsewhere() && !self.agents_at_work().is_empty();
        if unsaved.is_empty() && (here || !work.is_empty()) {
            return !self.close_projects(crate::close_model::CloseScope::This, cx);
        }
        if unsaved.is_empty() && !ending.is_empty() {
            let question = crate::close_model::host_agents_question(&ending);
            self.drawn_question = Some((question, super::DrawnFor::RemoteAgents));
            cx.notify();
            return false;
        }
        if unsaved.is_empty() {
            self.remote_bye();
            self.local_window_closes(cx);
            return true;
        }
        let question = if self.files_elsewhere() {
            let q = crate::dialogs::DrawnQuestion::remote_close(&unsaved);
            crate::close_model::naming_what_ends(q, &ending)
        } else {
            let q = crate::dialogs::DrawnQuestion::local_close(&unsaved);
            crate::close_model::naming_what_ends(q, &work)
        };
        let asked = self.remote_unsaved_paths(cx);
        self.drawn_question = Some((question, super::DrawnFor::RemoteClose(asked)));
        cx.notify();
        false
    }

    /// An answer to the question of [`Self::remote_should_close`]: 0 Save All, 1 Don't Save, else
    /// Cancel. `asked` are the documents the question named.
    pub(super) fn answer_remote_close(
        &mut self,
        answer: usize,
        asked: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            0 => {
                self.remote_save_all_now(cx);
                if self.unsaved_at_close(cx).is_empty() {
                    if !self.asks_about_agents_here(&[], cx) {
                        self.close_remote_now(window, cx);
                    }
                } else {
                    let left = self.unsaved_at_close(cx).join(", ");
                    let why = if self.files_elsewhere() {
                        t!("remote-unsaved-host", files = left)
                    } else {
                        t!("remote-unsaved", files = left)
                    };
                    self.set_answer(StatusAnswer::failure(why), cx);
                }
            }
            1 => {
                if self.asks_about_agents_here(asked, cx) {
                    return;
                }
                self.remote_discard_asked(asked);
                self.close_remote_now(window, cx);
            }
            _ => {}
        }
    }

    /// Closes this window after every question is answered.
    pub(super) fn close_remote_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remote_bye();
        self.local_window_closes(cx);
        close_window(window.window_handle(), cx);
    }

    /// The last step before a `local://` window closes in whose folder agents work: they are kept or
    /// stopped as in every window of this computer (`SPEC-0393` behaviour 5), and that closes it.
    /// False when none works here.
    fn asks_about_agents_here(&mut self, not_saved: &[PathBuf], cx: &mut Context<Self>) -> bool {
        if self.files_elsewhere() || self.agents_at_work().is_empty() {
            return false;
        }
        self.ask_about_agents(vec![self.root.clone()], not_saved.to_vec(), cx);
        true
    }

    /// A `local://` window that closes is no longer an open project of this computer: it moves to
    /// the front of the recent projects and agents no longer reach it (`SPEC-0317` v17 detail
    /// 17).
    fn local_window_closes(&self, cx: &mut App) {
        if self.remote_project.is_some() && !self.files_elsewhere() {
            crate::project_windows::unregister_window(
                &self.root,
                // None is at work here: that was asked before (`SPEC-0393` behaviour 6).
                ferris_idea_core::agent_keeper::AtClose::KeepWaiting,
                cx,
            );
        }
    }

    /// Ends the session (`session.bye`), waiting at most 2 s for the host.
    fn remote_bye(&mut self) {
        let Some(r) = &self.remote_project else {
            return;
        };
        if r.live.state() == ConnState::Closed {
            return;
        }
        let live = r.live.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(live.close(ferris_idea_remote::Unsaved::Discard));
        });
        let _ = rx.recv_timeout(Duration::from_secs(2));
    }

    /// The connection widget of the status bar (behaviour 6): host, state, and a menu.
    pub(super) fn remote_widget(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let r = self.remote_project.as_ref()?;
        let (text, tip) = self.remote_widget_text()?;
        let p = Palette::current();
        let dot = match r.live.state() {
            ConnState::Connected { .. } => p.success_text,
            ConnState::Reconnecting { .. } => p.accent,
            ConnState::Disconnected { .. } | ConnState::Closed => p.error_text,
        };
        let dot = if r.room.removed.is_some() {
            p.error_text
        } else {
            dot
        };
        Some(
            div()
                .id("remote-connection-widget")
                .tip_text(
                    "remote-connection-widget",
                    ferris_idea_ui::tooltip::Tip::plain(tip),
                )
                .map(status_widget)
                .on_click(cx.listener(|this, _, window, cx| this.remote_widget_menu(window, cx)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(7.)).rounded_full().bg(c(dot)))
                        .child(text),
                )
                .into_any_element(),
        )
    }

    /// The widget's menu: Reconnect, Disconnect, Show Connection Log, Backend Info (never the
    /// resume token).
    pub fn remote_widget_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &self.remote_project else {
            return;
        };
        let host = r.live.host();
        let items = vec![
            t!("remote-menu-reconnect"),
            t!("remote-menu-disconnect"),
            t!("remote-menu-log"),
            t!("remote-menu-backend"),
            t!("remote-menu-ports"),
        ];
        self.show_jvm_popup(
            host.clone(),
            items,
            window,
            cx,
            move |this, i, window, cx| {
                this.remote_widget_action(i, window, cx);
            },
        );
    }

    /// Item `i` of the widget's menu.
    pub fn remote_widget_action(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &self.remote_project else {
            return;
        };
        let live = r.live.clone();
        let set = workspace_lines(&r.workspaces);
        let host = live.host();
        match i {
            0 => {
                live.reconnect_now();
                self.status = Some(t!("remote-reconnecting-to", host = host));
            }
            1 => {
                std::thread::spawn(move || live.disconnect());
                self.status = Some(t!("remote-disconnected", host = host));
            }
            2 => {
                let mut lines = live.log();
                if lines.is_empty() {
                    lines.push(t!("remote-log-empty"));
                }
                let lines = lines.split_off(lines.len().saturating_sub(40));
                self.show_jvm_popup(
                    t!("remote-log-title", host = host),
                    lines,
                    window,
                    cx,
                    |_, _, _, _| {},
                );
            }
            3 => {
                let mut info = live.backend_info();
                info.extend(set);
                self.show_jvm_popup(
                    t!("remote-backend-title", host = host),
                    info,
                    window,
                    cx,
                    |_, _, _, _| {},
                );
            }
            4 => {
                // Opened after the menu's own event is handled.
                cx.defer_in(window, |this, window, cx| {
                    this.remote_show_ports(window, cx)
                });
            }
            _ => {}
        }
        cx.notify();
    }

    /// Offers the kept copies once, when the remembered tabs and every file on its way are there: a
    /// file that arrives takes the focus, so it would take the keys from the offer (`SPEC-0317` v30
    /// detail 36).
    pub(super) fn remote_offer_when_settled(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editors_restored || self.restoring.is_some() || self.remote_opens_any() {
            return;
        }
        if let Some(r) = self.remote_project.as_mut()
            && std::mem::take(&mut r.offer_due)
        {
            self.remote_offer_recovery(window, cx);
        }
    }

    /// Offers the recovery copies a crashed window left for this project (behaviour 13).
    fn remote_offer_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &self.remote_project else {
            return;
        };
        let copies = r.live.recovery_copies();
        if copies.is_empty() {
            return;
        }
        let n = copies.len();
        let files = copies
            .iter()
            .map(|c| c.path.clone())
            .collect::<Vec<_>>()
            .join(", ");
        let title = String::from(protected!("remote-asks-copies", n = n, files = files));
        let items = vec![
            protected!("remote-asks-restore", n = n).into(),
            protected!("remote-asks-discard").into(),
            protected!("remote-asks-later").into(),
        ];
        self.show_jvm_popup(title, items, window, cx, move |this, i, window, cx| {
            this.remote_recovery_choice(i, copies.clone(), window, cx);
        });
    }

    /// The answer to the recovery question: 0 restores, 1 discards, else nothing.
    pub fn remote_recovery_choice(
        &mut self,
        choice: usize,
        copies: Vec<RecoveryCopy>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(r) = &self.remote_project else {
            return;
        };
        let live = r.live.clone();
        match choice {
            0 => {
                let task = cx.background_executor().spawn({
                    let live = live.clone();
                    async move { live.restore(&copies) }
                });
                let handle = window.window_handle();
                cx.spawn(async move |this, cx| {
                    let restored = task.await;
                    let _ = cx.update_window(handle, |_, window, cx| {
                        let _ = this.update(cx, |this, cx| {
                            let mut notes = Vec::new();
                            for (doc, outcome) in &restored {
                                let Some(local) = this.remote_local_path(doc) else {
                                    continue;
                                };
                                match outcome {
                                    Restored::Failed(why) => notes.push(format!("{doc}: {why}")),
                                    Restored::HostChanged => {
                                        notes.push(t!("remote-restore-changed", file = doc));
                                        this.remote_open_doc_confirming(&local, window, cx);
                                    }
                                    Restored::Followed | Restored::Unchanged => {
                                        this.remote_open_doc(&local, window, cx);
                                    }
                                }
                            }
                            this.status = Some(if notes.is_empty() {
                                t!("remote-restored", n = restored.len())
                            } else {
                                t!("remote-restored-notes", notes = notes.join("; "))
                            });
                            cx.notify();
                        });
                    });
                })
                .detach();
            }
            1 => {
                live.discard_copies(&copies);
                self.status = Some(protected!("remote-asks-discarded").into());
            }
            _ => {}
        }
        cx.notify();
    }

    fn remote_open_doc_confirming(
        &mut self,
        local: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remote_open_doc(local, window, cx);
        // The document opens in the background; the flag waits for it.
        let path = local.to_path_buf();
        cx.spawn(async move |this, cx| {
            for _ in 0..200 {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let set = this
                    .update(cx, |this, _| {
                        this.remote_project
                            .as_mut()
                            .and_then(|r| r.docs.get_mut(&path))
                            .map(|d| d.confirm = true)
                            .is_some()
                    })
                    .unwrap_or(true);
                if set {
                    break;
                }
            }
        })
        .detach();
    }

    /// New file or folder `name` in `dir` on the host (the tree's New, behaviour 7).
    pub(super) fn remote_project_create(
        &mut self,
        dir: &Path,
        name: &str,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(t!("remote-enter-name"));
        }
        let rel_dir = self
            .remote_rel(dir)
            .ok_or_else(|| t!("remote-not-in-project"))?;
        let rel = if rel_dir == "." {
            name.to_owned()
        } else {
            format!("{rel_dir}/{name}")
        };
        let r = self
            .remote_project
            .as_ref()
            .ok_or_else(|| t!("remote-no-project"))?;
        r.live
            .try_call(
                "fs.create",
                json!({"path": rel, "kind": if folder { "dir" } else { "file" }}),
            )
            .map_err(|e| rpc_text(&e))?;
        r.listing.forget(dir);
        self.tree = self.tree.reloaded();
        let local = self
            .remote_local_path(&rel)
            .ok_or_else(|| t!("remote-not-in-project"))?;
        if !folder {
            self.remote_open_doc(&local, window, cx);
        }
        self.status = Some(t!("remote-created", file = &rel, host = r_host(self)));
        Ok(())
    }

    /// Renames `path` to `name` on the host (the tree's Rename).
    pub(super) fn remote_project_rename(
        &mut self,
        path: &Path,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.contains('/') {
            return Err(t!("remote-enter-new-name"));
        }
        let from = self
            .remote_rel(path)
            .ok_or_else(|| t!("remote-not-in-project"))?;
        if from == "." {
            return Err(t!("remote-root-rename"));
        }
        let to = match from.rsplit_once('/') {
            Some((parent, _)) => format!("{parent}/{name}"),
            None => name.to_owned(),
        };
        let r = self
            .remote_project
            .as_ref()
            .ok_or_else(|| t!("remote-no-project"))?;
        r.live
            .try_call("fs.rename", json!({"from": from, "to": to}))
            .map_err(|e| rpc_text(&e))?;
        if let Some(parent) = path.parent() {
            r.listing.forget(parent);
        }
        self.tree = self.tree.reloaded();
        self.status = Some(t!(
            "remote-renamed",
            from = &from,
            to = &to,
            host = r_host(self)
        ));
        cx.notify();
        Ok(())
    }

    /// What Delete would remove on the host (no count of what a folder holds: the host is not
    /// walked for the question).
    pub(super) fn remote_delete_plans(&self, paths: &[PathBuf]) -> Vec<DeletePlan> {
        let Some(r) = &self.remote_project else {
            return Vec::new();
        };
        paths
            .iter()
            .filter(|p| **p != r.stand_in)
            .map(|p| {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let dir = p
                    .parent()
                    .and_then(|parent| {
                        r.listing
                            .dirs
                            .lock()
                            .ok()?
                            .get(parent)?
                            .iter()
                            .find(|(_, n)| *n == name)
                            .map(|(d, _)| *d)
                    })
                    .unwrap_or(false);
                DeletePlan {
                    path: p.clone(),
                    dir,
                    files: usize::from(!dir),
                    dirs: 0,
                }
            })
            .collect()
    }

    /// Deletes `plan` on the host (the tree's Delete).
    pub(super) fn remote_project_delete(&mut self, plan: &DeletePlan) -> Result<PathBuf, String> {
        let rel = self
            .remote_rel(&plan.path)
            .ok_or_else(|| t!("remote-not-in-project"))?;
        let r = self
            .remote_project
            .as_ref()
            .ok_or_else(|| t!("remote-no-project"))?;
        r.live
            .try_call("fs.delete", json!({"path": rel, "recursive": plan.dir}))
            .map_err(|e| rpc_text(&e))?;
        if let Some(parent) = plan.path.parent() {
            r.listing.forget(parent);
        }
        Ok(plan.path.clone())
    }

    /// Opens a remote project for an agent in the front window (`remote_project_open`,
    /// behaviour 20); `done` gets the project's state or the reason.
    pub fn pair_remote_host_in_front(
        address: String,
        code: String,
        done: impl FnOnce(Result<String, String>, &mut App) + 'static,
        cx: &mut App,
    ) {
        let Some(bench) = crate::project_windows::workbenches(cx).into_iter().next() else {
            // not-shown: the answer of an MCP tool
            done(Err("no project window is open".into()), cx);
            return;
        };
        bench.update(cx, |b, cx| {
            b.remote_pair_then(address, code, move |_, r, cx| done(r, cx), cx)
        });
    }

    /// Opens `folder` of `host` as a remote project in the window in front (agents).
    pub fn open_remote_project_in_front(
        host: String,
        folder: String,
        done: impl FnOnce(Result<Value, String>, &mut App) + 'static,
        cx: &mut App,
    ) {
        let Some(bench) = crate::project_windows::workbenches(cx).into_iter().next() else {
            // not-shown: the answer of an MCP tool
            done(Err("no project window is open".into()), cx);
            return;
        };
        bench.update(cx, |b, cx| {
            b.remote_open_project_then(host, folder, done, cx)
        });
    }
}

/// What [`start_remote_open`] answers when Escape stopped the opening (behaviour 3).
pub const STOPPED: &str = "stopped";

/// The window of `folder` on `spec` when that remote project is open already: it comes to the
/// front, and the answer is the project's state (behaviour 1). `None` when it is not open.
pub fn open_already(
    spec: &ferris_idea_remote::HostSpec,
    folder: &str,
    extra: &[String],
    cx: &mut App,
) -> Option<Result<Value, String>> {
    let host = spec.label();
    let found_as = match spec {
        ferris_idea_remote::HostSpec::Ssh(_) => {
            ferris_idea_remote::SshTarget::parse(&host, extra).host
        }
        _ => host,
    };
    let open = ferris_idea_remote::live::find(&found_as, folder)?;
    Some(open_live_window(open.clone(), cx).map(|_| open.describe()))
}

/// Opens `folder` of `spec` as a remote project (behaviours 3–5) in the background — connect,
/// find or bring the backend, start it, open the session — then in a project window of its own,
/// and remembers it among the recent remote projects in `base`. The one path of Remote
/// Development… in a project window and of the Welcome window's SSH section (`SPEC-0355` v3
/// behaviour 12c). Set `stop` meanwhile and whatever was started on the host ends; `done` then
/// gets [`STOPPED`]. `done` gets the project's state, or the reason it did not open.
#[allow(clippy::too_many_arguments)]
pub fn start_remote_open(
    spec: ferris_idea_remote::HostSpec,
    folder: String,
    base: PathBuf,
    extra: Vec<String>,
    backend_dir: String,
    stop: Arc<AtomicBool>,
    done: impl FnOnce(Result<Value, String>, &mut App) + 'static,
    cx: &mut App,
) {
    let host = spec.label();
    let opts = ferris_idea_remote::ServeOptions {
        backend_dir,
        ..ferris_idea_remote::ServeOptions::default()
    };
    let recovery = recovery_dir(&base);
    let wanted = folder.clone();
    let task = cx
        .background_executor()
        .spawn(async move { open_link(spec, &wanted, opts, recovery, &extra) });
    cx.spawn(async move |cx| {
        let opened = task.await;
        cx.update(|cx| {
            let result = match opened {
                Ok(p) if stop.load(Ordering::SeqCst) => {
                    // Whatever was started on the host ends (behaviour 3).
                    std::thread::spawn(move || {
                        let mut p = p;
                        let _ = p.close(ferris_idea_remote::Unsaved::Discard);
                    });
                    Err(STOPPED.to_owned())
                }
                Ok(p) => {
                    let _ =
                        ferris_idea_remote::remember_remote(&recent_file(&base), &host, &folder);
                    let live = LiveProject::start(p, Timing::default());
                    open_live_window(live.clone(), cx)
                        .map(|_| live.describe())
                        // not-shown: the answer of an MCP tool
                        .map_err(|e| format!("Cannot open the window: {e}"))
                }
                Err(e) => Err(e.to_string()),
            };
            done(result, cx);
        });
    })
    .detach();
}

/// Connects a project over the route of `spec` (`SPEC-0321`); runs in the background.
pub(super) fn open_link(
    spec: ferris_idea_remote::HostSpec,
    folder: &str,
    opts: ferris_idea_remote::ServeOptions,
    recovery: PathBuf,
    extra: &[String],
) -> Result<Box<dyn ferris_idea_remote::ProjectLink>, ferris_idea_remote::RemoteError> {
    // This computer: a backend in this process, nothing listens (`SPEC-0317` v12); its documents
    // are in the registry the window's agents read (v14 detail 2).
    if spec == ferris_idea_remote::HostSpec::Local {
        let base = recovery.parent().map(Path::to_path_buf).unwrap_or_default();
        return Ok(Box::new(ferris_idea_remote::LocalProject::open_in(
            folder,
            &base.join("local"),
            Some(recovery),
            None,
            ferris_idea_session::DocumentRegistry::global().clone(),
        )?));
    }
    if let ferris_idea_remote::HostSpec::Paired { address } = &spec {
        return Ok(Box::new(ferris_idea_remote::PairedProject::open(
            address,
            folder,
            Some(recovery),
        )?));
    }
    let binary = std::env::current_exe()
        .map_err(|e| ferris_idea_remote::RemoteError::Failed(e.to_string()))?;
    let route = ferris_idea_remote::HostRoute::for_spec(&spec, extra)?;
    Ok(Box::new(ferris_idea_remote::RemoteProject::open_route(
        route,
        folder,
        &binary,
        opts,
        Some(recovery),
    )?))
}

/// How long a host question waits for the window's own edits of the document to be acknowledged
/// (SPEC-0318 behaviour 4); typing never waits for it.
const SETTLE: Duration = Duration::from_secs(2);

/// How long a host question waits for its answer (the first start of a server included).
const HOST_LIMIT: Duration = Duration::from_secs(60);

/// A question about a remote document to the host's language servers (SPEC-0318 behaviours 10
/// and 11), asked on the backend's text at the revision the window's edits reached.
#[derive(Clone)]
pub(crate) struct RemoteAsk {
    live: LiveProject,
    doc: String,
    stand_in: PathBuf,
}

impl RemoteAsk {
    /// `method` with `params` plus the document and its settled revision; a revision that moved
    /// on meanwhile is asked once more.
    fn ask(&self, method: &str, mut params: Value) -> Result<Value, String> {
        let mut again = true;
        loop {
            let revision = self
                .live
                .settled_revision(&self.doc, SETTLE)
                .ok_or_else(|| {
                    t!(
                        "remote-doc-not-open",
                        file = &self.doc,
                        host = self.live.host()
                    )
                })?;
            params["doc"] = json!(self.doc);
            params["revision"] = json!(revision);
            match self.live.host_call(method, params.clone(), HOST_LIMIT) {
                Err(e) if e.code == ErrorCode::StaleRevision && again => again = false,
                Err(e) => return Err(rpc_text(&e)),
                Ok(v) => return Ok(v),
            }
        }
    }

    /// Signature help at a position (`lsp.signature`, SPEC-0080 on the host).
    pub(crate) fn signature(
        &self,
        line: usize,
        character: usize,
    ) -> Result<Option<ferris_idea_languages::insight::SignatureHelp>, String> {
        let v = self.ask(
            "lsp.signature",
            json!({ "line": line, "character": character }),
        )?;
        Ok(serde_json::from_value(v["signature"].clone()).unwrap_or(None))
    }

    /// Semantic tokens of the document (`lsp.semantic`, SPEC-0290 on the host); the colour-scheme
    /// keys are computed here from the token types (v2 detail 9).
    pub(crate) fn semantic(
        &self,
    ) -> Result<Vec<ferris_idea_languages::semantic::SemanticToken>, String> {
        let v = self.ask("lsp.semantic", json!({}))?;
        let family = ferris_idea_ui::theme::KeyFamily::of_path(&self.doc);
        Ok(v["tokens"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| {
                let token_type = t["type"].as_str()?.to_owned();
                let modifiers: Vec<String> = t["modifiers"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|m| m.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                let refs: Vec<&str> = modifiers.iter().map(String::as_str).collect();
                let key = ferris_idea_ui::theme::semantic_key_in(&token_type, &refs, family);
                Some(ferris_idea_languages::semantic::SemanticToken {
                    line: t["line"].as_u64()?,
                    start: t["start"].as_u64()?,
                    end: t["end"].as_u64()?,
                    token_type,
                    modifiers,
                    key,
                })
            })
            .collect())
    }

    /// Ferris IDEA's inspections of the document on the host (`lsp.inspect`, behaviour 9): id, level,
    /// message, start and end.
    pub(crate) fn inspect(&self) -> Result<Vec<crate::editor_view::HostFinding>, String> {
        let v = self.ask("lsp.inspect", json!({}))?;
        let n = |i: &Value, k: &str| i[k].as_u64().unwrap_or(0) as usize;
        Ok(v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| {
                (
                    i["id"].as_str().unwrap_or_default().to_owned(),
                    i["level"].as_str().unwrap_or_default().to_owned(),
                    i["message"].as_str().unwrap_or_default().to_owned(),
                    (n(i, "start_line"), n(i, "start_character")),
                    (n(i, "end_line"), n(i, "end_character")),
                )
            })
            .collect())
    }

    /// The host server's code actions for `range` (`lsp.code_actions`, SPEC-0076).
    pub(crate) fn code_actions(
        &self,
        range: &ferris_idea_languages::insight::Range,
    ) -> Result<Vec<ferris_idea_languages::actions::CodeAction>, String> {
        let v = self.ask("lsp.code_actions", json!({ "range": range }))?;
        Ok(serde_json::from_value(v["actions"].clone()).unwrap_or_default())
    }

    /// Plans (`apply: false`) or applies the action titled `title` on the host
    /// (`lsp.apply_action`, behaviour 12): the files it changes, and with `apply` the changed ones.
    pub(crate) fn apply_action(
        &self,
        range: &ferris_idea_languages::insight::Range,
        title: &str,
        apply: bool,
    ) -> Result<Value, String> {
        self.ask(
            "lsp.apply_action",
            json!({ "range": range, "title": title, "apply": apply }),
        )
    }

    /// Renames the symbol at a position on the host (`lsp.rename` with `apply: true`, behaviour
    /// 12): old and new name, the planned and the changed files.
    pub(crate) fn rename(
        &self,
        line: usize,
        character: usize,
        new_name: &str,
    ) -> Result<Value, String> {
        self.ask(
            "lsp.rename",
            json!({ "line": line, "character": character, "new_name": new_name, "apply": true }),
        )
    }

    /// The window's path of a relative path from the host; paths that leave the project are
    /// refused (SEC-14).
    fn local(&self, doc: &str) -> Option<PathBuf> {
        ferris_idea_session::paths::check_relative(doc)
            .ok()
            .filter(|d| d != ".")
            .map(|d| self.stand_in.join(d))
    }

    /// Completion items at a position (SPEC-0072 on the host).
    pub(crate) fn complete(
        &self,
        line: usize,
        character: usize,
        limit: usize,
    ) -> Option<Vec<ferris_idea_languages::insight::CompletionItem>> {
        let v = self
            .ask(
                "lsp.complete",
                json!({ "line": line, "character": character, "limit": limit }),
            )
            .ok()?;
        serde_json::from_value(v["items"].clone()).ok()
    }

    /// The usages of the symbol at a position in the document (`lsp.highlights`, SPEC-0295 on
    /// the host).
    pub(crate) fn highlights(
        &self,
        line: usize,
        character: usize,
    ) -> Result<ferris_idea_languages::occurrences::Highlights, String> {
        use ferris_idea_languages::occurrences::Highlights;
        let v = self.ask(
            "lsp.highlights",
            json!({ "line": line, "character": character }),
        )?;
        let program = || v["program"].as_str().unwrap_or_default().to_owned();
        Ok(match v["state"].as_str() {
            Some("not_offered") => Highlights::NotOffered(program()),
            Some("not_ready") => Highlights::NotReady(program()),
            Some("too_large") => Highlights::TooLarge,
            _ => Highlights::Found(serde_json::from_value(v["items"].clone()).unwrap_or_default()),
        })
    }

    /// Hover text at a position (SPEC-0077 on the host).
    pub(crate) fn hover(
        &self,
        line: usize,
        character: usize,
    ) -> Result<Option<ferris_idea_languages::insight::Hover>, String> {
        let v = self.ask("lsp.hover", json!({ "line": line, "character": character }))?;
        Ok(serde_json::from_value(v["hover"].clone()).unwrap_or(None))
    }

    /// Definition, type, implementations or references at a position; targets inside the
    /// project become remote documents of this window, others are names only.
    pub(crate) fn found(
        &self,
        line: usize,
        character: usize,
        kind: ferris_idea_languages::insight::LocationKind,
    ) -> Result<ferris_idea_languages::insight::Found, String> {
        use ferris_idea_languages::insight::{Found, Location, LocationKind};
        let kind = match kind {
            LocationKind::Definition => "definition",
            LocationKind::References => "references",
            LocationKind::TypeDefinition => "type_definition",
            LocationKind::Implementation => "implementation",
        };
        let v = self.ask(
            "lsp.locations",
            json!({ "line": line, "character": character, "kind": kind }),
        )?;
        let locations = v["locations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| {
                let path = self.local(l["doc"].as_str()?)?;
                let range = serde_json::from_value(l["range"].clone()).ok()?;
                Some(Location { path, range })
            })
            .collect();
        let outside = v["outside"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect();
        Ok(Found {
            locations,
            outside,
            outside_places: Vec::new(),
        })
    }
}

impl WorkbenchView {
    /// A host question about `path`, when it is a document of this window's remote project.
    pub(crate) fn remote_ask(&self, path: &Path) -> Option<RemoteAsk> {
        let r = self.remote_project.as_ref()?;
        let rel = path
            .strip_prefix(&r.stand_in)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/");
        (!rel.is_empty()).then(|| RemoteAsk {
            live: r.live.clone(),
            doc: rel,
            stand_in: r.stand_in.clone(),
        })
    }

    /// [`Self::remote_ask`] where the project's files are on another machine: a refactoring of a
    /// `local://` folder is planned and applied here, so that it is one undo group of the window
    /// (`SPEC-0317` v21 detail 22).
    pub(super) fn host_ask(&self, path: &Path) -> Option<RemoteAsk> {
        self.files_elsewhere()
            .then(|| self.remote_ask(path))
            .flatten()
    }

    /// Applies what the host announced: diagnostics to the editors of their documents (SPEC-0318
    /// behaviour 8), Git moves to the change markers (behaviour 16).
    fn remote_host_events(&mut self, events: Vec<(String, Value)>, cx: &mut Context<Self>) {
        let Some(stand_in) = self.remote_project.as_ref().map(|r| r.stand_in.clone()) else {
            return;
        };
        let mut git_moved = false;
        for (method, p) in events {
            match method.as_str() {
                "lsp.diagnostics" => {
                    let Some(doc) = p["doc"]
                        .as_str()
                        .and_then(|d| ferris_idea_session::paths::check_relative(d).ok())
                    else {
                        continue;
                    };
                    let path = stand_in.join(&doc);
                    let found: Vec<ferris_idea_languages::lsp::Diagnostic> =
                        serde_json::from_value(p["items"].clone()).unwrap_or_default();
                    if let Some(editor) = self.editors.get(&path) {
                        editor.update(cx, |e, cx| e.set_diagnostics(&found, cx));
                    }
                    for twin in self.twins(&path) {
                        twin.update(cx, |e, cx| e.set_diagnostics(&found, cx));
                    }
                }
                "git.changed" => {
                    git_moved = true;
                    if let Some(r) = self.remote_project.as_mut() {
                        r.host.branch = p["branch"].as_str().map(str::to_owned);
                    }
                }
                "port.detected" | "port.gone" => {
                    self.remote_port_event(&method, &p);
                    self.remote_refresh_services_ports(cx);
                }
                // Other people in the room (`SPEC-0323` v5 behaviour 30).
                "room.joined" | "room.presence" | "room.left" => {
                    self.room_event(&method, &p, cx);
                    // What they shared went with them.
                    if method == "room.left" {
                        self.room_term_load(cx);
                    }
                }
                // Someone changed the comments of a document (`SPEC-0323` v8 behaviour 58).
                "room.comments_changed" => self.room_comments_event(&p, cx),
                // A change of the room: an open Room History loads again (`SPEC-0323` v9
                // behaviour 62).
                "room.changed" => self.room_history_changed(),
                // Another member's run started or ended (`SPEC-0323` v13 behaviour 75).
                "room.run" => self.room_run_event(&p, cx),
                // A paired device started a run or terminal (`SPEC-0376` behaviour 9b).
                "run.device" | "term.device" => self.device_started(p.clone(), cx),
                // Another member shares a debug session, or stopped (`SPEC-0323` v21).
                "room.debug" => self.room_debug_event(&p, cx),
                // Another member shares a terminal, or stopped (`SPEC-0323` v29 behaviour 114).
                "room.term" => self.room_term_event(&p, cx),
                // The host's workspace set changed (`SPEC-0364` v2 behaviour 24).
                WORKSPACE_CHANGED => self.remote_load_workspaces(cx),
                _ => {}
            }
        }
        if git_moved {
            let open: Vec<PathBuf> = self.editors.keys().cloned().collect();
            self.remote_load_bases(open, cx);
            self.remote_git_moved(cx);
        }
        cx.notify();
    }

    /// The change markers of remote documents: their text at HEAD from the host (`git.base`).
    pub(super) fn remote_load_bases(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for path in paths {
            let Some(ask) = self.remote_ask(&path) else {
                continue;
            };
            let task = cx.background_executor().spawn(async move {
                ask.live
                    .host_call("git.base", json!({ "path": ask.doc }), HOST_LIMIT)
                    .ok()
                    .and_then(|v| v["text"].as_str().map(str::to_owned))
            });
            cx.spawn(async move |this, cx| {
                let base = task.await;
                let _ = this.update(cx, |this, cx| {
                    for editor in this.views_of(&path) {
                        editor.update(cx, |e, cx| e.set_base(base.clone(), cx));
                    }
                    // A new HEAD means new authors (SPEC-0292 v4 behaviour 7d).
                    this.request_code_authors(&path, cx);
                });
            })
            .detach();
        }
    }
}

/// The connection widget's text: host, round trip or what is wrong.
fn widget_text(state: &ConnState, host: &str) -> String {
    match state {
        ConnState::Connected {
            round_trip_ms: Some(ms),
            // not-shown: a name and a measured time
        } => format!("{host} · {ms} ms"),
        ConnState::Connected { .. } => host.to_owned(),
        ConnState::Reconnecting { attempt, .. } => {
            t!("remote-widget-reconnecting", host = host, n = *attempt)
        }
        ConnState::Disconnected { .. } => t!("remote-widget-disconnected", host = host),
        ConnState::Closed => t!("remote-widget-closed", host = host),
    }
}

/// The widget's tooltip: state, timing and the number of pending edits.
fn widget_tip(state: &ConnState, host: &str, pending: usize) -> String {
    let said = match state {
        ConnState::Connected {
            round_trip_ms: Some(ms),
        } => t!("remote-tip-round", host = host, ms = ms.to_string()),
        ConnState::Connected { .. } => t!("remote-tip-connected", host = host),
        ConnState::Reconnecting {
            attempt,
            next_in_s,
            left_s,
        } => t!(
            "remote-tip-reconnecting",
            host = host,
            n = *attempt,
            next = *next_in_s,
            left = format!("{}:{:02}", left_s / 60, left_s % 60)
        ),
        ConnState::Disconnected { reason } => {
            let why = crate::crate_words::said(reason);
            t!("remote-tip-disconnected", host = host, why = &why)
        }
        ConnState::Closed => t!("remote-tip-closed", host = host),
    };
    match pending {
        0 => said,
        n => format!("{said}\n{}", t!("remote-tip-edits", n = n)),
    }
}

/// The pairing question's buttons: Digits Match (the default, Return, answer 0) and Cancel
/// (Escape), which holds the keyboard focus, so a stray Space declines the pairing
/// (`SPEC-0281` v3 behaviour 8).
fn pairing_buttons() -> [gpui::PromptButton; 2] {
    [
        gpui::PromptButton::new(String::from(protected!("remote-asks-digits-match"))),
        gpui::PromptButton::cancel(String::from(protected!("remote-asks-cancel"))),
    ]
}

fn r_host(b: &WorkbenchView) -> String {
    b.remote_project
        .as_ref()
        .map(|r| r.live.host())
        .unwrap_or_default()
}

/// Whether the document store can hold the file at `path` as it is (`SPEC-0317` v16.2 detail
/// 14): a file not there yet, or writable UTF-8 text without a byte order mark for which no other
/// encoding was chosen. The store reads and writes UTF-8 only and does not look at the read-only
/// attribute.
fn store_holds(path: &Path) -> bool {
    use ferris_idea_core::file_properties as fp;
    let Ok(meta) = std::fs::metadata(path) else {
        return true;
    };
    if meta.permissions().readonly() || fp::is_read_only(path).unwrap_or(false) {
        return false;
    }
    if fp::chosen(path).is_some_and(|c| c != fp::Charset::Utf8) {
        return false;
    }
    match std::fs::read(path) {
        Ok(bytes) => fp::bom_of(&bytes).is_none() && std::str::from_utf8(&bytes).is_ok(),
        Err(_) => true,
    }
}

/// The Backend Info lines of the host's workspace set (`SPEC-0364` v2 behaviour 8): this session's
/// workspace and the others it may open, by id. Nothing for a backend without a set.
fn workspace_lines(list: &[Workspace]) -> Vec<String> {
    let mut lines: Vec<String> = list
        .iter()
        .filter(|w| w.current)
        .map(|w| t!("remote-workspace", name = &w.id))
        .collect();
    let others: Vec<&str> = list
        .iter()
        .filter(|w| !w.current)
        .map(|w| w.id.as_str())
        .collect();
    if !others.is_empty() {
        lines.push(t!("remote-workspaces", names = others.join(", ")));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0321 v16 AK-41: the stand-in of a folder elsewhere stays in its place on Windows.
    #[test]
    fn a_stand_in_never_leaves_its_place_on_windows() {
        for (folder, name) in [
            (r"C:\src\app", "app"),
            ("/srv/app", "app"),
            ("/srv/C:", "project"),
            ("/srv/a\\..\\b", "project"),
            ("/", "project"),
        ] {
            assert_eq!(stand_in_name(folder, true), name, "{folder}");
        }
        assert_eq!(stand_in_name("/srv/C:", false), "C:");
    }

    /// `SPEC-0364` v2 behaviours 8, 24: Backend Info names the session's workspace and the others
    /// the host lets it open; a backend without a set adds nothing.
    #[test]
    fn backend_info_names_the_workspaces_of_the_set() {
        let ws = |id: &str, current| Workspace {
            id: id.into(),
            name: id.into(),
            current,
        };
        assert!(workspace_lines(&[]).is_empty());
        assert_eq!(workspace_lines(&[ws("alpha", true)]), ["Workspace: alpha"]);
        assert_eq!(
            workspace_lines(&[ws("alpha", true), ws("beta", false), ws("beta-2", false)]),
            [
                "Workspace: alpha",
                "Other workspaces you may open: beta, beta-2"
            ]
        );
    }

    /// `SPEC-0281` v3 behaviour 8, AK-7: Return confirms the pairing (answer 0), the keyboard focus
    /// and so Space sit on Cancel.
    #[test]
    fn the_pairing_question_focuses_cancel() {
        let buttons = pairing_buttons();
        assert_eq!(buttons[0].label().as_ref(), "Digits Match");
        let focused = gpui::prompt_focused_answer(&buttons).unwrap();
        assert_eq!(buttons[focused].label().as_ref(), "Cancel");
        assert_ne!(focused, 0, "Space must not confirm the pairing");
    }

    #[test]
    fn a_stop_in_a_remote_file_marks_it_now_or_when_it_has_arrived() {
        use ExecutionStep::*;
        // No file is on this computer: whether the editor exists decides, never the local disk.
        assert_eq!(execution_point_step(true, true, false), MarkNow);
        assert_eq!(execution_point_step(true, false, false), OpenThenMark);
        // A step while the document is on its way moves the line and opens nothing again.
        assert_eq!(execution_point_step(true, false, true), MarkOnArrival);
        assert_eq!(execution_point_step(false, true, true), Nothing, "outside");
        assert_eq!(execution_point_step(false, false, false), Nothing);
    }

    #[test]
    fn a_new_stop_forgets_the_waiting_point_of_another_file_only() {
        use super::super::remote_host::PendingPlace::{Execution, GoTo};
        let (a, b, c) = (Path::new("/s/a"), Path::new("/s/b"), Path::new("/s/c"));
        let mut places = HashMap::new();
        places.insert(a.to_path_buf(), Execution(1));
        places.insert(c.to_path_buf(), GoTo(3, None));
        assert!(!forget_other_execution_points(&mut places, b));
        assert!(!places.contains_key(a), "out of date");
        assert!(
            places.contains_key(c),
            "a search result still goes to its place"
        );
        places.insert(a.to_path_buf(), Execution(2));
        assert!(
            forget_other_execution_points(&mut places, a),
            "already on its way"
        );
    }

    #[test]
    fn the_stand_in_folder_is_named_like_the_host_folder_and_keyed_by_host() {
        let base = Path::new("/state/remote");
        let a = stand_in(base, "build", "/srv/app/");
        let b = stand_in(base, "other", "/srv/app");
        assert_eq!(a.file_name().unwrap(), "app");
        assert_ne!(a, b);
        assert!(a.starts_with("/state/remote/projects"));
        assert_eq!(folder_name("/"), "/");
        assert_eq!(recovery_dir(base), Path::new("/state/remote/recovery"));
    }
}
