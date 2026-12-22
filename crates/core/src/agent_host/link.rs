//! The one-time start link of a hosted agent (`SPEC-0349` v3 behaviours 3b–3e): the host that
//! starts an agent with Ferris IDEA's MCP server opens one Unix socket for it, in a folder of its
//! own (0700) outside every root of the agent's sandbox, and gives the agent's sandbox exactly the
//! right to connect to it (`SPEC-0347` behaviour 9d). The server inside the agent connects once
//! at its start; the host takes that one connection, removes the socket at once, and keeps the
//! link only when the peer is the same user and a process below that agent's own process. Through
//! the link the conductor's host decides every start, with the agent's hosted id as the caller,
//! so its depth, its count and its budget share hold.
//!
//! The socket's path, the peer's process number and the agent's process number go into no answer
//! and no log line: a refusal names only what failed.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::{Value, json};

/// The argument that names the link's socket to the server the host offers.
pub const LINK_FLAG: &str = "--link";

/// Longest line of the link, request or answer.
pub const MAX_LINE: usize = 256 * 1024;

/// The tools a hosted agent's server passes through the link: those of a conductor, never the
/// answer to a permission request (`SPEC-0349` D1).
pub const LINKED_TOOLS: [&str; 4] = [
    "agent_host_start",
    "agent_host_prompt",
    "agent_host_read",
    "agent_host_stop",
];

/// How often the host looks whether the agent still runs while no connection came.
const POLL: Duration = Duration::from_millis(50);

/// How long the server waits for the host's answer to its connection.
const GREETING: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------------------------
// The host's side
// ---------------------------------------------------------------------------------------------

/// A socket opened for one hosted agent, not yet taken; dropping it removes socket and folder.
#[cfg(unix)]
pub struct Listener {
    dir: PathBuf,
    path: PathBuf,
    listener: Option<UnixListener>,
}

/// What became of the one connection.
#[cfg(unix)]
pub enum Taken {
    /// The peer passed every check: the link to serve.
    Linked(UnixStream),
    /// A connection came and was refused, for the reason given (no path, no process number).
    Refused(String),
    /// The agent ended before its server connected.
    Ended,
}

#[cfg(unix)]
impl Listener {
    /// Opens the socket in a new folder `fi-l-<random>` (0700) of the system's temporary folder,
    /// resolved; the socket itself is the owner's alone (0600).
    pub fn open() -> Result<Self, String> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        let base = std::fs::canonicalize(std::env::temp_dir())
            .map_err(|e| format!("the temporary folder cannot be resolved: {}", e.kind()))?;
        let mut r = [0u8; 8];
        getrandom::fill(&mut r).map_err(|_| "the system's random source is not available")?;
        let name: String = r.iter().map(|b| format!("{b:02x}")).collect();
        let dir = base.join(format!("fi-l-{name}"));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("the link's folder cannot be made: {}", e.kind()))?;
        let path = dir.join("s");
        let mut made = Self {
            dir,
            path,
            listener: None,
        };
        let listener = UnixListener::bind(&made.path)
            .map_err(|e| format!("the link's socket cannot be made: {}", e.kind()))?;
        std::fs::set_permissions(&made.path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("the link's socket cannot be closed to others: {}", e.kind()))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("the link's socket cannot wait: {}", e.kind()))?;
        made.listener = Some(listener);
        Ok(made)
    }

    /// The socket's resolved path, for the agent's sandbox and its server's arguments only.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Waits for the one connection while `alive()`, removes socket and folder the moment it comes
    /// (or the agent ends), then checks the peer: the same user, and a process below `agent_pid`
    /// in a parent chain of at most 32 that can be read to its end; anything unreadable refuses.
    pub fn take(mut self, agent_pid: u32, alive: impl Fn() -> bool) -> Taken {
        let Some(listener) = self.listener.take() else {
            return Taken::Ended;
        };
        let stream = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if !alive() {
                        return Taken::Ended;
                    }
                    std::thread::sleep(POLL);
                }
                Err(e) => return Taken::Refused(format!("the connection failed: {}", e.kind())),
            }
        };
        // Taken once: nobody can connect again, whatever the checks find.
        drop(listener);
        self.remove();
        match check_peer(&stream, agent_pid) {
            Ok(()) => {
                if stream.set_nonblocking(false).is_err() {
                    return Taken::Refused("the link cannot be read".into());
                }
                let mut s = &stream;
                if writeln!(s, "{}", json!({"linked": true})).is_err() {
                    return Taken::Refused("the link closed at once".into());
                }
                Taken::Linked(stream)
            }
            Err(why) => {
                let _ = stream.set_nonblocking(false);
                let mut s = &stream;
                let _ = writeln!(s, "{}", json!({"refused": why}));
                Taken::Refused(why)
            }
        }
    }

    fn remove(&self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir(&self.dir);
    }
}

