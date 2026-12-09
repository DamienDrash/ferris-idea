//! Local model servers Ferris IDEA starts itself (`SPEC-0350` v2 behaviours 19–27, ROADMAP
//! M19.7): a locally installed `ollama serve` or `llama-server -m <model>` on a free port of
//! 127.0.0.1, started on the person's action, owned as a child in its own process group and
//! stopped on request or when Ferris IDEA quits. Only servers started here can be stopped: there is
//! no way to name a process by port or process id. Nothing is downloaded or installed.
//!
//! v3: a start is ready when the server answers its health request, not when its port listens; a
//! llama.cpp server gets a new random API key per start (environment only, kept in memory, sent
//! only to that server), its model alias is the file stem, and inherited settings that would open
//! either server to other origins or tools are removed from its environment.

use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Most started servers running at a time (behaviour 23).
pub const MAX_RUNNING: usize = 4;
/// The kept tail of a server's error output (behaviour 23).
pub const TAIL_BYTES: usize = 8 * 1024;
/// How long a start waits for the port by default (behaviour 24).
pub const DEFAULT_READY: Duration = Duration::from_secs(30);
/// The longest wait for the port a start may ask (behaviour 24).
pub const MAX_READY: Duration = Duration::from_secs(120);
/// How long a stop waits after SIGTERM before SIGKILL (behaviour 26).
pub const STOP_GRACE: Duration = Duration::from_secs(5);
/// The lowest port a start may ask for (behaviour 22).
pub const LOWEST_PORT: u16 = 1024;

/// The environment variable a llama.cpp server reads its API key from (behaviour 30).
pub const LLAMA_KEY_VAR: &str = "LLAMA_API_KEY";

/// A server's API key: made per start, kept in memory only, never shown (behaviour 30).
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// A new random key of 32 bytes from the system's source.
    pub fn new() -> ApiKey {
        ApiKey(crate::random::hex::<32>())
    }

    /// The key itself, for the server's environment and Ferris IDEA's own requests to it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Default for ApiKey {
    fn default() -> Self {
        ApiKey::new()
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(hidden)")
    }
}

impl Serialize for ApiKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str("random per start, in memory only")
    }
}

/// The kind of a local model server (behaviour 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerKind {
    /// `ollama serve`.
    Ollama,
    /// `llama-server` of llama.cpp.
    Llamacpp,
}

impl ServerKind {
    /// The kind's name, as in the provider register (`SPEC-0350` behaviour 3).
    pub fn name(self) -> &'static str {
        match self {
            ServerKind::Ollama => "ollama",
            ServerKind::Llamacpp => "llamacpp",
        }
    }

    /// The kind named `name`.
    pub fn named(name: &str) -> Option<ServerKind> {
        match name {
            "ollama" => Some(ServerKind::Ollama),
            "llamacpp" => Some(ServerKind::Llamacpp),
            _ => None,
        }
    }

    /// The file name of the program (behaviour 20).
    pub fn program(self) -> &'static str {
        match self {
            ServerKind::Ollama if cfg!(windows) => "ollama.exe",
            ServerKind::Ollama => "ollama",
            ServerKind::Llamacpp if cfg!(windows) => "llama-server.exe",
            ServerKind::Llamacpp => "llama-server",
        }
    }

    /// The request that answers 200 once the server can serve (behaviour 31).
    pub fn health_path(self) -> &'static str {
        match self {
            ServerKind::Ollama => "/api/version",
            ServerKind::Llamacpp => "/health",
        }
    }

    /// Whether an inherited environment variable is removed from the server's environment
    /// (behaviour 30): every `LLAMA_` setting for llama.cpp (they could switch on tools, open
    /// origins or set another key), `OLLAMA_ORIGINS` for Ollama (its default allows only local
    /// origins).
    pub fn drops_inherited(self, name: &str) -> bool {
        match self {
            ServerKind::Ollama => name == "OLLAMA_ORIGINS",
            ServerKind::Llamacpp => name.starts_with("LLAMA_"),
        }
    }
}

