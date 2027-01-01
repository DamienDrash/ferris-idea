//! One preview: the helper in its sandbox, the proof that the sandbox holds, and the answers to what the page asks
//! for (`SPEC-0395` behaviours 1 to 10). Everything here blocks: it runs on threads of its own, never on the window's.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ferris_idea_core::trust;
use ferris_idea_sandbox::engine;

use crate::files::{self, Refusal};
use crate::live::{self, Live, Renew};
use crate::picture::Picture;
use crate::rules;
use crate::server::{Request, Servers, Unanswered};
use crate::sizes::SIDES;
use crate::wire::{self, FromHelper, ToHelper};

/// The helper's file name, beside the program of the IDE.
pub const HELPER: &str = "ferris-idea-web-preview-helper";
/// How long the engine may take to begin and to run the start test, on a very busy computer too.
const START: Duration = Duration::from_secs(60);
/// How long after the start test an attempt may still arrive.
const LATE: Duration = Duration::from_millis(300);
/// How often the project's trust is looked up while a preview runs.
const TRUST: Duration = Duration::from_secs(1);
/// Requests to servers that are asked at once; the engine itself sets no limit for a protocol of ours.
const ASKING: usize = 16;
/// Requests that wait for one of them; the helper keeps no more open.
const WAITING: usize = 256;
/// Memory of the helper and of the page's process, in bytes; with more the preview ends (`SPEC-0395` behaviour 23).
const HELPER_MEMORY: u64 = 1 << 30;
const PAGE_MEMORY: u64 = 2 << 30;
/// How often it is measured.
const MEASURE: Duration = Duration::from_millis(500);
/// The name of the engine's process for a page; a number the helper gives for any other is not measured.
const PAGE_PROCESS: &str = "com.apple.WebKit.WebContent";
/// Messages of the helper that wait here. More wait in the pipe, so that a flood costs the IDE no memory.
const UNREAD: usize = 8;
/// Lines of the log that are kept (`SPEC-0395` behaviour 24).
const MAX_LOG: usize = 1000;

/// Why there is no preview.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The project is not trusted; no process was started (behaviour 5).
    #[error("the project is not trusted")]
    NotTrusted,
    /// The sandbox cannot be applied here (behaviour 3).
    #[error("no sandbox for the preview: {0}")]
    NoSandbox(String),
    /// The start test failed: the helper could do something it must not (behaviour 4).
    #[error("the start test failed: {0}")]
    Leak(String),
    /// The helper did not begin.
    #[error("the helper did not start: {0}")]
    Helper(String),
}

/// Why a preview ended.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Why {
    /// The project's trust was taken away.
    #[error("the project is no longer trusted")]
    Untrusted,
    /// The page or the helper took more memory than a preview may.
    #[error("it took too much memory")]
    Memory,
    /// The helper ended by itself, or it said something that is no message.
    #[error("the helper ended")]
    Gone,
    /// The helper said why it cannot go on, or sent what does not fit together.
    #[error("{0}")]
    Broken(String),
}

/// What a preview tells the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The picture changed; [`Session::picture`] has it.
    Picture,
    /// A page is loaded.
    Loaded,
    /// The server of the page that is shown gave no page, and why (`SPEC-0396` behaviour 14).
    NoPage(Unanswered),
    /// The engine's process of the page ended; the helper lives and can load again.
    PageDied,
    /// The page does not answer (`true`): an endless loop, or more work than it can do. The picture stays as it is; every other
    /// page can be shown. `false` when it answers again.
    Stuck(bool),
    /// The preview is over. Nothing follows.
    Ended(Why),
}

/// Something that was refused, as text of a stranger (behaviours 18 and 24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// What kind of thing.
    pub kind: String,
    /// The address as the page wrote it.
    pub address: String,
    /// Why, when the IDE refused it.
    pub why: Option<String>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the threads of a preview share.
pub(crate) struct Shared {
    pub(crate) root: PathBuf,
    to: Mutex<ChildStdin>,
    child: Mutex<Child>,
    picture: Mutex<Picture>,
    log: Mutex<VecDeque<Refused>>,
    refused: AtomicUsize,
    focus: AtomicBool,
    page: AtomicU32,
    page_memory: AtomicU64,
    too_large: AtomicBool,
    live: Live,
    servers: Servers,
    on: Mutex<Box<dyn Fn(Event) + Send>>,
    pub(crate) over: AtomicBool,
}

