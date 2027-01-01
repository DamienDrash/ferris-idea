//! The window's MCP server over HTTP (`SPEC-0221`): started with the window when `mcp.http` is on,
//! serving every open project, stopped when the setting goes off or the app quits. The window asks
//! the user for rights its clients lack (`SPEC-0053` v4 behaviours 7–9), quits for `quit_ide`
//! (`SPEC-0261` v2), reports its tooltips for `ui_tooltips` (`SPEC-0294` behaviour 10), serves
//! the UI driver (`SPEC-0319`), the editor tabs of `editor_tabs` (`SPEC-0059` v9), the project
//! tree of `project_tree` (`SPEC-0275` v10), agents' edits of open files (`SPEC-0220` v2) and the
//! Change Sets tool window's calls (`SPEC-0340` v3).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ferris_idea_core::agent_keeper::AtClose;
use ferris_idea_mcp::http::HttpServer;
use ferris_idea_mcp::window::{
    DeclaredTooltip, PendingWork, PermissionAnswer, PermissionRequest, QuitMode, ShownTooltip,
    TooltipReport, Window,
};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::CurrentIdeSettings;
use gpui::{App, Global};
use tokio::sync::oneshot;

struct McpHttp {
    server: Option<HttpServer>,
    /// The settings folder: where the discovery file goes and the grant file is read and written
    /// (`SPEC-0053` behaviour 2) — the user's, or the self-test's and the window tests' own.
    discovery_dir: Option<PathBuf>,
    /// What the server's threads ask of the window.
    bridge: Arc<Bridge>,
}

impl Global for McpHttp {}