/// What a start asks for.
#[derive(Debug, Clone)]
pub struct StartRequest {
    /// The kind of server.
    pub kind: ServerKind,
    /// An absolute path to the program; `None` finds it on `PATH`.
    pub program: Option<PathBuf>,
    /// The `.gguf` model of a `llamacpp` server.
    pub model: Option<PathBuf>,
    /// The port; `None` takes a free one.
    pub port: Option<u16>,
    /// How long to wait for the port; `None` is [`DEFAULT_READY`].
    pub ready_within: Option<Duration>,
}

/// The program, arguments, environment and port a start uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The kind of server.
    pub kind: ServerKind,
    /// The program.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
    /// The environment variables set besides the inherited ones.
    pub env: Vec<(String, String)>,
    /// The loopback port.
    pub port: u16,
    /// The model of a `llamacpp` server.
    pub model: Option<PathBuf>,
    /// The API key of a `llamacpp` server, set in its environment only (behaviour 30).
    pub api_key: Option<ApiKey>,
}

/// A started server (behaviour 25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerInfo {
    /// The id; never reused while the process runs.
    pub id: u64,
    /// The kind.
    pub kind: ServerKind,
    /// The program.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
    /// The model of a `llamacpp` server.
    pub model: Option<PathBuf>,
    /// The loopback port.
    pub port: u16,
    /// The base URL of its OpenAI-compatible API.
    pub endpoint: String,
    /// The process id.
    pub pid: u32,
    /// The start (seconds since the Unix epoch).
    pub started_at: u64,
    /// `loading` (listens, not ready yet), `running` or `exited`.
    pub state: &'static str,
    /// How it ended, when it did.
    pub exit_status: Option<String>,
    /// The last [`TAIL_BYTES`] of its error output (its own key removed; answers mask the rest).
    pub error_tail: String,
    /// Its API key, if it has one; serialized as a note, never the key.
    pub api_key: Option<ApiKey>,
}

struct Owned {
    info: ServerInfo,
    child: Child,
    tail: Arc<Mutex<Vec<u8>>>,
}

impl Owned {
    /// The info with the state brought up to date.
    fn refresh(&mut self) -> ServerInfo {
        if self.info.state != "exited"
            && let Ok(Some(status)) = self.child.try_wait()
        {
            self.info.state = "exited";
            self.info.exit_status = Some(status.to_string());
        }
        if self.info.state == "loading" && ready(self.info.kind, self.info.port) {
            self.info.state = "running";
        }
        let mut tail = tail_text(&self.tail);
        if let Some(key) = &self.info.api_key {
            tail = tail.replace(key.expose(), "[key]");
        }
        self.info.error_tail = tail;
        self.info.clone()
    }
}

static SERVERS: Mutex<Vec<Owned>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn servers() -> MutexGuard<'static, Vec<Owned>> {
    // A panic while holding the lock leaves plain data behind; go on with it.
    SERVERS.lock().unwrap_or_else(|e| e.into_inner())
}