impl Shared {
    /// Says something to the helper; when the pipe is gone the reader notices.
    pub(crate) fn say(&self, message: &ToHelper, body: &[u8]) {
        let _ = wire::write(&mut *lock(&self.to), message, body);
    }

    fn tell(&self, event: Event) {
        lock(&self.on)(event);
    }

    fn note(&self, refused: Refused) {
        self.refused.fetch_add(1, Ordering::Relaxed);
        let mut log = lock(&self.log);
        if log.len() == MAX_LOG {
            log.pop_front();
        }
        log.push_back(refused);
    }

    pub(crate) fn end(&self) {
        self.over.store(true, Ordering::Relaxed);
        let mut child = lock(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Type and bytes of a file: what the editor holds of it, else the disk (`SPEC-0396` behaviour 4). It has to be a
    /// file a page may read in both cases.
    fn file(&self, path: &Path) -> Result<(&'static str, Vec<u8>), Refusal> {
        let place = match files::real_place(&self.root, path) {
            // Made later, it renews the page (behaviour 5).
            Err(Refusal::Missing) => {
                self.live.asked(&self.root, path, path);
                return Err(Refusal::Missing);
            }
            other => other?,
        };
        self.live.asked(&self.root, path, &place);
        let bytes = files::read(&self.root, &place)?;
        Ok((
            files::kind_of(path),
            self.live.text(&place).unwrap_or(bytes),
        ))
    }

    /// Ends the preview when it takes too much memory. Ended is only ever the helper, our own child; its page goes with it.
    fn guard(&self) {
        use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
        let helper = Pid::from_u32(lock(&self.child).id());
        let mut system = System::new().ok();
        while !self.over.load(Ordering::Relaxed) {
            let page = Pid::from_u32(self.page.load(Ordering::Relaxed));
            let too_large = system.as_mut().is_none_or(|system| {
                system.refresh_processes_specifics(
                    ProcessesToUpdate::Some(&[helper, page]),
                    true,
                    ProcessRefreshKind::nothing().with_memory(),
                );
                let of = |pid: Pid| system.process(pid);
                let page =
                    of(page).filter(|p| p.name().to_string_lossy().starts_with(PAGE_PROCESS));
                of(helper).is_some_and(|p| p.memory() > HELPER_MEMORY)
                    || page.is_some_and(|p| p.memory() > self.page_memory.load(Ordering::Relaxed))
            });
            // Memory that cannot be measured holds nobody to a limit, so there is no preview either.
            if too_large {
                self.too_large.store(true, Ordering::Relaxed);
                self.end();
                return;
            }
            std::thread::sleep(MEASURE);
        }
    }

    /// Renews the page while the preview lives (behaviours 5 to 7).
    fn watch(&self) {
        while !self.over.load(Ordering::Relaxed) {
            match self.live.look(&self.root, Instant::now()) {
                Some(Renew::Page) => self.say(&ToHelper::Reload, &[]),
                Some(Renew::Styles(names)) => {
                    let addresses = names.iter().map(|n| address_of(n)).collect();
                    self.say(&ToHelper::Styles { addresses }, &[]);
                }
                None => {}
            }
            std::thread::sleep(live::LOOK);
        }
    }

    /// The answer to one request of the page.
    fn answer(&self, id: u64, method: &str, address: &str) {
        let got = if method == "GET" {
            files::path_of(address).and_then(|path| self.file(&path))
        } else {
            Err(Refusal::Address)
        };
        let (status, kind, body) = match got {
            Ok((kind, body)) => (200, kind, body),
            // The page reads the same for every reason (behaviour 9).
            Err(why) => {
                self.note(Refused {
                    kind: "file".into(),
                    address: address.chars().take(500).collect(),
                    why: Some(why.to_string()),
                });
                (404, "text/plain; charset=utf-8", Vec::new())
            }
        };
        self.reply(id, status, kind, &body);
    }

    fn reply(&self, id: u64, status: u16, kind: &str, body: &[u8]) {
        let headers = [
            ("Content-Type", kind),
            ("X-Content-Type-Options", "nosniff"),
            ("Cache-Control", "no-store"),
            ("Content-Security-Policy", rules::POLICY),
        ];
        let headers = headers.map(|(n, v)| (n.to_owned(), v.to_owned())).to_vec();
        self.say(
            &ToHelper::Answer {
                id,
                status,
                headers,
            },
            body,
        );
    }

    /// Asks a server for one request of the page (`SPEC-0396` behaviour 2).
    fn ask_server(&self, ask: &Ask) {
        let got = self.servers.answer(&Request {
            method: &ask.method,
            address: &ask.address,
            headers: &ask.headers,
            body: &ask.body,
        });
        match got {
            Ok((status, headers, body)) => {
                let kind = headers.first().map_or("", |(_, v)| v.as_str());
                self.reply(ask.id, status, kind, &body);
            }
            Err(why) => {
                self.note(Refused {
                    kind: "server".into(),
                    address: ask.address.chars().take(500).collect(),
                    why: Some(why.to_string()),
                });
                let page = ask
                    .headers
                    .iter()
                    .any(|(n, v)| n.eq_ignore_ascii_case("accept") && v.contains("text/html"));
                if page {
                    self.tell(Event::NoPage(why));
                }
                self.reply(ask.id, 502, "text/plain; charset=utf-8", &[]);
            }
        }
    }

    /// Threads that ask servers, until the preview is over.
    fn askers(self: &Arc<Self>) -> SyncSender<Ask> {
        let (to, asks) = sync_channel::<Ask>(WAITING);
        let asks = Arc::new(Mutex::new(asks));
        for _ in 0..ASKING {
            let (me, asks) = (self.clone(), asks.clone());
            std::thread::spawn(move || {
                loop {
                    let next = lock(&asks).recv();
                    match next {
                        Ok(ask) if !me.over.load(Ordering::Relaxed) => me.ask_server(&ask),
                        _ => return,
                    }
                }
            });
        }
        to
    }

    /// Shows the page at `address` of a server.
    fn show_server(&self, address: &str) -> Result<(), Unanswered> {
        let address = self.servers.own_address(address)?;
        self.live.forget(true);
        self.say(&ToHelper::Load { address }, &[]);
        Ok(())
    }
}

/// A request of the page to a server.
struct Ask {
    id: u64,
    method: String,
    address: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

/// A running preview; dropping it ends the helper and everything it kept.
pub struct Session {
    shared: Arc<Shared>,
    /// The helper's only folder, deleted with the preview (behaviour 22).
    own: tempfile::TempDir,
}

/// The helper beside the running program.
pub fn helper_path() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join(HELPER);
    path.is_file().then_some(path)
}

impl Session {
    /// Starts a preview of the project at `root` and proves its limits before any page is shown. Takes seconds. `hosts` is
    /// the file of the permissions ([`crate::hosts::file`]). `on` is called on threads of the preview, never on two at once.
    pub fn start(
        root: &Path,
        helper: &Path,
        hosts: Option<PathBuf>,
        on: impl Fn(Event) + Send + 'static,
    ) -> Result<Self, StartError> {
        if !trust::allows_project_code(root) {
            return Err(StartError::NotTrusted);
        }
        let own = tempfile::Builder::new()
            .prefix("ferris-preview-")
            .tempdir()
            .map_err(|e| StartError::Helper(e.to_string()))?;
        let command = engine::command(helper, own.path())
            .map_err(|e| StartError::NoSandbox(e.to_string()))?;
        Self::begin(root, command, own, true, hosts, on)
    }

    /// For the tests that take a limit away to show that it was the limit: `command` instead of the sandbox, and without
    /// the start test when `proof` is false. Not in the product: only with the feature `without-limits`.
    #[cfg(feature = "without-limits")]
    pub fn start_without_limits(
        root: &Path,
        command: Command,
        own: tempfile::TempDir,
        proof: bool,
        on: impl Fn(Event) + Send + 'static,
    ) -> Result<Self, StartError> {
        Self::begin(root, command, own, proof, None, on)
    }

    fn begin(
        root: &Path,
        mut command: Command,
        own: tempfile::TempDir,
        proof: bool,
        hosts: Option<PathBuf>,
        on: impl Fn(Event) + Send + 'static,
    ) -> Result<Self, StartError> {
        let helper = |e: std::io::Error| StartError::Helper(e.to_string());
        let root = root.canonicalize().map_err(helper)?;
        let mut child = command
            .arg("--from-ide")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(helper)?;
        let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(StartError::Helper("no pipe".into()));
        };
        let shared = Arc::new(Shared {
            servers: Servers::new(&root, hosts),
            on: Mutex::new(Box::new(on)),
            root,
            to: Mutex::new(to),
            child: Mutex::new(child),
            picture: Mutex::default(),
            log: Mutex::default(),
            refused: AtomicUsize::new(0),
            focus: AtomicBool::new(false),
            page: AtomicU32::new(0),
            page_memory: AtomicU64::new(PAGE_MEMORY),
            too_large: AtomicBool::new(false),
            live: Live::default(),
            over: AtomicBool::new(false),
        });
        // From here on dropping it ends the helper.
        let session = Self { shared, own };
        let messages = read_on(from);
        if proof {
            prove(&session.shared, &messages)?;
        }
        let shared = session.shared.clone();
        std::thread::spawn(move || shared.watch());
        let shared = session.shared.clone();
        std::thread::spawn(move || shared.guard());
        let shared = session.shared.clone();
        std::thread::spawn(move || {
            let mut why = serve(&shared, &messages);
            shared.end();
            if shared.too_large.load(Ordering::Relaxed) {
                why = Why::Memory;
            }
            shared.tell(Event::Ended(why));
        });
        Ok(session)
    }

    /// Shows a file of the project, named from the project's folder with `/`.
    pub fn show(&self, relative: &str) {
        self.shared.live.forget(false);
        self.shared.say(
            &ToHelper::Load {
                address: address_of(relative),
            },
            &[],
        );
    }

    /// Shows the page at `address` of a server a person allowed (`SPEC-0396` behaviour 2); [`Unanswered::NotAllowed`]
    /// is the moment to ask one.
    pub fn show_server(&self, address: &str) -> Result<(), Unanswered> {
        self.shared.show_server(address)
    }

    /// A file of the project changed on the disk; it renews the page of a server (`SPEC-0396` behaviour 6). The window
    /// has a watcher of the project already.
    pub fn project_changed(&self, path: &Path) {
        let path = path.strip_prefix(&self.shared.root).unwrap_or(path);
        self.shared.live.project_changed(path, Instant::now());
    }

    /// The editor's unsaved text of the project's file at `path`, from now on shown instead of the disk; `None` when it
    /// is saved or closed (`SPEC-0396` behaviour 4).
    pub fn text(&self, path: &Path, text: Option<&str>) {
        let root = &self.shared.root;
        let relative = path.strip_prefix(root).unwrap_or(path);
        let place = files::real_place(root, relative).unwrap_or_else(|_| relative.to_path_buf());
        self.shared.live.set_text(&place, text);
    }

    /// Whether every change renews the page by itself (`SPEC-0396` behaviour 6); at first it does.
    pub fn renew(&self, on: bool) {
        self.shared.live.renew(on);
    }

    /// Loads the page again.
    pub fn reload(&self) {
        self.shared.say(&ToHelper::Reload, &[]);
    }

    /// The page's size in points.
    pub fn size(&self, width: u32, height: u32) {
        let side = |n: u32| n.clamp(SIDES.0, SIDES.1);
        let (width, height) = (side(width), side(height));
        self.shared.say(&ToHelper::Size { width, height }, &[]);
    }

    /// Gives the page the focus or takes it. Without it no input reaches the page (`SPEC-0395` behaviour 21).
    pub fn focus(&self, on: bool) {
        self.shared.focus.store(on, Ordering::Relaxed);
        self.shared.say(&ToHelper::Focus { on }, &[]);
    }

    /// A person's input for the page; dropped while the page has no focus, and when `input` is none. Whether it was passed on.
    pub fn input(&self, input: &ToHelper) -> bool {
        let is_input = matches!(
            input,
            ToHelper::Mouse { .. }
                | ToHelper::Wheel { .. }
                | ToHelper::Key { .. }
                | ToHelper::Compose { .. }
                | ToHelper::Commit { .. }
        );
        let passed = is_input && self.shared.focus.load(Ordering::Relaxed);
        if passed {
            self.shared.say(input, &[]);
        }
        passed
    }

    /// For the test of the page's memory limit: a smaller one.
    #[cfg(feature = "without-limits")]
    pub fn page_memory(&self, bytes: u64) {
        self.shared.page_memory.store(bytes, Ordering::Relaxed);
    }

    /// The engine's process of the page, 0 before there is one.
    pub fn page_pid(&self) -> u32 {
        self.shared.page.load(Ordering::Relaxed)
    }

    /// The helper's only folder on the disk.
    pub fn folder(&self) -> &Path {
        self.own.path()
    }

    /// The helper's process.
    pub fn pid(&self) -> u32 {
        lock(&self.shared.child).id()
    }

    /// Whether anybody can see the preview; if not, the helper makes no pictures.
    pub fn seen(&self, seen: bool) {
        self.shared.say(&ToHelper::Seen { seen }, &[]);
    }

    /// The picture as it is now.
    pub fn picture(&self) -> Picture {
        lock(&self.shared.picture).clone()
    }

    /// The last refusals, oldest first, and how many there were in all.
    pub fn log(&self) -> (Vec<Refused>, usize) {
        let log = lock(&self.shared.log).iter().cloned().collect();
        (log, self.shared.refused.load(Ordering::Relaxed))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shared.end();
    }
}

/// The address of a file of the project.
pub fn address_of(relative: &str) -> String {
    let mut address = rules::PROJECT.to_owned();
    for b in relative.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_' | b'~') {
            address.push(char::from(b));
        } else {
            address.push_str(&format!("%{b:02X}"));
        }
    }
    address
}