/// One thing the MCP server's threads ask of the window.
enum Request {
    Ask(PermissionRequest, oneshot::Sender<PermissionAnswer>),
    Pending(oneshot::Sender<PendingWork>),
    Quit(QuitMode, oneshot::Sender<Result<(), String>>),
    ClosePlan(
        PathBuf,
        String,
        oneshot::Sender<Result<ferris_idea_mcp::window::CloseReport, String>>,
    ),
    Close(Vec<String>, QuitMode, oneshot::Sender<Result<(), String>>),
    Tooltips(oneshot::Sender<TooltipReport>),
    ShowImport(PathBuf, oneshot::Sender<Result<String, String>>),
    TakeSavedTheme(oneshot::Sender<String>),
    PairRemote(String, String, oneshot::Sender<Result<String, String>>),
    Welcome(
        String,
        Option<PathBuf>,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    WelcomeSsh(
        String,
        String,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    OpenRemote(
        String,
        String,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    /// `room_join_link` (SPEC-0323 v7 behaviour 52); the link only in memory.
    JoinRoomLink(String, oneshot::Sender<Result<serde_json::Value, String>>),
    Ui(
        ferris_idea_mcp::window::UiCall,
        oneshot::Sender<ferris_idea_uidriver::Reply>,
    ),
    EditorTabs(
        PathBuf,
        serde_json::Value,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    ProjectTree(
        PathBuf,
        serde_json::Value,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    FileUndo(
        PathBuf,
        serde_json::Value,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    Selection(
        PathBuf,
        oneshot::Sender<Result<Option<ferris_idea_mcp::window::EditorSelection>, String>>,
    ),
    EditDocument(
        ferris_idea_editor::documents::DocumentEdit,
        oneshot::Sender<Result<ferris_idea_editor::documents::DocumentEdited, String>>,
    ),
    EditDocuments(ferris_idea_editor::documents::DocumentChange, EditsReply),
}

/// The answer to a change of several open files (`SPEC-0220` v3 behaviour 14).
type EditsReply =
    oneshot::Sender<Result<Vec<ferris_idea_editor::documents::DocumentEdited>, (PathBuf, String)>>;

/// The window as its MCP server sees it: requests wait in a queue the window serves on each turn
/// of its loop; a new request starts a turn at once (`SPEC-0319` v10 behaviour 55c).
#[derive(Default)]
struct Bridge {
    queue: Mutex<VecDeque<Request>>,
    /// Rung by each new request: the window's loop wakes without waiting for its timer, which
    /// macOS may stretch for a window in the background.
    doorbell: tokio::sync::Notify,
    /// When the window's loop last turned, as milliseconds since `started`.
    turned_ms: std::sync::atomic::AtomicU64,
    started: OnceLock<std::time::Instant>,
}

impl Bridge {
    fn push(&self, r: Request) {
        self.queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(r);
        self.doorbell.notify_one();
    }

    fn origin(&self) -> std::time::Instant {
        *self.started.get_or_init(std::time::Instant::now)
    }

    /// Notes a turn of the window's loop.
    fn turned(&self) {
        let ms = u64::try_from(self.origin().elapsed().as_millis()).unwrap_or(u64::MAX);
        self.turned_ms
            .store(ms, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Window for Bridge {
    fn ask(&self, request: PermissionRequest, reply: oneshot::Sender<PermissionAnswer>) {
        self.push(Request::Ask(request, reply));
    }

    fn pending_work(&self, reply: oneshot::Sender<PendingWork>) {
        self.push(Request::Pending(reply));
    }

    fn quit(&self, mode: QuitMode, reply: oneshot::Sender<Result<(), String>>) {
        self.push(Request::Quit(mode, reply));
    }

    fn tooltips(&self, reply: oneshot::Sender<TooltipReport>) {
        self.push(Request::Tooltips(reply));
    }

    fn close_plan(
        &self,
        workspace: PathBuf,
        scope: String,
        reply: oneshot::Sender<Result<ferris_idea_mcp::window::CloseReport, String>>,
    ) {
        self.push(Request::ClosePlan(workspace, scope, reply));
    }

    fn close_projects(
        &self,
        projects: Vec<String>,
        mode: QuitMode,
        reply: oneshot::Sender<Result<(), String>>,
    ) {
        self.push(Request::Close(projects, mode, reply));
    }

    fn show_import(&self, path: PathBuf, reply: oneshot::Sender<Result<String, String>>) {
        self.push(Request::ShowImport(path, reply));
    }

    fn take_saved_theme(&self, reply: oneshot::Sender<String>) {
        self.push(Request::TakeSavedTheme(reply));
    }

    fn open_remote_project(
        &self,
        host: String,
        folder: String,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::OpenRemote(host, folder, reply));
    }

    fn join_room_by_link(
        &self,
        link: String,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::JoinRoomLink(link, reply));
    }

    fn welcome_ssh(
        &self,
        host: String,
        folder: String,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::WelcomeSsh(host, folder, reply));
    }

    fn pair_remote_host(
        &self,
        address: String,
        code: String,
        reply: oneshot::Sender<Result<String, String>>,
    ) {
        self.push(Request::PairRemote(address, code, reply));
    }

    fn welcome(
        &self,
        action: String,
        path: Option<PathBuf>,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::Welcome(action, path, reply));
    }

    fn ui(
        &self,
        call: ferris_idea_mcp::window::UiCall,
        reply: oneshot::Sender<ferris_idea_uidriver::Reply>,
    ) {
        self.push(Request::Ui(call, reply));
    }

    fn since_served(&self) -> Option<std::time::Duration> {
        let at = self.turned_ms.load(std::sync::atomic::Ordering::Relaxed);
        let now = self.origin().elapsed();
        Some(now.saturating_sub(std::time::Duration::from_millis(at)))
    }

    fn editor_tabs(
        &self,
        workspace: PathBuf,
        request: serde_json::Value,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::EditorTabs(workspace, request, reply));
    }

    fn project_tree(
        &self,
        workspace: PathBuf,
        request: serde_json::Value,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::ProjectTree(workspace, request, reply));
    }

    fn file_operation_undo(
        &self,
        workspace: PathBuf,
        request: serde_json::Value,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    ) {
        self.push(Request::FileUndo(workspace, request, reply));
    }

    fn editor_selection(
        &self,
        workspace: PathBuf,
        reply: oneshot::Sender<Result<Option<ferris_idea_mcp::window::EditorSelection>, String>>,
    ) {
        self.push(Request::Selection(workspace, reply));
    }

    fn edit_document(
        &self,
        edit: ferris_idea_editor::documents::DocumentEdit,
        reply: oneshot::Sender<Result<ferris_idea_editor::documents::DocumentEdited, String>>,
    ) {
        self.push(Request::EditDocument(edit, reply));
    }

    fn edit_documents(
        &self,
        change: ferris_idea_editor::documents::DocumentChange,
        reply: EditsReply,
    ) {
        self.push(Request::EditDocuments(change, reply));
    }
}

/// The tooltip shown and the tooltips the controls declare, read on the window's thread
/// (`SPEC-0294` behaviour 10).
pub fn tooltip_report() -> TooltipReport {
    use ferris_idea_ui::tooltip;
    let keymap = ferris_idea_workbench::keymaps::current();
    TooltipReport {
        shown: tooltip::shown().map(|s| ShownTooltip {
            text: s.text,
            x: s.bounds.x,
            y: s.bounds.y,
            width: s.bounds.w,
            height: s.bounds.h,
            pointer: [s.pointer.0, s.pointer.1],
            window: [s.window.0, s.window.1],
        }),
        controls: tooltip::declared(&keymap, ferris_idea_workbench::tips::macos())
            .into_iter()
            .map(|(name, text)| DeclaredTooltip { name, text })
            .collect(),
    }
}

/// The window's MCP side for its paired devices (the `ui` family, `SPEC-0324` v10 behaviour 8b;
/// agent tools, `SPEC-0376` v1.3 behaviour 9a): set once by [`install`], with the folder of the
/// user's settings.
static DEVICE_WINDOW: OnceLock<(Arc<Bridge>, Option<PathBuf>)> = OnceLock::new();

/// The window's MCP server for its paired devices, as the window's own `local://` backends get it
/// after the host checked the device's grants:
/// - the `ui` family (`SPEC-0324` v10 behaviour 8b): the UI driver tool runs with the device's
///   grants only, never the grant file's, and nothing is asked in the window;
/// - agent tools (`mcp.*`, `capabilities.*`; `SPEC-0376` v1.3 behaviour 9a): the tool runs as the
///   device with the person's agent rights, writes go through the window's editors, and hybrid
///   mode holds them for review.
///
/// The window's own session has the window's MCP server and is refused here, except for listing
/// the capabilities, which changes nothing.
pub struct DeviceBridge;

impl DeviceBridge {
    fn window() -> Result<ferris_idea_mcp::device_window::DeviceWindow, String> {
        let Some((bridge, settings)) = DEVICE_WINDOW.get() else {
            return Err("unavailable: the window serves no MCP tools yet".into());
        };
        let window: Arc<dyn Window> = bridge.clone();
        Ok(ferris_idea_mcp::device_window::DeviceWindow {
            window,
            settings: settings.clone(),
        })
    }
}

impl ferris_idea_host::McpBridge for DeviceBridge {
    fn tools(&self, root: &Path) -> Result<serde_json::Value, String> {
        Self::window()?.tools(root)
    }

    fn call(
        &self,
        root: &Path,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        // `capabilities.list` lists for every caller; nothing else runs for the window itself.
        if tool != "capabilities" {
            return Err(
                "denied: only a paired device's call reaches the window's tools here".into(),
            );
        }
        Self::window()?.call_as(root, "ferris-idea-window", tool, arguments)
    }

    fn call_as(
        &self,
        root: &Path,
        caller: &str,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        Self::window()?.call_as(root, caller, tool, arguments)
    }

    fn answer_agent(
        &self,
        root: &Path,
        caller: &str,
        id: &str,
        request: u64,
        seen: &str,
        approve: bool,
    ) -> Result<serde_json::Value, String> {
        Self::window()?.answer_agent(root, caller, id, request, seen, approve)
    }

    fn capability(&self, name: &str) -> Option<serde_json::Value> {
        // Ids and aliases are `domain.verb`; tool names have no dot.
        if !name.contains('.') {
            return None;
        }
        let found = ferris_idea_mcp::capabilities::resolve(name)?;
        let c = found.capability;
        let mut v = serde_json::json!({
            "id": c.id,
            "tool": c.tool,
            "version": c.version.to_string(),
        });
        if let Some(notice) = found.deprecated() {
            v["deprecated"] = notice;
        }
        Some(v)
    }

    /// [`DeviceWindow::call_as`](ferris_idea_mcp::device_window::DeviceWindow::call_as) does.
    fn refuses_history(&self) -> bool {
        true
    }

    fn contract(&self, name: &str) -> Option<serde_json::Value> {
        ferris_idea_mcp::device_window::contract_of(name)
    }

    fn call_for_device(
        &self,
        root: &Path,
        caller: &str,
        grants: &[ferris_idea_session::Right],
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let Some((bridge, settings)) = DEVICE_WINDOW.get() else {
            return Err("unavailable: the window serves no UI driver yet".into());
        };
        let window: Arc<dyn Window> = bridge.clone();
        ferris_idea_mcp::ui_for_device(
            root,
            window,
            settings.as_ref().map(|d| d.join("settings.toml")),
            caller,
            &ferris_idea_host::agent_rights_of(grants),
            tool,
            arguments,
        )
    }
}

/// Starts serving when the setting allows it and follows the setting and new project windows.
pub fn install(discovery_dir: Option<PathBuf>, cx: &mut App) {
    let bridge = Arc::new(Bridge::default());
    let _ = DEVICE_WINDOW.set((bridge.clone(), discovery_dir.clone()));
    cx.set_global(McpHttp {
        server: None,
        discovery_dir,
        bridge: bridge.clone(),
    });
    cx.set_global(ferris_idea_workbench::project_windows::OnProjectOpened(
        std::rc::Rc::new(|root, cx| {
            // It shows the agents that went on without it; after a close that ended them none starts
            // there until now (SPEC-0393 behaviour 4, AK-2).
            ferris_idea_core::agent_keeper::window_opened(root);
            let state = cx.global::<McpHttp>();
            if let Some(server) = &state.server {
                add(server, &state.bridge, state.discovery_dir.as_deref(), root);
            }
        }),
    ));
    // A closed project window is no longer served (SPEC-0094 v3 behaviour 8).
    cx.set_global(ferris_idea_workbench::project_windows::OnProjectClosed(
        std::rc::Rc::new(|root, agents, cx| {
            // Its agents go on or end as the person answered, whoever else refers to their host
            // (SPEC-0393 AK-1, AK-2). First: the last holder of a host ends its agents at once.
            ferris_idea_core::agent_keeper::window_closed(root, agents);
            ferris_idea_mcp::device_window::release_agent_host(root);
            if let Some(server) = &cx.global::<McpHttp>().server
                && let Err(e) = server.remove_workspace(root)
            {
                eprintln!("warning: MCP over HTTP: {}: {e}", root.display());
            }
        }),
    ));
    cx.observe_global::<CurrentIdeSettings>(|cx| {
        // For the agents without a window; a window does it for its own (SPEC-0393 behaviour 20).
        let on = ferris_idea_workbench::appearance::ide_settings(cx)
            .ai
            .enabled;
        ferris_idea_core::agent_keeper::set_ai_features(on);
        sync(cx);
    })
    .detach();
    cx.on_app_quit(|cx| {
        let server = cx.global_mut::<McpHttp>().server.take();
        async move { drop(server) }
    })
    .detach();
    // The Change Sets tool window calls the change-set tools as the person, writing open files
    // through their editors over this bridge (SPEC-0340 v3 behaviours 39 and 40).
    let window: Arc<dyn Window> = bridge.clone();
    ferris_idea_workbench::set_change_set_source(Arc::new(move |call| {
        ferris_idea_mcp::change_sets_for_window(
            &call.root,
            Some(window.clone()),
            &call.tool,
            call.arguments.clone(),
        )
    }));
    serve_requests(bridge, cx);
    sync(cx);
}

/// Port and token of the running server (self-test).
pub fn running(cx: &App) -> Option<(u16, String)> {
    cx.try_global::<McpHttp>()?
        .server
        .as_ref()
        .map(|s| (s.port(), s.token().to_owned()))
}

/// Starts or stops the server to match the setting (behaviour 9).
fn sync(cx: &mut App) {
    let wanted = ferris_idea_workbench::appearance::ide_settings(cx).mcp.http;
    let running = cx.global::<McpHttp>().server.is_some();
    let mut problem = None;
    if wanted && !running {
        let dir = cx.global::<McpHttp>().discovery_dir.clone();
        match HttpServer::start(dir.as_deref()) {
            Ok(server) => {
                let bridge = cx.global::<McpHttp>().bridge.clone();
                for root in ferris_idea_workbench::project_windows::open_project_roots(cx) {
                    add(&server, &bridge, dir.as_deref(), &root);
                }
                cx.global_mut::<McpHttp>().server = Some(server);
            }
            Err(e) => {
                eprintln!("warning: the MCP server over HTTP could not start: {e}");
                problem = Some(e.to_string());
            }
        }
    } else if !wanted && running {
        // Dropping stops the listener and removes the discovery file.
        cx.global_mut::<McpHttp>().server = None;
    }
    // Settings says it in the row; told only when it is another one than before.
    use ferris_idea_workbench::settings_outside::McpHttpProblem;
    if problem != cx.try_global::<McpHttpProblem>().and_then(|p| p.0.clone()) {
        cx.set_global(McpHttpProblem(problem));
    }
}

/// Serves the project at `root` with the rights of the grant file in `settings`: in the app the
/// user's settings folder, so the file `IdeServer::new` reads.
fn add(server: &HttpServer, bridge: &Arc<Bridge>, settings: Option<&Path>, root: &Path) {
    match ferris_idea_core::Workspace::open(root) {
        Ok(ws) => {
            let window: Arc<dyn Window> = bridge.clone();
            let permissions = settings
                .map(|dir| {
                    ferris_idea_core::load_agent_permissions(
                        &dir.join(ferris_idea_core::GRANT_FILE),
                        root,
                    )
                })
                .unwrap_or_default();
            let mut ide = ferris_idea_mcp::IdeServer::with_permissions(ws, permissions)
                .with_window(window)
                .recording_sessions();
            // The user's switches (UI automation, SPEC-0319 behaviour 32) are read from the
            // same folder as the grants: the user's own, or the test's or self-test's.
            if let Some(dir) = settings {
                ide = ide.with_ide_settings_file(dir.join("settings.toml"));
            }
            ide.start_schedule_beat();
            if let Err(e) = server.add_workspace(ide) {
                eprintln!("warning: MCP over HTTP: {}: {e}", root.display());
            }
        }
        Err(e) => eprintln!("warning: MCP over HTTP: {}: {e}", root.display()),
    }
}

/// Serves the queue on the window's thread: questions one at a time, pending work, quitting.
fn serve_requests(bridge: Arc<Bridge>, cx: &mut App) {
    let asking = Arc::new(std::sync::atomic::AtomicBool::new(false));
    bridge.turned();
    cx.spawn(async move |cx| {
        loop {
            // A new request wakes the loop at once; the turn every 100 ms advances calls that
            // wait for frames (SPEC-0319 v10 behaviour 55c).
            let timer = cx
                .background_executor()
                .timer(std::time::Duration::from_millis(100));
            let rung = bridge.doorbell.notified();
            first_of(timer, rung).await;
            bridge.turned();
            loop {
                let next = {
                    let mut queue = bridge.queue.lock().unwrap_or_else(|e| e.into_inner());
                    let busy = asking.load(std::sync::atomic::Ordering::SeqCst);
                    next_request(&mut queue, busy)
                };
                let Some(request) = next else { break };
                let asking = asking.clone();
                cx.update(|cx| handle(request, asking, cx));
            }
            // UI driver calls of a window that draws no frames of its own (minimized, covered)
            // advance here (SPEC-0319 v7 behaviour 55a).
            cx.update(crate::ui_driver::pump_stalled);
        }
    })
    .detach();
}

/// Waits until the first of two futures is done.
async fn first_of<A: std::future::Future, B: std::future::Future>(a: A, b: B) {
    let mut a = std::pin::pin!(a);
    let mut b = std::pin::pin!(b);
    std::future::poll_fn(|cx| {
        if a.as_mut().poll(cx).is_ready() || b.as_mut().poll(cx).is_ready() {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;
}

/// The next request to serve: a question waits while another one is shown (`SPEC-0053` behaviour
/// 8: one at a time), and a question whose call ended while it waited is dropped, never shown
/// (v11).
fn next_request(queue: &mut VecDeque<Request>, busy: bool) -> Option<Request> {
    queue.retain(|r| !matches!(r, Request::Ask(_, reply) if reply.is_closed()));
    let pos = queue
        .iter()
        .position(|r| !busy || !matches!(r, Request::Ask(..)));
    pos.and_then(|i| queue.remove(i))
}

fn handle(request: Request, asking: Arc<std::sync::atomic::AtomicBool>, cx: &mut App) {
    match request {
        Request::Pending(reply) => {
            let (unsaved, running) =
                ferris_idea_workbench::quit_model::for_agents(|| WorkbenchView::pending_work(cx));
            let _ = reply.send(PendingWork { unsaved, running });
        }
        Request::Quit(mode, reply) => {
            // The same step as ⌘Q (SPEC-0261 v3 behaviour 15).
            use ferris_idea_workbench::quit_model::QuitChoice;
            let choice = match mode {
                QuitMode::IfNothingPending => QuitChoice::IfNothingPending,
                QuitMode::StopAgents => QuitChoice::StopAgents,
                QuitMode::SaveAll => QuitChoice::SaveAll,
                QuitMode::Discard => QuitChoice::Discard,
            };
            let result = ferris_idea_workbench::quit_model::for_agents(|| {
                WorkbenchView::prepare_quit(choice, cx)
            });
            let quit = result.is_ok();
            let _ = reply.send(result);
            if quit {
                // The answer leaves first (SPEC-0261 v2 behaviour 7).
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(300))
                        .await;
                    cx.update(WorkbenchView::quit_decided);
                })
                .detach();
            }
        }
        // `welcome` (SPEC-0355 behaviour 22).
        Request::Welcome(action, path, reply) => {
            let _ = reply.send(welcome(&action, path.as_deref(), cx));
        }
        // `close_project` (SPEC-0094 v3 behaviour 10).
        Request::ClosePlan(workspace, scope, reply) => {
            let asked = ferris_idea_workbench::quit_model::for_agents(|| {
                WorkbenchView::close_plan_in(&workspace, &scope, cx)
            });
            let plan = asked.map(|p| ferris_idea_mcp::window::CloseReport {
                projects: p.projects.iter().map(|r| r.display().to_string()).collect(),
                unsaved: p.unsaved,
                running: p.running.into_iter().chain(p.agents.clone()).collect(),
                agents: p.agents,
            });
            let _ = reply.send(plan);
        }
        Request::Close(projects, mode, reply) => {
            use ferris_idea_workbench::quit_model::QuitChoice;
            let choice = match mode {
                QuitMode::IfNothingPending => QuitChoice::IfNothingPending,
                QuitMode::StopAgents => QuitChoice::StopAgents,
                QuitMode::SaveAll => QuitChoice::SaveAll,
                QuitMode::Discard => QuitChoice::Discard,
            };
            let projects: Vec<PathBuf> = projects.into_iter().map(PathBuf::from).collect();
            let result = ferris_idea_workbench::quit_model::for_agents(|| {
                WorkbenchView::prepare_close(&projects, choice, cx)
            });
            let close = result.is_ok();
            let _ = reply.send(result);
            if close {
                // The answer leaves first, then the windows (and maybe this server's route) go.
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(300))
                        .await;
                    cx.update(|cx| WorkbenchView::close_now(&projects, AtClose::Stop, cx));
                })
                .detach();
            }
        }
        Request::Ask(request, reply) => ask(request, reply, asking, cx),
        Request::Tooltips(reply) => {
            let _ = reply.send(tooltip_report());
        }
        // `import_file` with `show` and `ferris-idea open <file>` (SPEC-0303 behaviour 17).
        Request::ShowImport(path, reply) => {
            let _ = reply.send(WorkbenchView::show_import_in_front(&path, cx));
        }
        // `themes` with `set` or `sync_with_os` (SPEC-0060 v15.1 behaviour 18).
        Request::TakeSavedTheme(reply) => {
            let shown = ferris_idea_workbench::appearance::take_saved_theme(cx);
            let _ = reply.send(shown.name().to_string());
        }
        // `remote_project_open` opens a project window on the remote project (SPEC-0317 v3
        // behaviour 20).
        // The UI driver (SPEC-0319): answered after the frames the call waits for.
        Request::Ui(call, reply) => crate::ui_driver::handle(call, reply, cx),
        // `editor_tabs` (SPEC-0059 v9 behaviour 21, SPEC-0112 v5 behaviour 11).
        Request::EditorTabs(workspace, request, reply) => {
            let _ = reply.send(WorkbenchView::editor_tabs_in(&workspace, &request, cx));
        }
        // `project_tree` (SPEC-0275 v10 behaviour 31).
        Request::ProjectTree(workspace, request, reply) => {
            let _ = reply.send(WorkbenchView::project_tree_in(&workspace, &request, cx));
        }
        // `file_operation_undo` (SPEC-0275 v16 behaviour 43).
        Request::FileUndo(workspace, request, reply) => {
            let _ = reply.send(WorkbenchView::file_undo_in(&workspace, &request, cx));
        }
        // `editor_selection` (SPEC-0006 v56 behaviour 11): read only.
        Request::Selection(workspace, reply) => {
            let _ = reply.send(WorkbenchView::editor_selection_in(&workspace, cx).map(|s| {
                s.map(|s| ferris_idea_mcp::window::EditorSelection {
                    path: s.path,
                    start_line: s.start_line,
                    start_character: s.start_character,
                    end_line: s.end_line,
                    end_character: s.end_character,
                    text: s.text,
                    carets: s.carets,
                })
            }));
        }
        // An agent's edit of an open file (SPEC-0220 v2 behaviour 7).
        Request::EditDocument(edit, reply) => {
            let _ = reply.send(WorkbenchView::edit_document_in(&edit, cx));
        }
        // A language server's or a refactoring's change of several open files, all or nothing
        // (SPEC-0220 v3 behaviour 14), kept as an undo group of the window (v4 behaviour 15).
        Request::EditDocuments(change, reply) => {
            let _ = reply.send(WorkbenchView::edit_documents_in(&change, cx));
        }
        Request::PairRemote(address, code, reply) => {
            WorkbenchView::pair_remote_host_in_front(
                address,
                code,
                move |paired, _| {
                    let _ = reply.send(paired);
                },
                cx,
            );
        }
        // `welcome` `open_ssh` (SPEC-0355 v3 behaviour 22): as a click in the SSH section.
        Request::WelcomeSsh(host, folder, reply) => {
            ferris_idea_workbench::welcome_ssh_view::open_ssh_project(
                &host,
                &folder,
                std::sync::Arc::default(),
                move |opened, _| {
                    let _ = reply.send(opened);
                },
                cx,
            );
        }
        Request::OpenRemote(host, folder, reply) => {
            WorkbenchView::open_remote_project_in_front(
                host,
                folder,
                move |opened, _| {
                    let _ = reply.send(opened);
                },
                cx,
            );
        }
        Request::JoinRoomLink(link, reply) => {
            WorkbenchView::join_room_by_link_in_front(
                link,
                move |joined, _| {
                    let _ = reply.send(joined);
                },
                cx,
            );
        }
    }
}