fn tail_text(tail: &Mutex<Vec<u8>>) -> String {
    let bytes = tail.lock().unwrap_or_else(|e| e.into_inner());
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The HTTP status of `GET path` on 127.0.0.1:`port`, asked briefly and without a key.
fn status_of(port: u16, path: &str) -> Option<u16> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .ok()?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut head = [0u8; 64];
    let mut got = 0;
    while got < 12 {
        match stream.read(&mut head[got..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => got += n,
        }
    }
    let line = std::str::from_utf8(&head[..got]).ok()?;
    line.strip_prefix("HTTP/1.")?.get(2..5)?.parse().ok()
}

/// Whether the server of `kind` on `port` answers its health request with 200 (behaviour 31).
pub fn ready(kind: ServerKind, port: u16) -> bool {
    status_of(port, kind.health_path()) == Some(200)
}

/// The program of `kind`: `given` (absolute, existing, named exactly as the kind's program) or the
/// first match on `path` (behaviour 20).
pub fn find_program(
    kind: ServerKind,
    given: Option<&Path>,
    path: Option<&OsStr>,
) -> Result<PathBuf, String> {
    let name = kind.program();
    if let Some(given) = given {
        if !given.is_absolute() {
            return Err(format!(
                "the program must be an absolute path: {}",
                given.display()
            ));
        }
        if given.file_name() != Some(OsStr::new(name)) {
            return Err(format!(
                "only a program named `{name}` starts a {} server: {}",
                kind.name(),
                given.display()
            ));
        }
        if !given.is_file() {
            return Err(format!("no program at {}", given.display()));
        }
        return Ok(given.to_path_buf());
    }
    path.into_iter()
        .flat_map(std::env::split_paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| executable(candidate))
        .ok_or_else(|| {
            format!(
                "`{name}` is not on the PATH; install {} first (Ferris IDEA does not download it)",
                match kind {
                    ServerKind::Ollama => "Ollama",
                    ServerKind::Llamacpp => "llama.cpp",
                }
            )
        })
}

fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// The model of a start: a `.gguf` file for `llamacpp`, none for `ollama` (behaviour 21).
pub fn check_model(kind: ServerKind, model: Option<&Path>) -> Result<Option<PathBuf>, String> {
    match (kind, model) {
        (ServerKind::Ollama, None) => Ok(None),
        (ServerKind::Ollama, Some(_)) => Err(
            "an Ollama server serves the models of its own store; give no model, assign one to a \
             task instead"
                .into(),
        ),
        (ServerKind::Llamacpp, None) => {
            Err("a llama.cpp server needs `model`: the absolute path of a .gguf file".into())
        }
        (ServerKind::Llamacpp, Some(m)) => {
            if !m.is_absolute() {
                return Err(format!(
                    "the model must be an absolute path: {}",
                    m.display()
                ));
            }
            if m.extension().and_then(OsStr::to_str) != Some("gguf") {
                return Err(format!("the model must be a .gguf file: {}", m.display()));
            }
            if !std::fs::metadata(m).is_ok_and(|md| md.is_file()) {
                return Err(format!("no model file at {}", m.display()));
            }
            // The stem is the model's name toward clients (behaviour 32); llama-server splits
            // aliases at commas.
            let stem = m.file_stem().and_then(OsStr::to_str).unwrap_or_default();
            if stem.is_empty() || stem.contains(',') || stem.chars().any(char::is_control) {
                return Err(format!(
                    "the model's file name (without .gguf) is its name: no comma or control character, not empty: {}",
                    m.display()
                ));
            }
            Ok(Some(m.to_path_buf()))
        }
    }
}

/// Whether something answers or listens on 127.0.0.1:`port`.
fn in_use(port: u16) -> bool {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok()
        || TcpListener::bind(addr).is_err()
}

/// The port of a start: `port` when it is free and at least [`LOWEST_PORT`], else a free one the
/// system chooses (behaviour 22).
pub fn choose_port(port: Option<u16>) -> Result<u16, String> {
    match port {
        Some(p) if p < LOWEST_PORT => Err(format!("the port must be {LOWEST_PORT} to 65535")),
        Some(p) if in_use(p) => Err(format!(
            "port {p} on 127.0.0.1 is in use; Ferris IDEA does not touch a server it did not start"
        )),
        Some(p) => Ok(p),
        None => TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .map_err(|e| format!("no free port on 127.0.0.1: {e}")),
    }
}

/// The plan of `request` with the program found on `path` (behaviours 19–22).
pub fn plan(request: &StartRequest, path: Option<&OsStr>) -> Result<Plan, String> {
    let program = find_program(request.kind, request.program.as_deref(), path)?;
    let model = check_model(request.kind, request.model.as_deref())?;
    let port = choose_port(request.port)?;
    Ok(plan_with(request.kind, program, model, port))
}

/// The name a llama.cpp server gives `model` toward clients: its file stem (behaviour 32).
pub fn model_alias(model: &Path) -> String {
    model
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The arguments and environment of a server of `kind` (behaviour 19): loopback only, nothing
/// that fetches a model; a llama.cpp server gets its alias and a new API key (behaviours 30, 32).
pub fn plan_with(kind: ServerKind, program: PathBuf, model: Option<PathBuf>, port: u16) -> Plan {
    let api_key = (kind == ServerKind::Llamacpp).then(ApiKey::new);
    let (args, env) = match kind {
        ServerKind::Ollama => (
            vec!["serve".to_owned()],
            vec![("OLLAMA_HOST".to_owned(), format!("127.0.0.1:{port}"))],
        ),
        ServerKind::Llamacpp => (
            vec![
                "-m".to_owned(),
                model
                    .as_deref()
                    .map(|m| m.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                "--alias".to_owned(),
                model.as_deref().map(model_alias).unwrap_or_default(),
                "--host".to_owned(),
                "127.0.0.1".to_owned(),
                "--port".to_owned(),
                port.to_string(),
            ],
            Vec::new(),
        ),
    };
    Plan {
        kind,
        program,
        args,
        env,
        port,
        model,
        api_key,
    }
}

/// The command of `plan` (behaviour 23): its own process group, standard input closed, output
/// dropped, error output piped for the tail; inherited settings removed and the key set in the
/// environment, never in the arguments (behaviour 30).
pub fn command(plan: &Plan) -> Command {
    let mut cmd = Command::new(&plan.program);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(|n| plan.kind.drops_inherited(n)) {
            cmd.env_remove(name);
        }
    }
    if let Some(key) = &plan.api_key {
        cmd.env(LLAMA_KEY_VAR, key.expose());
    }
    cmd.args(&plan.args)
        .envs(plan.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        cmd.process_group(0);
    }
    cmd
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Starts the server of `plan` and waits until it answers its health request (behaviours 23–25,
/// 31). A server that ends first or does not listen within `ready_within` fails the start; one
/// that does not listen in time is stopped. One that listens but is not ready in time keeps
/// running and is answered as `loading`.
pub fn start(plan: &Plan, ready_within: Option<Duration>) -> Result<ServerInfo, String> {
    let wait = ready_within.unwrap_or(DEFAULT_READY);
    if wait.is_zero() || wait > MAX_READY {
        return Err(format!(
            "the wait for the server is 1 to {} seconds",
            MAX_READY.as_secs()
        ));
    }
    let id = {
        let mut list = servers();
        let running = list
            .iter_mut()
            .map(Owned::refresh)
            .filter(|s| s.state != "exited")
            .count();
        if running >= MAX_RUNNING {
            return Err(format!(
                "{MAX_RUNNING} started servers run already; stop one first"
            ));
        }
        let mut child = crate::spawn::spawn(&mut command(plan))
            .map_err(|e| format!("{} did not start: {e}", plan.program.display()))?;
        let tail = Arc::new(Mutex::new(Vec::new()));
        if let Some(mut stderr) = child.stderr.take() {
            let kept = Arc::clone(&tail);
            let _ = std::thread::Builder::new()
                .name("model-server-stderr".into())
                .spawn(move || {
                    let mut buf = [0u8; 4096];
                    while let Ok(n) = stderr.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let mut t = kept.lock().unwrap_or_else(|e| e.into_inner());
                        t.extend_from_slice(&buf[..n]);
                        let over = t.len().saturating_sub(TAIL_BYTES);
                        t.drain(..over);
                    }
                });
        }
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        list.push(Owned {
            info: ServerInfo {
                id,
                kind: plan.kind,
                program: plan.program.clone(),
                args: plan.args.clone(),
                model: plan.model.clone(),
                port: plan.port,
                endpoint: format!("http://127.0.0.1:{}/v1", plan.port),
                pid: child.id(),
                started_at: unix_now(),
                state: "loading",
                exit_status: None,
                error_tail: String::new(),
                api_key: plan.api_key.clone(),
            },
            child,
            tail,
        });
        id
    };
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, plan.port));
    let until = Instant::now() + wait;
    let mut listened = false;
    loop {
        if ready(plan.kind, plan.port) {
            mark_running(id);
            return info(id).ok_or_else(|| "the server is gone".to_owned());
        }
        listened =
            listened || TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok();
        let ended = {
            let mut list = servers();
            match list.iter().position(|o| o.info.id == id) {
                Some(at) => {
                    let gone = list[at].refresh().state == "exited";
                    gone.then(|| list.remove(at))
                }
                None => return Err("the server was stopped while starting".into()),
            }
        };
        if let Some(mut ended) = ended {
            // The reader thread may still hold the last lines; give it a moment.
            std::thread::sleep(Duration::from_millis(100));
            let ended = ended.refresh();
            return Err(format!(
                "{} ended before it listened ({}): {}",
                plan.program.display(),
                ended.exit_status.unwrap_or_default(),
                ended.error_tail.trim()
            ));
        }
        if Instant::now() >= until && listened {
            // Listening but still loading (a large model): keep it, say so.
            return info(id).ok_or_else(|| "the server is gone".to_owned());
        }
        if Instant::now() >= until {
            let stopped = stop(id).ok();
            return Err(format!(
                "{} did not listen on port {} within {} s and was stopped: {}",
                plan.program.display(),
                plan.port,
                wait.as_secs(),
                stopped.map(|s| s.error_tail).unwrap_or_default().trim()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn mark_running(id: u64) {
    if let Some(o) = servers().iter_mut().find(|o| o.info.id == id)
        && o.info.state == "loading"
    {
        o.info.state = "running";
    }
}

fn info(id: u64) -> Option<ServerInfo> {
    servers()
        .iter_mut()
        .find(|o| o.info.id == id)
        .map(Owned::refresh)
}

/// The started servers with their state (behaviour 25).
pub fn list() -> Vec<ServerInfo> {
    servers().iter_mut().map(Owned::refresh).collect()
}

/// The id of the started server on `port`, if one runs (or loads) there.
pub fn started_on(port: u16) -> Option<u64> {
    list()
        .into_iter()
        .find(|s| s.port == port && s.state != "exited")
        .map(|s| s.id)
}

/// The API key of the started server on 127.0.0.1:`port`, for Ferris IDEA's own requests to that
/// server only (behaviour 30).
pub fn api_key_on(port: u16) -> Option<ApiKey> {
    servers()
        .iter_mut()
        .filter(|o| o.info.port == port && o.info.state != "exited")
        .find_map(|o| o.info.api_key.clone())
}

/// Stops the started server `id` (behaviour 26): SIGTERM to its process group, SIGKILL after
/// [`STOP_GRACE`]. An unknown id is refused.
pub fn stop(id: u64) -> Result<ServerInfo, String> {
    let owned = {
        let mut list = servers();
        let at = list
            .iter()
            .position(|o| o.info.id == id)
            .ok_or_else(|| format!("no server with id {id} was started by Ferris IDEA"))?;
        list.remove(at)
    };
    let (mut ended, _) = end_all(vec![owned], STOP_GRACE);
    Ok(ended.remove(0))
}

/// Stops every started server, before Ferris IDEA quits (behaviour 27), with `grace` between
/// SIGTERM and SIGKILL. Returns how many were running.
pub fn stop_all(grace: Duration) -> usize {
    let owned: Vec<Owned> = std::mem::take(&mut *servers());
    end_all(owned, grace).1
}

/// Whether the child still runs. `None` from `try_wait` also means it is not reaped, so its
/// process id (and group id) cannot name another process yet.
fn still_running(child: &mut Child) -> bool {
    child.try_wait().is_ok_and(|s| s.is_none())
}

/// Ends `owned`; answers their last state and how many were running.
fn end_all(mut owned: Vec<Owned>, grace: Duration) -> (Vec<ServerInfo>, usize) {
    let mut running = 0;
    for o in &mut owned {
        if still_running(&mut o.child) {
            running += 1;
            #[cfg(unix)]
            signal_group(o.child.id(), nix::sys::signal::Signal::SIGTERM);
            #[cfg(not(unix))]
            let _ = o.child.kill();
        }
    }
    let until = Instant::now() + grace;
    while Instant::now() < until && owned.iter_mut().any(|o| still_running(&mut o.child)) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let ended = owned
        .into_iter()
        .map(|mut o| {
            if still_running(&mut o.child) {
                #[cfg(unix)]
                signal_group(o.child.id(), nix::sys::signal::Signal::SIGKILL);
                let _ = o.child.kill();
            }
            let _ = o.child.wait();
            o.refresh()
        })
        .collect();
    (ended, running)
}

#[cfg(unix)]
fn signal_group(pid: u32, signal: nix::sys::signal::Signal) {
    // The group was made for the child at the start, and callers check that the child is not
    // reaped yet, so its id still names this group and no other.
    if let Ok(pid) = i32::try_from(pid) {
        let _ = nix::sys::signal::killpg(nix::unistd::Pid::from_raw(pid), signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ferris-local-model-{name}-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn program_in(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        p
    }

    /// SPEC-0350 v2 AK-6: programs are found by their name only.
    #[test]
    fn programs_are_found_by_name_only() {
        let dir = temp("bin");
        let ollama = program_in(&dir, ServerKind::Ollama.program());
        let other = program_in(&dir, if cfg!(windows) { "sh.exe" } else { "sh" });
        let path = std::env::join_paths([Path::new("relative"), dir.as_path()]).unwrap();
        assert_eq!(
            find_program(ServerKind::Ollama, None, Some(&path)).unwrap(),
            ollama
        );
        let missing = find_program(ServerKind::Llamacpp, None, Some(&path)).unwrap_err();
        assert!(missing.contains("not on the PATH"), "{missing}");
        assert!(missing.contains("does not download"), "{missing}");
        assert_eq!(
            find_program(ServerKind::Ollama, Some(&ollama), None).unwrap(),
            ollama
        );
        let wrong = find_program(ServerKind::Ollama, Some(&other), None).unwrap_err();
        assert!(wrong.contains("only a program named"), "{wrong}");
        let relative = find_program(
            ServerKind::Ollama,
            Some(Path::new(ServerKind::Ollama.program())),
            None,
        )
        .unwrap_err();
        assert!(relative.contains("absolute"), "{relative}");
        let gone = dir.join("sub").join(ServerKind::Llamacpp.program());
        assert!(
            find_program(ServerKind::Llamacpp, Some(&gone), None)
                .unwrap_err()
                .contains("no program")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// SPEC-0350 v2 AK-6: the model and the port are checked.
    #[test]
    fn models_and_ports_are_checked() {
        let dir = temp("model");
        let gguf = dir.join("tiny.gguf");
        std::fs::write(&gguf, b"GGUF").unwrap();
        let bin = dir.join("tiny.bin");
        std::fs::write(&bin, b"x").unwrap();
        assert_eq!(
            check_model(ServerKind::Llamacpp, Some(&gguf)).unwrap(),
            Some(gguf.clone())
        );
        assert_eq!(check_model(ServerKind::Ollama, None).unwrap(), None);
        assert!(check_model(ServerKind::Ollama, Some(&gguf)).is_err());
        assert!(check_model(ServerKind::Llamacpp, None).is_err());
        assert!(check_model(ServerKind::Llamacpp, Some(&bin)).is_err());
        assert!(check_model(ServerKind::Llamacpp, Some(&dir.join("gone.gguf"))).is_err());
        assert!(check_model(ServerKind::Llamacpp, Some(Path::new("tiny.gguf"))).is_err());
        assert!(check_model(ServerKind::Llamacpp, Some(&dir)).is_err());
        let comma = dir.join("a,b.gguf");
        std::fs::write(&comma, b"GGUF").unwrap();
        assert!(check_model(ServerKind::Llamacpp, Some(&comma)).is_err());

        let free = choose_port(None).unwrap();
        assert!(free > 0);
        assert!(choose_port(Some(80)).unwrap_err().contains("1024"));
        let busy = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let busy_port = busy.local_addr().unwrap().port();
        assert!(choose_port(Some(busy_port)).unwrap_err().contains("in use"));
        drop(busy);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// SPEC-0350 v2 AK-6: both kinds listen on 127.0.0.1 only and get nothing else.
    #[test]
    fn the_command_listens_on_loopback_only() {
        let ollama = plan_with(ServerKind::Ollama, PathBuf::from("/x/ollama"), None, 41000);
        assert_eq!(ollama.args, ["serve"]);
        assert_eq!(
            ollama.env,
            [("OLLAMA_HOST".to_owned(), "127.0.0.1:41000".to_owned())]
        );
        let model = PathBuf::from("/m/tiny.gguf");
        let llama = plan_with(
            ServerKind::Llamacpp,
            PathBuf::from("/x/llama-server"),
            Some(model),
            41001,
        );
        assert_eq!(
            llama.args,
            [
                "-m",
                "/m/tiny.gguf",
                "--alias",
                "tiny",
                "--host",
                "127.0.0.1",
                "--port",
                "41001"
            ]
        );
        assert!(llama.env.is_empty());
        assert!(ollama.api_key.is_none());
        let key = llama.api_key.clone().unwrap();
        assert_eq!(key.expose().len(), 64);
        assert_ne!(
            Some(&key),
            plan_with(
                ServerKind::Llamacpp,
                PathBuf::from("/x/llama-server"),
                Some(PathBuf::from("/m/tiny.gguf")),
                41002
            )
            .api_key
            .as_ref()
        );
        // The key is in the environment only: not in the arguments, Debug or the answer.
        let cmd = command(&llama);
        let args: Vec<&OsStr> = cmd.get_args().collect();
        assert_eq!(args.len(), 8);
        assert!(args.iter().all(|a| *a != OsStr::new(key.expose())));
        let envs: Vec<(&OsStr, Option<&OsStr>)> = cmd.get_envs().collect();
        assert!(envs.contains(&(OsStr::new(LLAMA_KEY_VAR), Some(OsStr::new(key.expose())))));
        assert!(!format!("{llama:?}").contains(key.expose()));
        assert!(
            !serde_json::to_string(&llama)
                .unwrap()
                .contains(key.expose())
        );
        // Inherited settings that could open the servers are removed.
        assert!(ServerKind::Llamacpp.drops_inherited("LLAMA_ARG_TOOLS"));
        assert!(ServerKind::Llamacpp.drops_inherited("LLAMA_ARG_CORS_ORIGINS"));
        assert!(!ServerKind::Llamacpp.drops_inherited("PATH"));
        assert!(ServerKind::Ollama.drops_inherited("OLLAMA_ORIGINS"));
        assert!(!ServerKind::Ollama.drops_inherited("OLLAMA_MODELS"));
        assert_eq!(ServerKind::Llamacpp.health_path(), "/health");
        assert_eq!(ServerKind::Ollama.health_path(), "/api/version");
        assert_eq!(ServerKind::named("ollama"), Some(ServerKind::Ollama));
        assert_eq!(ServerKind::named("openai"), None);
        assert!(stop(u64::MAX).unwrap_err().contains("no server"));
    }
}