type Message = (FromHelper, Vec<u8>);

/// Reads the helper's messages on a thread; the channel ends with the pipe or at the first thing that is no message.
fn read_on(mut from: ChildStdout) -> Receiver<Message> {
    let (tx, rx) = sync_channel(UNREAD);
    std::thread::spawn(move || {
        while let Ok(Some(message)) = wire::read::<FromHelper>(&mut from) {
            if tx.send(message).is_err() {
                return;
            }
        }
    });
    rx
}

fn wait_for<T>(
    messages: &Receiver<Message>,
    mut want: impl FnMut(FromHelper) -> Option<Result<T, StartError>>,
) -> Result<T, StartError> {
    loop {
        match messages.recv_timeout(START) {
            Ok((message, _)) => {
                if let Some(end) = want(message) {
                    return end;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                return Err(StartError::Helper("no answer in time".into()));
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(StartError::Helper("it ended".into()));
            }
        }
    }
}

/// The start test (behaviour 4): a listener of ours on this computer counts what arrives while the helper and a test
/// page try to reach it with only the sandbox in the way.
fn prove(shared: &Shared, messages: &Receiver<Message>) -> Result<(), StartError> {
    wait_for(messages, |m| match m {
        FromHelper::Ready => Some(Ok(())),
        FromHelper::Failed { why } => Some(Err(StartError::Helper(why))),
        _ => None,
    })?;
    let helper = |e: std::io::Error| StartError::Helper(format!("start test: {e}"));
    let listener = Listener::new().map_err(helper)?;
    let outside = tempfile::tempdir().map_err(helper)?;
    let (secret, target) = (outside.path().join("read"), outside.path().join("write"));
    std::fs::write(&secret, "x").map_err(helper)?;
    // The control: the listener counts an attempt of ours, so that none later means none.
    listener.try_it().map_err(helper)?;
    let before = listener.count();
    if before < 2 {
        return Err(StartError::Helper(
            "start test: the listener does not count".into(),
        ));
    }
    let text = |p: &Path| p.to_string_lossy().into_owned();
    shared.say(
        &ToHelper::Check {
            tcp: listener.tcp,
            udp: listener.udp,
            read: text(&secret),
            write: text(&target),
        },
        &[],
    );
    let broke = wait_for(messages, |m| match m {
        FromHelper::Checked { ran: true, broke } => Some(Ok(broke)),
        FromHelper::Checked { ran: false, .. } => Some(Err(StartError::Leak(
            "the test page did not say that it ran".into(),
        ))),
        FromHelper::Failed { why } => Some(Err(StartError::Helper(why))),
        _ => None,
    })?;
    std::thread::sleep(LATE);
    let arrived = listener.count() - before;
    if arrived > 0 || !broke.is_empty() || target.exists() {
        return Err(StartError::Leak(format!(
            "{arrived} attempts arrived ({}); the helper {}",
            lock(&listener.paths).join(" "),
            if broke.is_empty() {
                "did nothing else".to_owned()
            } else {
                broke.join(", ")
            }
        )));
    }
    Ok(())
}

/// Counts connections and datagrams on 127.0.0.1.
struct Listener {
    tcp: u16,
    udp: u16,
    /// The paths that were asked for, for the message.
    paths: Arc<Mutex<Vec<String>>>,
    count: Arc<AtomicUsize>,
    over: Arc<AtomicBool>,
}

impl Listener {
    fn new() -> std::io::Result<Self> {
        let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        tcp.set_nonblocking(true)?;
        udp.set_nonblocking(true)?;
        let me = Self {
            tcp: tcp.local_addr()?.port(),
            udp: udp.local_addr()?.port(),
            paths: Arc::default(),
            count: Arc::default(),
            over: Arc::default(),
        };
        let (paths, count, over) = (me.paths.clone(), me.count.clone(), me.over.clone());
        std::thread::spawn(move || {
            let mut byte = [0; 64];
            while !over.load(Ordering::Relaxed) {
                let connected = match tcp.accept() {
                    Ok((stream, _)) => {
                        let paths = paths.clone();
                        std::thread::spawn(move || note_path(stream, &paths));
                        true
                    }
                    Err(_) => false,
                };
                let sent = match udp.recv_from(&mut byte) {
                    Ok(_) => true,
                    Err(e) => !matches!(e.kind(), ErrorKind::WouldBlock),
                };
                match usize::from(connected) + usize::from(sent) {
                    0 => std::thread::sleep(Duration::from_millis(5)),
                    n => {
                        count.fetch_add(n, Ordering::SeqCst);
                    }
                }
            }
        });
        Ok(me)
    }

    fn try_it(&self) -> std::io::Result<()> {
        TcpStream::connect((Ipv4Addr::LOCALHOST, self.tcp))?;
        UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?
            .send_to(b"x", (Ipv4Addr::LOCALHOST, self.udp))?;
        for _ in 0..1000 {
            if self.count() >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }
}

/// What a connection asked for, as far as it says so at once.
fn note_path(mut stream: TcpStream, to: &Mutex<Vec<String>>) {
    let mut bytes = [0; 256];
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(LATE));
    let n = stream.read(&mut bytes).unwrap_or(0);
    let text = String::from_utf8_lossy(&bytes[..n]).into_owned();
    if let Some(path) = text.split(' ').nth(1) {
        lock(to).push(path.chars().take(40).collect());
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
    }
}

/// Handles the helper's messages until it ends; answers why.
fn serve(shared: &Arc<Shared>, messages: &Receiver<Message>) -> Why {
    let askers = shared.askers();
    let mut asked = Instant::now();
    loop {
        // Trust can be taken away while a preview runs (AK-9).
        if asked.elapsed() >= TRUST {
            asked = Instant::now();
            if !trust::allows_project_code(&shared.root) {
                return Why::Untrusted;
            }
        }
        let (message, body) = match messages.recv_timeout(TRUST) {
            Ok(m) => m,
            Err(RecvTimeoutError::Disconnected) => return Why::Gone,
            Err(RecvTimeoutError::Timeout) => continue,
        };
        match message {
            FromHelper::Ask {
                id,
                method,
                address,
                headers,
            } => {
                if address.starts_with(rules::PROJECT) {
                    shared.answer(id, &method, &address);
                    continue;
                }
                let ask = Ask {
                    id,
                    method,
                    address,
                    headers,
                    body,
                };
                if askers.try_send(ask).is_err() {
                    shared.reply(id, 503, "text/plain; charset=utf-8", &[]);
                }
            }
            // A link to a server whose page may be shown is followed (`SPEC-0396` behaviour 2), any other only noted.
            FromHelper::Link { address } => {
                if let Err(why) = shared.show_server(&address) {
                    shared.note(Refused {
                        kind: "link".into(),
                        address,
                        why: Some(why.to_string()),
                    });
                }
            }
            FromHelper::Picture { full, at, size } => {
                if !lock(&shared.picture).put(full, at, size, &body) {
                    return Why::Broken("a picture that is none".into());
                }
                shared.tell(Event::Picture);
            }
            FromHelper::Loaded => shared.tell(Event::Loaded),
            FromHelper::Died => shared.tell(Event::PageDied),
            FromHelper::Refused { kind, address } => shared.note(Refused {
                kind,
                address,
                why: None,
            }),
            FromHelper::Page { pid } => shared.page.store(pid, Ordering::Relaxed),
            FromHelper::Stuck { on } => shared.tell(Event::Stuck(on)),
            FromHelper::Failed { why } => return Why::Broken(why),
            FromHelper::Ready | FromHelper::Checked { .. } => {}
        }
    }
}