/// Shows the question of `SPEC-0053` v4 behaviour 8 in the project's window (else the window in
/// front); without a window the reply is dropped, so the call is refused as not granted. The
/// question lives as long as its call: when the call is cancelled, times out or loses its session,
/// the waiting side of `reply` goes away and the question is withdrawn without an answer (v11).
pub(crate) fn ask(
    request: PermissionRequest,
    reply: oneshot::Sender<PermissionAnswer>,
    asking: Arc<std::sync::atomic::AtomicBool>,
    cx: &mut App,
) {
    let target = ferris_idea_workbench::project_windows::project_window(&request.workspace, cx)
        .or_else(|| cx.active_window())
        .or_else(|| cx.windows().into_iter().next());
    let Some(target) = target else {
        return;
    };
    let (message, detail) = request.question();
    let detail = ferris_idea_workbench::language::asked(detail);
    let answers = request.answers();
    let buttons = permission_buttons(&request);
    let shown = target.update(cx, |_, window, cx| {
        window.activate_window();
        window.prompt(
            gpui::PromptLevel::Warning,
            &message,
            Some(&detail),
            &buttons,
            cx,
        )
    });
    let Ok(chosen) = shown else {
        return;
    };
    asking.store(true, std::sync::atomic::Ordering::SeqCst);
    cx.spawn(async move |cx| {
        let mut reply = reply;
        match answer_or_call_ended(chosen, &mut reply).await {
            Some(chosen) => {
                // Closing the alert without a button counts as Deny.
                let answer = chosen
                    .ok()
                    .and_then(|i| answers.get(i).map(|(_, a)| *a))
                    .unwrap_or(PermissionAnswer::Deny);
                // An answer after the call ended reaches nobody and grants nothing.
                let _ = reply.send(answer);
            }
            None => {
                let _ = target.update(cx, |_, window, cx| window.withdraw_prompt(cx));
            }
        }
        asking.store(false, std::sync::atomic::Ordering::SeqCst);
    })
    .detach();
}

