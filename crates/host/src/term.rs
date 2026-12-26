//! `term.*` (`SPEC-0318` behaviours 17–20): pseudo terminals on the host. The shell's output goes
//! to the window on a stream with credit, keystrokes come back on the same stream; a terminal
//! outlives a broken connection and keeps its last 1 MiB of output for `term.attach`. No `ssh`
//! process is started for it. In a project room the owner may share a terminal with the other
//! members, read-only or for typing by those with the `run` right (`SPEC-0323` v11 behaviour 71).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use ferris_idea_session::{
    Backend, Call, ErrorCode, Right, RpcError, SessionHandle, StreamIn, StreamOut,
};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde_json::{Value, json};

use crate::device_runs::{COMPUTER, Device};
use crate::ring::Output;
use crate::{HostOptions, Whose, add, internal, invalid, text};

/// Input chunks queued per terminal before the window's stream waits (`ADR-0026` §9).
const INPUT_QUEUE: usize = 256;

struct Term {
    owner: String,
    /// The paired device that opened it, in the window's backend.
    device: Option<Device>,
    /// The window ended a device's terminal.
    ended_at_computer: AtomicBool,
    cwd: String,
    master: Mutex<Box<dyn MasterPty + Send>>,
    input: mpsc::SyncSender<Vec<u8>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    output: Output,
    size: Mutex<(u16, u16)>,
    exit: Mutex<Option<i32>>,
    pid: Option<u32>,
    /// [`HostOptions::end_jobs`].
    #[cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "needs /proc"))]
    end_jobs: bool,
    /// How the owner shares it with the room: `off`, `read` or `write`. Whatever another member
    /// gets or types depends on it, so both happen under this lock (`SPEC-0323` v18 behaviour 71).
    mode: Mutex<&'static str>,
}

/// Ends every process of the terminal's session `sid`: a job the shell put in the background has
/// a process group of its own. A program that left the session on purpose (`setsid`) is not found.
#[cfg(target_os = "linux")]
fn end_session(sid: i32) {
    // A process may start another one while it is looked for.
    for _ in 0..10 {
        let mut found = false;
        for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let pid = entry.file_name().to_str().and_then(|n| n.parse().ok());
            let stat = std::fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
            // After the name in brackets: state, parent, process group, session.
            let mut fields = stat.rsplit(')').next().unwrap_or("").split_whitespace();
            let state = fields.next();
            let session = fields.nth(2).and_then(|s| s.parse::<i32>().ok());
            if let Some(pid) = pid
                && session == Some(sid)
                && state != Some("Z")
            {
                found = true;
                let _ = nix::sys::signal::kill(
                    nix::unistd::Pid::from_raw(pid),
                    nix::sys::signal::Signal::SIGKILL,
                );
            }
        }
        if !found {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

impl Term {
    fn kill(&self) {
        #[cfg(unix)]
        if let Some(pid) = self.pid.and_then(|p| i32::try_from(p).ok()) {
            // The shell leads its own session and process group (the PTY's).
            let group = nix::unistd::Pid::from_raw(pid);
            let _ = nix::sys::signal::killpg(group, nix::sys::signal::Signal::SIGHUP);
            // A second for the shell's own hang-up handling, as a closed terminal gives it.
            let t0 = std::time::Instant::now();
            while t0.elapsed() < std::time::Duration::from_secs(1)
                && self.exit.lock().is_ok_and(|e| e.is_none())
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let _ = nix::sys::signal::killpg(group, nix::sys::signal::Signal::SIGKILL);
            #[cfg(target_os = "linux")]
            if self.end_jobs {
                end_session(pid);
            }
        }
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }

    /// Whether a program has the terminal, not the shell waiting for a command.
    fn runs_program(&self) -> bool {
        #[cfg(unix)]
        {
            let front = self
                .master
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .process_group_leader();
            let shell = self.pid.and_then(|p| i32::try_from(p).ok());
            self.exit.lock().is_ok_and(|e| e.is_none())
                && front.is_some_and(|g| g > 0 && Some(g) != shell)
        }
        #[cfg(not(unix))]
        false
    }

    fn describe(&self, id: &str) -> Value {
        let (cols, rows) = *self.size.lock().unwrap_or_else(|e| e.into_inner());
        let exit = *self.exit.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "term": id, "cwd": self.cwd, "cols": cols, "rows": rows,
            "running": exit.is_none(), "exit_code": exit,
            "program": self.runs_program(),
        })
    }
}