#[cfg(unix)]
impl Drop for Listener {
    fn drop(&mut self) {
        self.remove();
    }
}

/// The peer of `stream` is this user and a process below `agent_pid`.
#[cfg(unix)]
fn check_peer(stream: &UnixStream, agent_pid: u32) -> Result<(), String> {
    let (uid, pid) = peer(stream)?;
    if uid != nix::unistd::getuid().as_raw() {
        return Err("the connection came from another user".into());
    }
    let listed = Command::new("/bin/ps")
        .args(["-A", "-o", "pid=,ppid="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("processes cannot be listed: {}", e.kind()))?;
    if !listed.status.success() {
        return Err("processes cannot be listed".into());
    }
    let below = super::nested::ancestor_in(
        &String::from_utf8_lossy(&listed.stdout),
        pid,
        &HashSet::from([agent_pid]),
    )?;
    if below {
        Ok(())
    } else {
        Err("the connection came from a process outside the agent".into())
    }
}

/// The peer's user and process number, as the kernel gives them.
#[cfg(target_os = "macos")]
fn peer(stream: &UnixStream) -> Result<(u32, u32), String> {
    use nix::sys::socket::{getsockopt, sockopt::LocalPeerPid};
    let (uid, _) = nix::unistd::getpeereid(stream).map_err(|_| "the peer's user is unknown")?;
    let pid = getsockopt(stream, LocalPeerPid).map_err(|_| "the peer's process is unknown")?;
    let pid = u32::try_from(pid).map_err(|_| "the peer's process is unknown")?;
    Ok((uid.as_raw(), pid))
}

#[cfg(target_os = "linux")]
fn peer(stream: &UnixStream) -> Result<(u32, u32), String> {
    use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
    let c = getsockopt(stream, PeerCredentials).map_err(|_| "the peer is unknown")?;
    let pid = u32::try_from(c.pid()).map_err(|_| "the peer's process is unknown")?;
    Ok((c.uid(), pid))
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn peer(_: &UnixStream) -> Result<(u32, u32), String> {
    Err("this system does not name a socket's peer".into())
}

/// Off Unix there is no link yet: the socket and the check of its peer need a named pipe with an
/// owner-only descriptor (ADR-0036 decision 3.3). [`Listener::open`] refuses, so an agent that
/// would need the link is not started, and no value of this type exists.
#[cfg(not(unix))]
pub enum Listener {}

/// What became of the one connection; see [`Listener`] off Unix.
#[cfg(not(unix))]
pub enum Taken {
    /// Never: there is no link.
    Linked(std::convert::Infallible),
    /// As on Unix.
    Refused(String),
    /// As on Unix.
    Ended,
}

#[cfg(not(unix))]
impl Listener {
    /// Refuses.
    pub fn open() -> Result<Self, String> {
        Err("the link to its conductor is not available on this system yet".into())
    }

    /// Never called: no value exists.
    pub fn path(&self) -> &Path {
        match *self {}
    }

    /// Never called: no value exists.
    pub fn take(self, _agent_pid: u32, _alive: impl Fn() -> bool) -> Taken {
        match self {}
    }
}

/// Never called: no link exists off Unix.
#[cfg(not(unix))]
pub fn serve(
    link: std::convert::Infallible,
    _handle: impl FnMut(&str, Value) -> Result<Value, String>,
) {
    match link {}
}

/// Serves a link until it closes: each line a request `{"tool", "arguments"}`, answered by
/// `handle` as `{"ok": …}` or `{"error": …}`. A tool outside [`LINKED_TOOLS`], a line that is
/// not such a request or one too long is answered with an error; a line too long ends the link.
#[cfg(unix)]
pub fn serve(stream: UnixStream, mut handle: impl FnMut(&str, Value) -> Result<Value, String>) {
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    let mut lines = BufReader::new(stream);
    loop {
        let mut line = String::new();
        match (&mut lines).take(MAX_LINE as u64 + 1).read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let too_long = line.len() > MAX_LINE;
        let answer = if too_long {
            json!({"error": "refused: the request is longer than the link takes"})
        } else {
            match request(&line) {
                Ok((tool, arguments)) => match handle(&tool, arguments) {
                    Ok(v) => json!({"ok": v}),
                    Err(e) => json!({"error": e}),
                },
                Err(e) => json!({"error": e}),
            }
        };
        if writeln!(out, "{answer}").is_err() || too_long {
            return;
        }
    }
}

/// The tool and arguments of one request line.
pub fn request(line: &str) -> Result<(String, Value), String> {
    let v: Value = serde_json::from_str(line.trim_end())
        .map_err(|_| "refused: the request is not JSON".to_owned())?;
    let tool = v["tool"].as_str().unwrap_or_default();
    if !LINKED_TOOLS.contains(&tool) {
        return Err(format!(
            "refused: `{tool}` is not passed to the conductor's host (SPEC-0349 behaviour 3c)"
        ));
    }
    let arguments = match v.get("arguments") {
        None => json!({}),
        Some(a) if a.is_object() => a.clone(),
        Some(_) => return Err("refused: the arguments are not an object".into()),
    };
    Ok((tool.to_owned(), arguments))
}

/// Gives the plan's Ferris IDEA server the link: the sandbox may connect to `socket` and the
/// server's arguments name it. A plan without that server gets nothing.
pub fn offer(plan: &mut super::SpawnPlan, socket: &Path) -> bool {
    let Some(server) = plan
        .mcp_servers
        .iter_mut()
        .find(|s| s["name"] == "ferris-idea")
    else {
        return false;
    };
    let Some(args) = server["args"].as_array_mut() else {
        return false;
    };
    args.push(json!(LINK_FLAG));
    args.push(json!(socket));
    plan.sandbox.connect_socket = Some(socket.to_path_buf());
    true
}

// ---------------------------------------------------------------------------------------------
// The server's side, inside the agent
// ---------------------------------------------------------------------------------------------

#[cfg(unix)]
static LINK: OnceLock<Mutex<BufReader<UnixStream>>> = OnceLock::new();

/// Connects this process's server to its conductor's host, once, at its start. On any failure
/// (the socket is gone, the host refused the peer, no answer) the process starts nothing for the
/// rest of its life: every start is refused with the reason (behaviour 3e).
pub fn connect(socket: &Path) {
    if let Err(why) = try_connect(socket) {
        super::nested::refuse_starts(format!(
            "refused: this agent cannot delegate for the rest of its session: the link to its conductor's host {why} (SPEC-0349 behaviour 3e)"
        ));
    }
}

#[cfg(unix)]
fn try_connect(socket: &Path) -> Result<(), String> {
    let stream =
        UnixStream::connect(socket).map_err(|e| format!("cannot be opened ({})", e.kind()))?;
    stream
        .set_read_timeout(Some(GREETING))
        .map_err(|_| "cannot be read".to_owned())?;
    let mut lines = BufReader::new(stream);
    let mut first = String::new();
    (&mut lines)
        .take(MAX_LINE as u64)
        .read_line(&mut first)
        .map_err(|e| format!("gave no answer ({})", e.kind()))?;
    let greeting: Value =
        serde_json::from_str(first.trim_end()).map_err(|_| "answered no greeting".to_owned())?;
    if let Some(why) = greeting["refused"].as_str() {
        return Err(format!("was refused: {why}"));
    }
    if greeting["linked"] != true {
        return Err("answered no greeting".into());
    }
    lines
        .get_ref()
        .set_read_timeout(None)
        .map_err(|_| "cannot be read".to_owned())?;
    LINK.set(Mutex::new(lines))
        .map_err(|_| "was opened twice".to_owned())
}

#[cfg(not(unix))]
fn try_connect(_: &Path) -> Result<(), String> {
    Err("is not available on this system".into())
}

/// Whether this process's server is linked to its conductor's host.
pub fn linked() -> bool {
    #[cfg(unix)]
    {
        LINK.get().is_some()
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Passes one call to the conductor's host and answers its answer; one call at a time. A link
/// that broke stays broken: every later call is refused.
pub fn call(tool: &str, arguments: Value) -> Result<Value, String> {
    #[cfg(unix)]
    {
        let link = LINK
            .get()
            .ok_or("refused: this server has no link to a conductor's host")?;
        let mut link = link.lock().unwrap_or_else(|e| e.into_inner());
        let line = json!({"tool": tool, "arguments": arguments}).to_string();
        let broken =
            || "refused: the link to the conductor's host is gone (SPEC-0349 behaviour 3e)";
        if line.len() > MAX_LINE {
            return Err("refused: the request is longer than the link takes".into());
        }
        writeln!(link.get_mut(), "{line}").map_err(|_| broken())?;
        let mut answer = String::new();
        match (&mut *link)
            .take(MAX_LINE as u64 + 1)
            .read_line(&mut answer)
        {
            Ok(n) if n > 0 && answer.len() <= MAX_LINE => {}
            _ => return Err(broken().into()),
        }
        let v: Value = serde_json::from_str(answer.trim_end()).map_err(|_| broken())?;
        match (v.get("ok"), v["error"].as_str()) {
            (Some(ok), None) => Ok(ok.clone()),
            (None, Some(e)) => Err(e.to_owned()),
            _ => Err(broken().into()),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (tool, arguments);
        Err("refused: this server has no link to a conductor's host".into())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// The variable that makes [`link_client`] a client of the socket it names.
    const CLIENT: &str = "FERRIS_IDEA_TEST_LINK_CLIENT";

    /// Not a test of its own: run by [`wait_for`] in a child process of the test, it connects to
    /// the socket named by [`CLIENT`] the way the server does and prints the host's first line.
    #[test]
    fn link_client() {
        let Some(path) = std::env::var_os(CLIENT) else {
            return;
        };
        let s = UnixStream::connect(path).unwrap();
        let mut first = String::new();
        BufReader::new(s).read_line(&mut first).unwrap();
        println!("LINE {}", first.trim_end());
    }

    /// Starts [`link_client`] for `path` as a child of the test's own process.
    fn wait_for(path: &Path) -> std::process::Child {
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "agent_host::link::tests::link_client",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CLIENT, path)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// The host's first line as the client printed it.
    fn output(child: std::process::Child) -> String {
        let out = String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).into_owned();
        out.lines()
            .find_map(|l| l.split_once("LINE ").map(|(_, rest)| rest))
            .unwrap_or_default()
            .to_owned()
    }

    /// SPEC-0349 v3 AK-1c: a process below the agent's process is linked; the socket and its
    /// folder are gone at once, so a second connection (a replay) finds nothing.
    #[test]
    fn a_process_below_the_agent_is_linked_once_and_a_replay_finds_no_socket() {
        let l = Listener::open().unwrap();
        let path = l.path().to_path_buf();
        let dir = path.parent().unwrap().to_path_buf();
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir), 0o700);
            assert_eq!(mode(&path), 0o600);
        }
        let child = wait_for(&path);
        // The test's own process stands for the agent: the connecting process is its child.
        let taken = l.take(std::process::id(), || true);
        assert!(matches!(taken, Taken::Linked(_)), "linked");
        assert_eq!(output(child).trim(), r#"{"linked":true}"#);
        assert!(!path.exists() && !dir.exists(), "taken once, then removed");
        assert!(
            UnixStream::connect(&path).is_err(),
            "a replay finds no socket"
        );
    }

    /// SPEC-0349 v3 AK-1d: a process outside the agent is refused, with a reason that names
    /// neither the socket nor a process number, and the socket is gone after it.
    #[test]
    fn a_process_outside_the_agent_is_refused_and_the_socket_is_gone() {
        let mut other = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let l = Listener::open().unwrap();
        let path = l.path().to_path_buf();
        let child = wait_for(&path);
        let Taken::Refused(why) = l.take(other.id(), || true) else {
            panic!("refused");
        };
        let _ = other.kill();
        let _ = other.wait();
        let told = output(child);
        assert!(why.contains("outside the agent"), "{why}");
        assert!(told.contains("outside the agent"), "{told}");
        for secret in [
            path.display().to_string(),
            other.id().to_string(),
            std::process::id().to_string(),
        ] {
            assert!(!why.contains(&secret) && !told.contains(&secret), "{why}");
        }
        assert!(!path.exists());
        assert!(UnixStream::connect(&path).is_err());
    }

    /// The agent ended before its server connected: nothing is taken and the socket is gone.
    #[test]
    fn an_agent_that_ends_first_leaves_no_socket() {
        let l = Listener::open().unwrap();
        let path = l.path().to_path_buf();
        assert!(matches!(l.take(std::process::id(), || false), Taken::Ended));
        assert!(!path.exists() && !path.parent().unwrap().exists());
    }

    /// Only a conductor's tools pass; anything else is refused before the host sees it.
    #[test]
    fn only_a_conductors_tools_pass_the_link() {
        for tool in LINKED_TOOLS {
            let (t, a) = request(&format!("{{\"tool\":\"{tool}\"}}")).unwrap();
            assert_eq!((t.as_str(), a), (tool, json!({})));
        }
        for line in [
            r#"{"tool":"agent_host_respond","arguments":{}}"#,
            r#"{"tool":"vault_read"}"#,
            r#"{"tool":"agent_host_start","arguments":[]}"#,
            "not json",
        ] {
            assert!(request(line).unwrap_err().starts_with("refused:"), "{line}");
        }
    }

    /// A served link answers each request through the handler and refuses others.
    #[test]
    fn a_served_link_answers_each_request() {
        let (a, b) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            serve(a, |tool, args| {
                if args["fail"] == true {
                    Err("refused: no".into())
                } else {
                    Ok(json!({"tool": tool}))
                }
            })
        });
        let mut r = BufReader::new(b.try_clone().unwrap());
        let mut w = b;
        let mut ask = |line: &str| {
            writeln!(w, "{line}").unwrap();
            let mut s = String::new();
            r.read_line(&mut s).unwrap();
            serde_json::from_str::<Value>(&s).unwrap()
        };
        assert_eq!(
            ask(r#"{"tool":"agent_host_read","arguments":{"id":"x"}}"#),
            json!({"ok": {"tool": "agent_host_read"}})
        );
        assert_eq!(
            ask(r#"{"tool":"agent_host_stop","arguments":{"fail":true}}"#),
            json!({"error": "refused: no"})
        );
        assert!(
            ask(r#"{"tool":"agent_host_respond"}"#)["error"]
                .as_str()
                .unwrap()
                .starts_with("refused:")
        );
        drop(ask);
        drop(w);
        drop(r);
        server.join().unwrap();
    }
}