/// The button pressed (`Some`), or `None` once the call that asked has ended: the waiting side of
/// `reply` went away (cancelled, timed out, session ended).
async fn answer_or_call_ended<T>(
    mut chosen: T,
    reply: &mut oneshot::Sender<PermissionAnswer>,
) -> Option<T::Output>
where
    T: std::future::Future + Unpin,
{
    use std::task::Poll;
    let mut ended = std::pin::pin!(reply.closed());
    std::future::poll_fn(|task| {
        if let Poll::Ready(chosen) = std::pin::Pin::new(&mut chosen).poll(task) {
            return Poll::Ready(Some(chosen));
        }
        if ended.as_mut().poll(task).is_ready() {
            return Poll::Ready(None);
        }
        Poll::Pending
    })
    .await
}

/// The question's buttons in the order of [`PermissionRequest::answers`]: the first, "Deny", is
/// the default (Return) and the question's named safe answer, which holds the keyboard focus, so
/// Space denies too (`SPEC-0053` v9 behaviour 8, `SPEC-0281` v3 behaviour 8). No answer is a
/// cancel button, so Escape gives none.
fn permission_buttons(request: &PermissionRequest) -> Vec<gpui::PromptButton> {
    request
        .answers()
        .iter()
        .enumerate()
        .map(|(i, (label, _))| {
            if i == 0 {
                gpui::PromptButton::safe(*label)
            } else {
                gpui::PromptButton::new(*label)
            }
        })
        .collect()
}