#[derive(Default)]
struct Terms {
    map: Mutex<HashMap<String, Arc<Term>>>,
    next: AtomicU64,
}

impl Term {
    fn mode(&self) -> &'static str {
        *self.mode.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes how the terminal is shared. When this returns with `off`, no other member watches:
    /// who watched is closed, and who is just joining is refused by [`Term::watch`].
    fn set_mode(&self, mode: &'static str) {
        let mut now = self.mode.lock().unwrap_or_else(|e| e.into_inner());
        *now = mode;
        if mode == "off" {
            self.output.unwatch("unshared");
        }
    }

    /// Sends the output from `from` to another member; the offset it starts at, or `None` (and
    /// the stream closed) when the terminal is not shared any more.
    fn watch(&self, out: StreamOut, from: Option<u64>) -> Option<u64> {
        let now = self.mode.lock().unwrap_or_else(|e| e.into_inner());
        if *now == "off" {
            drop(now);
            out.close("unshared");
            return None;
        }
        let start = self.output.start_for(from);
        self.output.watch(out, start);
        Some(start)
    }

    /// Hands what another member typed to the shell while the owner allows typing and the
    /// member's role grants `run`; dropped otherwise. Neither unsharing nor a change of the role
    /// comes between the check and the hand-over (`SPEC-0323` v18 behaviour 71, v23 behaviour
    /// 99). A full queue is waited for without the locks, so the owner can always do both.
    fn typed(&self, session: &SessionHandle, mut bytes: Vec<u8>) {
        loop {
            let Some(b) = session.backend_now() else {
                return;
            };
            {
                let now = self.mode.lock().unwrap_or_else(|e| e.into_inner());
                if *now != "write" {
                    return;
                }
                let (mut chunk, mut full) = (Some(bytes), None);
                b.while_granted(session.id(), Right::Run, &mut || {
                    if let Some(c) = chunk.take()
                        && let Err(mpsc::TrySendError::Full(back)) = self.input.try_send(c)
                    {
                        full = Some(back);
                    }
                });
                let Some(back) = full else {
                    return;
                };
                bytes = back;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

/// Where a member's request has passed its first checks and has not reached the terminal's lock
/// yet; a test lets the owner act at exactly this point.
#[cfg(test)]
static BEFORE_LOCK: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

/// How many typed chunks of members have been handed over or dropped after their first checks.
#[cfg(test)]
static HANDED_OVER: AtomicU64 = AtomicU64::new(0);

fn before_lock() {
    #[cfg(test)]
    {
        let act = BEFORE_LOCK.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(act) = act {
            act();
        }
    }
}

fn missing(id: &str) -> RpcError {
    RpcError::new(ErrorCode::NotFound, format!("no terminal {id}"))
}

fn not_own(id: &str) -> RpcError {
    RpcError::new(
        ErrorCode::NotGranted,
        format!("terminal {id} is another person's"),
    )
}

impl Terms {
    /// The caller's own terminal of the call.
    fn get(&self, call: &Call) -> Result<(String, Arc<Term>), RpcError> {
        match self.get_any(call)? {
            (id, t, Whose::Own) => Ok((id, t)),
            (id, _, Whose::Device(_)) => Err(RpcError::new(
                ErrorCode::NotGranted,
                format!("terminal {id} is a paired device's; the computer only watches or ends it"),
            )),
            (id, ..) => Err(not_own(&id)),
        }
    }

    /// The terminal of the call: the caller's own, or another room member's that is shared.
    fn get_any(&self, call: &Call) -> Result<(String, Arc<Term>, Whose), RpcError> {
        let id = text(&call.params, "term")?.to_owned();
        let t = self
            .map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
            .ok_or_else(|| missing(&id))?;
        let whose = crate::device_runs::whose(call, &t.owner, t.device.as_ref(), "terminal", &id)?;
        if matches!(whose, Whose::Member(_)) && t.mode() == "off" {
            return Err(missing(&id));
        }
        Ok((id, t, whose))
    }
}

fn size(params: &Value) -> Result<(u16, u16), RpcError> {
    let get = |k: &str, default: u64| {
        let n = params[k].as_u64().unwrap_or(default);
        if (1..=1000).contains(&n) {
            Ok(n as u16)
        } else {
            Err(invalid(format!("`{k}` must be between 1 and 1000")))
        }
    };
    Ok((get("cols", 80)?, get("rows", 24)?))
}

/// `[A-Z_][A-Z0-9_]*`, the variable names a window may set (behaviour 17).
pub fn valid_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_uppercase() || c == '_')
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Joins a new stream to `term`: the output from `from` (or everything kept) first, then
/// everything new; keystrokes from the window. Returns the stream and the offset it starts at.
fn attach(
    session: &SessionHandle,
    term: &Arc<Term>,
    from: Option<u64>,
) -> Result<(u32, u64), RpcError> {
    let out = session.open_stream().ok_or_else(|| {
        RpcError::new(ErrorCode::Unavailable, "the session has no connection now")
    })?;
    let id = out.id();
    let input = term.input.clone();
    session.on_input(
        id,
        Arc::new(move |i| {
            if let StreamIn::Data(bytes) = i {
                let _ = input.send(bytes);
            }
        }),
    );
    let output = term.output.clone();
    let start = output.start_for(from);
    // Sending the kept output waits for credit; not on the request's thread.
    std::thread::spawn(move || output.attach(out, start));
    Ok((id, start))
}

/// Joins a read-only stream of a device's terminal for the window (`SPEC-0376` behaviour 9b):
/// nothing it sends has a way to the shell.
fn watch_device(call: &Call, term: &Term, from: Option<u64>) -> Result<(u32, u64), RpcError> {
    let out = call.session.open_stream().ok_or_else(|| {
        RpcError::new(ErrorCode::Unavailable, "the session has no connection now")
    })?;
    let stream = out.id();
    let start = term.output.start_for(from);
    term.output.watch(out, start);
    Ok((stream, start))
}

/// Joins a read-only stream of another member's shared terminal; what that member types reaches
/// the shell only while the owner allows typing and the member holds `run`, checked at every
/// chunk (`SPEC-0323` v11 behaviour 71).
fn watch(
    call: &Call,
    id: &str,
    term: &Arc<Term>,
    from: Option<u64>,
) -> Result<(u32, u64), RpcError> {
    let out = call.session.open_stream().ok_or_else(|| {
        RpcError::new(ErrorCode::Unavailable, "the session has no connection now")
    })?;
    let stream = out.id();
    before_lock();
    let start = term.watch(out, from).ok_or_else(|| missing(id))?;
    let (t, session) = (Arc::clone(term), call.session.clone());
    call.session.on_input(
        stream,
        Arc::new(move |i| {
            if let StreamIn::Data(bytes) = i
                && t.mode() == "write"
                && session.backend_now().is_some_and(|b| {
                    b.session_rights(session.id()).contains(&Right::Run)
                        && b.room_seat(session.id()).is_some()
                })
            {
                before_lock();
                t.typed(&session, bytes);
                #[cfg(test)]
                HANDED_OVER.fetch_add(1, Ordering::SeqCst);
            }
        }),
    );
    Ok((stream, start))
}

/// Tells the other members how the terminal `id` of `owner` is shared now.
fn tell_room(owner: &SessionHandle, id: &str, mode: &str) {
    if let Some(b) = owner.backend_now()
        && let Some(seat) = b.room_seat(owner.id()).filter(|s| !s.guest)
    {
        b.notify_room_members(
            "room.term",
            json!({ "term": id, "by": seat.name, "client": seat.client, "mode": mode }),
            owner.id(),
        );
    }
}

/// Binds `term.*`.
pub fn bind(backend: &Backend, options: &HostOptions) {
    let terms = Arc::new(Terms::default());
    // Another sharing begins with nothing shared (`SPEC-0323` behaviour 112).
    let t = Arc::clone(&terms);
    backend.on_room_end(Box::new(move || {
        let map = t.map.lock().unwrap_or_else(|e| e.into_inner());
        map.values().for_each(|t| t.set_mode("off"));
    }));
    let shell = options.shell.clone();
    let end_jobs = options.end_jobs;
    let t = Arc::clone(&terms);
    add(
        backend,
        "term",
        "term.open",
        Right::Run,
        true,
        move |call| {
            let root = call.root.clone();
            let cwd = ferris_idea_session::paths::check_relative(
                call.params["cwd"].as_str().unwrap_or("."),
            )?;
            let dir = crate::resolve(&root, &cwd)?;
            if !dir.is_dir() {
                return Err(invalid(format!("{cwd} is not a folder")));
            }
            let (cols, rows) = size(&call.params)?;
            let mut env = Vec::new();
            if let Some(o) = call.params["env"].as_object() {
                for (k, v) in o {
                    if !valid_env_name(k) {
                        return Err(invalid(format!(
                            "{k:?} is not a variable name of the form [A-Z_][A-Z0-9_]*"
                        )));
                    }
                    env.push((k.clone(), v.as_str().unwrap_or_default().to_owned()));
                }
            }
            let (program, args) = shell_command(
                shell.as_deref(),
                cfg!(windows),
                &|k| std::env::var_os(k),
                &|p| p.is_file(),
            );
            let pair = native_pty_system()
                .openpty(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(internal)?;
            let mut cmd = CommandBuilder::new(&program);
            // This process's variables, not the registry's (`SPEC-0321` v16 behaviour 8b).
            #[cfg(windows)]
            for (k, v) in std::env::vars_os() {
                cmd.env(k, v);
            }
            cmd.args(&args);
            // `cmd.exe` refuses a folder with the `\\?\` prefix (`SPEC-0207` v2 behaviour 3b).
            cmd.cwd(ferris_idea_core::program_path::Rules::here().working_folder(&dir));
            cmd.env("TERM", "xterm-256color");
            for (k, v) in env {
                cmd.env(k, v);
            }
            let child = pair.slave.spawn_command(cmd).map_err(internal)?;
            drop(pair.slave);
            let pid = child.process_id();
            let mut reader = pair.master.try_clone_reader().map_err(internal)?;
            let mut writer = pair.master.take_writer().map_err(internal)?;
            let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(INPUT_QUEUE);
            std::thread::spawn(move || {
                while let Ok(bytes) = rx.recv() {
                    if writer
                        .write_all(&bytes)
                        .and_then(|()| writer.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            });
            let id = format!("t{}", t.next.fetch_add(1, Ordering::SeqCst) + 1);
            let term = Arc::new(Term {
                owner: call.session.id().to_owned(),
                device: Device::of(call),
                ended_at_computer: AtomicBool::new(false),
                cwd: cwd.clone(),
                master: Mutex::new(pair.master),
                input: tx,
                child: Mutex::new(child),
                output: Output::default(),
                size: Mutex::new((cols, rows)),
                exit: Mutex::new(None),
                pid,
                end_jobs,
                mode: Mutex::new("off"),
            });
            t.map
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(id.clone(), Arc::clone(&term));
            let window = term.device.clone().zip(call.session.backend_now());
            if let Some((d, b)) = &window {
                d.tell_window(b, "term.device", json!({ "term": id, "state": "running" }));
            }
            {
                let (term, session, id) = (Arc::clone(&term), call.session.clone(), id.clone());
                std::thread::spawn(move || {
                    let mut buf = [0u8; 16 << 10];
                    while let Ok(n) = reader.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        term.output.push(&buf[..n]);
                    }
                    let code = term
                        .child
                        .lock()
                        .ok()
                        .and_then(|mut c| c.wait().ok())
                        .map(|s| s.exit_code() as i32);
                    *term.exit.lock().unwrap_or_else(|e| e.into_inner()) = Some(code.unwrap_or(-1));
                    term.output.end("exited");
                    // Nothing is left to open: it goes from the others' lists (`SPEC-0323`
                    // behaviour 114).
                    if term.mode() != "off" {
                        tell_room(&session, &id, "off");
                    }
                    let mut v = json!({ "term": id, "code": code });
                    if term.ended_at_computer.load(Ordering::SeqCst) {
                        v["closed_by"] = json!(COMPUTER);
                        session.post_notice(
                            "terminal",
                            "A terminal was ended at the computer",
                            None,
                        );
                    }
                    session.notify("term.exited", v);
                    if let Some((d, b)) = window {
                        d.tell_window(&b, "term.device", json!({ "term": id, "state": "ended" }));
                    }
                });
            }
            {
                let (t2, id2, term) = (Arc::clone(&t), id.clone(), Arc::clone(&term));
                call.session.on_end(Box::new(move || {
                    term.kill();
                    t2.map
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .remove(&id2);
                }));
            }
            let (stream, _) = attach(&call.session, &term, Some(0))?;
            Ok(json!({ "term": id, "stream": stream, "shell": program, "cwd": cwd }))
        },
    );
    let t = Arc::clone(&terms);
    add(
        backend,
        "term",
        "term.attach",
        Right::View,
        false,
        move |call| {
            let (id, term, whose) = t.get_any(call)?;
            let from = call.params["from"].as_u64();
            let (stream, start) = match whose {
                Whose::Own if !crate::holds(call, Right::Run) => {
                    return Err(RpcError::new(
                        ErrorCode::NotGranted,
                        "term.attach of an own terminal needs the right run",
                    ));
                }
                Whose::Own => attach(&call.session, &term, from)?,
                Whose::Member(_) => watch(call, &id, &term, from)?,
                Whose::Device(_) => watch_device(call, &term, from)?,
            };
            Ok(json!({ "term": id, "stream": stream, "from": start, "mode": term.mode() }))
        },
    );
    let t = Arc::clone(&terms);
    add(
        backend,
        "term",
        "term.share",
        Right::Run,
        true,
        move |call| {
            let (id, term) = t.get(call)?;
            let mode = match call.params["mode"].as_str() {
                Some("off") => "off",
                Some("read") => "read",
                Some("write") => "write",
                _ => return Err(invalid("`mode` must be off, read or write")),
            };
            term.set_mode(mode);
            tell_room(&call.session, &id, mode);
            Ok(json!({ "term": id, "mode": mode }))
        },
    );
    let t = Arc::clone(&terms);
    add(
        backend,
        "term",
        "term.resize",
        Right::Run,
        false,
        move |call| {
            let (id, term) = t.get(call)?;
            let (cols, rows) = size(&call.params)?;
            term.master
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(internal)?;
            *term.size.lock().unwrap_or_else(|e| e.into_inner()) = (cols, rows);
            Ok(json!({ "term": id, "cols": cols, "rows": rows }))
        },
    );
    let t = Arc::clone(&terms);
    add(
        backend,
        "term",
        "term.close",
        Right::Run,
        true,
        move |call| {
            let (id, term, whose) = t.get_any(call)?;
            match whose {
                Whose::Own => {}
                // The device still finds it in `term.list` with its exit code.
                Whose::Device(_) => {
                    if term.exit.lock().is_ok_and(|e| e.is_none()) {
                        term.ended_at_computer.store(true, Ordering::SeqCst);
                        term.kill();
                    }
                    return Ok(json!({ "term": id, "closed": true }));
                }
                Whose::Member(_) => return Err(not_own(&id)),
            }
            term.kill();
            t.map.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
            Ok(json!({ "term": id, "closed": true }))
        },
    );
    let t = Arc::clone(&terms);
    add(
        backend,
        "term",
        "term.list",
        Right::View,
        false,
        move |call| {
            let map = t.map.lock().unwrap_or_else(|e| e.into_inner());
            let mut list: Vec<Value> = map
                .iter()
                .filter_map(|(id, x)| {
                    let whose = crate::device_runs::whose(
                        call,
                        &x.owner,
                        x.device.as_ref(),
                        "terminal",
                        id,
                    )
                    .ok()?;
                    let mut v = x.describe(id);
                    v["mode"] = json!(x.mode());
                    // As `term.close`: closing stays the owner's, whatever a member may type.
                    v["stop"] = json!(
                        v["running"] == true
                            && !matches!(whose, Whose::Member(_))
                            && crate::holds(call, Right::Run)
                    );
                    match whose {
                        Whose::Own => v["own"] = json!(true),
                        Whose::Member(_) if x.mode() == "off" => return None,
                        Whose::Member(seat) => {
                            v["own"] = json!(false);
                            v["by"] = json!(seat.name);
                            v["client"] = json!(seat.client);
                        }
                        Whose::Device(device) => {
                            v["own"] = json!(false);
                            device.describe(&mut v);
                        }
                    }
                    Some(v)
                })
                .collect();
            list.sort_by_key(|v| v["term"].as_str().unwrap_or_default().to_owned());
            Ok(json!({ "terminals": list }))
        },
    );
}

/// The shell `term.open` starts and its arguments (`SPEC-0318` behaviour 17a): the rules live in
/// [`ferris_idea_core::host_shell::interactive`], shared with `terminal_command` (`SPEC-0207` v2).
fn shell_command(
    shell: Option<&str>,
    windows: bool,
    env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    is_file: &dyn Fn(&std::path::Path) -> bool,
) -> (String, Vec<&'static str>) {
    ferris_idea_core::host_shell::interactive(shell, windows, env, is_file)
}

#[cfg(all(test, unix))]
mod unshare_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Path;

    fn vars(list: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| {
            list.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| OsString::from(v))
        }
    }

    #[test]
    fn unix_keeps_the_setting_then_shell_then_bin_sh_as_a_login_shell() {
        let none = |_: &Path| false;
        let env = vars(&[("SHELL", "/bin/zsh")]);
        assert_eq!(
            shell_command(Some("/bin/fish"), false, &env, &none),
            ("/bin/fish".into(), vec!["-l"])
        );
        assert_eq!(
            shell_command(None, false, &env, &none),
            ("/bin/zsh".into(), vec!["-l"])
        );
        assert_eq!(
            shell_command(Some(""), false, &vars(&[]), &none),
            ("/bin/sh".into(), vec!["-l"])
        );
    }

    #[test]
    fn windows_picks_powershell_7_then_windows_powershell_then_comspec() {
        let all = |_: &Path| true;
        let env = vars(&[
            ("SHELL", "/usr/bin/bash"),
            ("PATH", "relative;C:\\Program Files\\PowerShell\\7"),
            ("SystemRoot", "C:\\Windows"),
            ("ComSpec", "C:\\Windows\\System32\\cmd.exe"),
        ]);
        // `join` uses this build's separator before the file name, so compare the parts.
        let (p, a) = shell_command(None, true, &env, &all);
        assert!(
            p.starts_with("C:\\Program Files\\PowerShell\\7") && p.ends_with("pwsh.exe"),
            "{p}"
        );
        assert_eq!(a, vec!["-NoLogo"]);
        let no_pwsh = |p: &Path| !p.to_string_lossy().ends_with("pwsh.exe");
        let (p, a) = shell_command(None, true, &env, &no_pwsh);
        assert!(
            p.starts_with("C:\\Windows") && p.ends_with("powershell.exe"),
            "{p}"
        );
        assert_eq!(a, vec!["-NoLogo"]);
        let only_cmd = |p: &Path| p.to_string_lossy().ends_with("cmd.exe");
        let (p, a) = shell_command(None, true, &env, &only_cmd);
        assert_eq!(p, "C:\\Windows\\System32\\cmd.exe");
        assert!(a.is_empty());
        let nothing = |_: &Path| false;
        let (p, _) = shell_command(None, true, &vars(&[]), &nothing);
        assert_eq!(p, "C:\\Windows\\System32\\cmd.exe");
    }

    #[test]
    fn windows_never_takes_a_relative_path_entry_or_shell() {
        let all = |_: &Path| true;
        let (p, _) = shell_command(None, true, &vars(&[("PATH", ".")]), &all);
        assert_eq!(p, "C:\\Windows\\System32\\cmd.exe");
        let (p, _) = shell_command(None, true, &vars(&[("SHELL", "/usr/bin/bash")]), &all);
        assert!(!p.contains("bash"), "{p}");
    }

    #[test]
    fn windows_settings_choose_the_arguments_by_program() {
        let none = |_: &Path| false;
        let e = vars(&[]);
        for (shell, args) in [
            ("C:\\Program Files\\Git\\bin\\bash.exe", vec!["-l"]),
            ("C:\\Tools\\PWSH.EXE", vec!["-NoLogo"]),
            ("C:\\Windows\\System32\\cmd.exe", vec![]),
            ("C:\\Windows\\System32\\wsl.exe", vec![]),
        ] {
            assert_eq!(
                shell_command(Some(shell), true, &e, &none),
                (shell.into(), args)
            );
        }
    }

    #[test]
    fn only_plain_variable_names_are_taken() {
        for ok in ["LANG", "_X", "A1_B"] {
            assert!(valid_env_name(ok), "{ok}");
        }
        for bad in ["", "1A", "lang", "A-B", "A B", "A=B", "LD_PRELOAD\0"] {
            assert!(!valid_env_name(bad), "{bad:?}");
        }
    }
}