/// The window's part of the MCP tool `welcome` (`SPEC-0355` behaviour 22): show the Welcome
/// window, or open a project of the list as a click there does.
fn welcome(action: &str, path: Option<&Path>, cx: &mut App) -> Result<serde_json::Value, String> {
    match (action, path) {
        ("show", _) => {
            ferris_idea_workbench::welcome_view::show(cx);
            Ok(serde_json::json!({ "shown": true }))
        }
        ("open_recent", Some(path)) => {
            let new_window = ferris_idea_workbench::project_windows::open_project(path, cx)?;
            Ok(serde_json::json!({ "opened": path, "new_window": new_window }))
        }
        _ => Err(format!("the window does not do `{action}`")),
    }
}

#[cfg(test)]
mod tests {
    /// SPEC-0376 v1.3 AK-9: the window's own session reaches no agent tool through the device
    /// bridge; only listing the capabilities, which changes nothing, passes the bridge.
    #[test]
    fn the_windows_own_session_is_refused_the_device_tools() {
        use ferris_idea_host::McpBridge;
        let root = std::env::temp_dir();
        for tool in ["create_file", "replace_text_in_file", "agent_host_start"] {
            let e = super::DeviceBridge
                .call(&root, tool, serde_json::json!({}))
                .unwrap_err();
            assert!(e.starts_with("denied"), "{tool}: {e}");
        }
    }

    use super::*;
    use ferris_idea_mcp::window::Scope;

    fn request(scope: Scope) -> PermissionRequest {
        PermissionRequest {
            client: "claude-code 2.1".into(),
            right: "write".into(),
            meaning: "create, change, move or delete files of the workspace".into(),
            action: "create_file {\"dir\":\".\",\"name\":\"a.txt\"}".into(),
            workspace: PathBuf::from("/work/shop"),
            scope,
        }
    }

    /// `SPEC-0388` behaviour 50: a server that cannot start says why, to Settings too; switched
    /// off, there is nothing to say, and switched on again once the cause is gone it runs.
    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn a_server_that_cannot_start_says_why(cx: &mut gpui::TestAppContext) {
        use ferris_idea_workbench::appearance::CurrentIdeSettings;
        use ferris_idea_workbench::settings_outside::McpHttpProblem;
        let dir = std::env::temp_dir().join(format!("ferris-idea-mcp-why-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A file stands where the folder for address and token belongs.
        std::fs::write(dir.join("mcp-http"), "").unwrap();
        let mut ide = ferris_idea_core::IdeSettings::default();
        cx.update(|cx| {
            cx.set_global(CurrentIdeSettings(ide.clone()));
            install(Some(dir.clone()), cx);
        });
        let mut set = |on: bool, cx: &mut gpui::TestAppContext| {
            ide.mcp.http = on;
            cx.update(|cx| cx.set_global(CurrentIdeSettings(ide.clone())));
            cx.run_until_parked();
            cx.update(|cx| {
                let why = cx.try_global::<McpHttpProblem>().and_then(|p| p.0.clone());
                (running(cx).is_some(), why.is_some())
            })
        };
        assert_eq!(set(true, cx), (false, true));
        assert_eq!(set(false, cx), (false, false));
        std::fs::remove_file(dir.join("mcp-http")).unwrap();
        assert_eq!(set(true, cx), (true, false));
        assert_eq!(set(false, cx), (false, false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `SPEC-0053` v11 AK-15: a question whose call ended while it waited behind another one is
    /// dropped from the queue and never shown; the next question still waits while one is shown,
    /// and comes next once none is.
    #[test]
    fn a_question_whose_call_ended_is_never_shown() {
        let (ended, gone) = oneshot::channel();
        drop(gone);
        let (waiting, mut answer) = oneshot::channel();
        let (pending, _work) = oneshot::channel();
        let mut queue = VecDeque::from([
            Request::Ask(request(Scope::Workspace), ended),
            Request::Ask(request(Scope::Workspace), waiting),
            Request::Pending(pending),
        ]);
        // While a question is shown, other requests go on; the questions wait.
        assert!(matches!(
            next_request(&mut queue, true),
            Some(Request::Pending(_))
        ));
        assert_eq!(queue.len(), 1, "the ended question is dropped");
        assert!(next_request(&mut queue, true).is_none());
        let Some(Request::Ask(_, reply)) = next_request(&mut queue, false) else {
            panic!("the waiting question comes next");
        };
        reply.send(PermissionAnswer::AllowOnce).unwrap();
        assert_eq!(answer.try_recv().unwrap(), PermissionAnswer::AllowOnce);
        assert!(queue.is_empty());
    }

    /// `SPEC-0053` v11 AK-15: a question is answered by its button while its call waits; once the
    /// call has ended (the waiting side went away) it is withdrawn — no answer is taken, and one
    /// given afterwards reaches nobody.
    #[test]
    fn a_question_is_withdrawn_when_its_call_ends() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            // Answered while the call waits.
            let (mut reply, answer) = oneshot::channel::<PermissionAnswer>();
            let (button, chosen) = futures_oneshot();
            button.send(1).unwrap();
            assert_eq!(answer_or_call_ended(chosen, &mut reply).await, Some(Ok(1)));
            drop(answer);
            // The call ends while the question is shown: withdrawn, whatever is pressed later.
            let (mut reply, answer) = oneshot::channel::<PermissionAnswer>();
            let (button, chosen) = futures_oneshot();
            let ended = tokio::spawn(async move {
                tokio::task::yield_now().await;
                drop(answer);
            });
            assert_eq!(answer_or_call_ended(chosen, &mut reply).await, None);
            ended.await.unwrap();
            assert!(
                button.send(2).is_err(),
                "the withdrawn question takes no answer"
            );
            assert!(
                reply.send(PermissionAnswer::Always).is_err(),
                "an answer after the call ended reaches nobody"
            );
            // The question never shown because the call ended first.
            let (mut reply, answer) = oneshot::channel::<PermissionAnswer>();
            drop(answer);
            let (_button, chosen) = futures_oneshot();
            assert_eq!(answer_or_call_ended(chosen, &mut reply).await, None);
        });
    }

    /// The channel a gpui prompt answers on: the index of the button pressed.
    fn futures_oneshot() -> (
        tokio::sync::oneshot::Sender<usize>,
        tokio::sync::oneshot::Receiver<usize>,
    ) {
        tokio::sync::oneshot::channel()
    }

    /// `SPEC-0281` v3 AK-7, `SPEC-0053` v9 behaviour 8: Deny is the default, the named safe answer
    /// and the focused answer of the question, for a workspace right and a connection permission;
    /// the granting answers are none of these.
    #[test]
    fn deny_is_the_default_and_holds_the_keyboard_focus() {
        for scope in [Scope::Workspace, Scope::Connection("shop".into())] {
            let req = request(scope);
            let buttons = permission_buttons(&req);
            let labels: Vec<&str> = buttons.iter().map(|b| b.label().as_ref()).collect();
            assert_eq!(labels[0], "Deny");
            assert_eq!(labels.len(), 3);
            assert!(labels[2].starts_with("Always for This"));
            assert!(buttons[0].is_safe());
            assert!(
                buttons[1..]
                    .iter()
                    .all(|b| matches!(b, gpui::PromptButton::Other(_)))
            );
            let focused = gpui::prompt_focused_answer(&buttons).unwrap();
            assert_eq!(req.answers()[focused].1, PermissionAnswer::Deny);
        }
    }

    /// `SPEC-0281` v3 behaviour 8, AK-7: the focused answer is the answer the prompt names as safe,
    /// else its cancel answer wherever it stands, else its first answer (the default); a prompt
    /// without answers focuses none.
    #[test]
    fn the_safe_answer_else_the_cancel_answer_else_the_default_holds_the_keyboard_focus() {
        use gpui::PromptButton as B;
        let save = [B::ok("Save All"), B::new("Don't Save"), B::cancel("Cancel")];
        assert_eq!(gpui::prompt_focused_answer(&save), Some(2));
        let delete = [B::ok("Delete"), B::cancel("Cancel")];
        assert_eq!(gpui::prompt_focused_answer(&delete), Some(1));
        let guard = [B::cancel("Cancel"), B::new("Run")];
        assert_eq!(gpui::prompt_focused_answer(&guard), Some(0));
        // The trust question when the window opens names Open in Safe Mode, also with Don’t Open.
        let trust = [
            B::safe("Open in Safe Mode"),
            B::new("Trust Every Project in “work”"),
            B::new("Trust Project"),
            B::cancel("Don’t Open"),
        ];
        assert_eq!(gpui::prompt_focused_answer(&trust), Some(0));
        assert_eq!(gpui::prompt_focused_answer(&trust[..3]), Some(0));
        // Without a named safe answer the cancel answer wins over the default.
        let unnamed = [B::ok("Preview"), B::new("Trust"), B::cancel("Don't Open")];
        assert_eq!(gpui::prompt_focused_answer(&unnamed), Some(2));
        // A named safe answer that is not first still holds the focus.
        let later = [B::ok("Run"), B::safe("Keep"), B::cancel("Cancel")];
        assert_eq!(gpui::prompt_focused_answer(&later), Some(1));
        let about = [B::ok("OK"), B::new("Copy")];
        assert_eq!(gpui::prompt_focused_answer(&about), Some(0));
        assert_eq!(gpui::prompt_focused_answer(&[]), None);
    }

    /// SPEC-0393 AK-2, SPEC-0324 v14 behaviour 9b: what a device's call held of a project is let go
    /// when the project's window closes, as the application installs it; another project's stays.
    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn closing_a_window_lets_go_of_the_agents_of_its_devices(cx: &mut gpui::TestAppContext) {
        use ferris_idea_core::agent_host::shared;
        let dir = std::env::temp_dir().join(format!("idc-device-hold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let roots = ["closed", "open"].map(|name| {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            dir.join(name).canonicalize().unwrap()
        });
        cx.update(|cx| {
            let mut settings = ferris_idea_core::IdeSettings::default();
            settings.mcp.http = false;
            cx.set_global(CurrentIdeSettings(settings));
            install(Some(dir.join("settings")), cx);
        });
        let window = ferris_idea_mcp::device_window::DeviceWindow {
            window: cx.update(|cx| cx.global::<McpHttp>().bridge.clone()),
            settings: Some(dir.join("settings")),
        };
        let held = roots.each_ref().map(|root| {
            let _ = window.call_as(
                root,
                "device:aa11:Phone",
                "workspace_info",
                serde_json::json!({}),
            );
            Arc::downgrade(&shared(root))
        });
        assert!(
            held.iter().all(|h| h.strong_count() > 0),
            "held over the call"
        );

        cx.update(|cx| {
            let closed = cx
                .global::<ferris_idea_workbench::project_windows::OnProjectClosed>()
                .0
                .clone();
            closed(&roots[0], AtClose::Stop, cx);
        });
        // The thread that ends the agents of the closed window holds their host until it is done
        // (`agent_host::ending::end_agents_of`), so letting go is waited for and not read at once.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while held[0].strong_count() > 0 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(held[0].strong_count(), 0, "the closed window's are let go");
        assert!(held[1].strong_count() > 0, "the open window's stay");
        ferris_idea_mcp::device_window::release_agent_host(&roots[1]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
