//! `ferris-idea-sandbox-launch <policy as JSON> [--proxy <socket>] (--probe | -- <program> <args>…)`: the Linux
//! launcher of `SPEC-0347` v3 behaviours 8–8d. It checks which layers the kernel offers and
//! refuses when a protection would have none (behaviour 8d); then, with user namespaces, it
//! enters new user, mount, PID and network namespaces, in which the person's ids are root, and
//! starts itself again as the PID namespace's first process (`--inner`). That process still holds
//! the capabilities of the namespaces and builds the new root with them, then gives them up: it
//! enters a user namespace below in which only the person's own ids exist and executes itself
//! once more (`--contained`, same process), which drops every capability. Only then are Landlock
//! and seccomp applied and the program started, with `SIGTERM`, `SIGINT` and `SIGHUP` passed on
//! and the program's exit status as its own. Without user namespaces it applies Landlock and
//! seccomp and executes the program itself. `--probe` does every step but starting the program and prints the layers as JSON.
//! `--offered` prints what the kernel offers; the namespaces count only when a probe through
//! them succeeds. Every failure ends it with exit code 125 and a line
//! starting with `ferris-idea-sandbox: refused:`; it never starts the program after a failed step.
//!
//! `--proxy` (v3.14 behaviours 8f, 10) names the Unix socket of the allowlist proxy and is needed
//! exactly when the policy has hosts: the first process listens on the sandbox's own loopback and
//! passes each connection on to that socket.

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use ferris_idea_sandbox::{Policy, REFUSED_EXIT, REFUSED_PREFIX, ValidPolicy};

fn refuse(reason: &str) -> ExitCode {
    eprintln!("{REFUSED_PREFIX} {reason}");
    ExitCode::from(REFUSED_EXIT as u8)
}

const USAGE: &str = "usage: ferris-idea-sandbox-launch <policy as JSON> [--proxy <socket>] (--probe | -- <program> <args>…)";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|a| a.to_str()) {
        Some("--offered") if args.len() == 1 => offered(),
        Some("--inner") => match parse(&args[1..]) {
            Ok(launch) => inner(&launch, &args[1..]),
            Err(e) => refuse(&e),
        },
        Some("--contained") => match parse(&args[1..]) {
            Ok(launch) => contained(&launch),
            Err(e) => refuse(&e),
        },
        Some(_) => match parse(&args) {
            Ok(launch) => outer(&launch),
            Err(e) => refuse(&e),
        },
        None => refuse(USAGE),
    }
}

/// `None` for `--probe`, else the program and its arguments.
type Run<'a> = Option<(&'a OsString, &'a [OsString])>;

/// What the launcher is asked for.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Launch<'a> {
    policy: ValidPolicy,
    /// The allowlist proxy's socket; there exactly when the policy has hosts.
    proxy: Option<&'a Path>,
    run: Run<'a>,
}

#[cfg(unix)]
fn is_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

#[cfg(not(unix))]
fn is_socket(_: &Path) -> bool {
    false
}

fn parse(args: &[OsString]) -> Result<Launch<'_>, String> {
    let json = args.first().and_then(|a| a.to_str()).ok_or(USAGE)?;
    let policy: Policy =
        serde_json::from_str(json).map_err(|e| format!("the policy is not valid JSON: {e}"))?;
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let valid = policy.validate(home.as_deref()).map_err(|problems| {
        let text: Vec<String> = problems.iter().map(ToString::to_string).collect();
        format!("invalid policy: {}", text.join("; "))
    })?;
    let (proxy, rest) = match args.get(1).and_then(|a| a.to_str()) {
        Some("--proxy") => (
            args.get(2).map(Path::new),
            args.get(3..).unwrap_or_default(),
        ),
        _ => (None, &args[1..]),
    };
    match proxy {
        None if !valid.hosts().is_empty() => {
            return Err("a policy with hosts needs `--proxy <socket>`".into());
        }
        Some(_) if valid.hosts().is_empty() => {
            return Err("`--proxy` is only for a policy with hosts".into());
        }
        Some(p) if !p.is_absolute() || !is_socket(p) => {
            return Err(format!("{} is not a Unix socket", p.display()));
        }
        _ => {}
    }
    let run = match rest.first().and_then(|a| a.to_str()) {
        Some("--probe") if rest.len() == 1 => None,
        Some("--") if rest.len() > 1 => Some((&rest[1], &rest[2..])),
        _ => return Err("expected `--probe` or `-- <program> <args>…` after the policy".into()),
    };
    Ok(Launch {
        policy: valid,
        proxy,
        run,
    })
}

#[cfg(target_os = "linux")]
fn offered() -> ExitCode {
    let Ok(me) = std::env::current_exe() else {
        return refuse("the launcher cannot find itself");
    };
    let o = ferris_idea_sandbox::linux::offered_by_trying(&me);
    println!("{}", ferris_idea_sandbox::offered_line(o));
    ExitCode::SUCCESS
}

#[cfg(target_os = "linux")]
fn outer(launch: &Launch<'_>) -> ExitCode {
    use ferris_idea_sandbox::{layers, linux};
    let Launch { policy, proxy, run } = launch;
    let Ok(me) = std::env::current_exe() else {
        return refuse("the launcher cannot find itself");
    };
    let offered = match ferris_idea_sandbox::offered_by(&me) {
        Ok(o) => o,
        Err(e) => return refuse(&e),
    };
    let coverage = match layers::check(
        offered,
        !policy.hosts().is_empty(),
        policy.listen_loopback(),
    ) {
        Ok(c) => c,
        Err(r) => return refuse(&linux::with_help(&r, &me)),
    };
    let layers_json = serde_json::to_string(&coverage).unwrap_or_default();
    if offered.user_namespaces {
        if let Err(e) = linux::enter_launch_namespaces() {
            return refuse(&e);
        }
        let mut inner = std::process::Command::new(&me);
        inner.arg("--inner").args(std::env::args_os().skip(1));
        let code = supervise(&mut inner);
        if run.is_none() && code == ExitCode::SUCCESS {
            println!("{layers_json}");
        }
        return code;
    }
    if let Err(e) = linux::confine(policy, offered.landlock_abi, false, *proxy) {
        return refuse(&e);
    }
    match run {
        None => {
            println!("{layers_json}");
            ExitCode::SUCCESS
        }
        Some((program, args)) => exec(program, args),
    }
}

/// The PID namespace's first process, root of the launch namespaces: builds the new root, brings
/// up loopback with `listen_loopback` or hosts, gives up root and executes itself as `--contained` (`args`: the policy and what to run).
#[cfg(target_os = "linux")]
fn inner(launch: &Launch<'_>, args: &[OsString]) -> ExitCode {
    use ferris_idea_sandbox::linux;
    let Launch { policy, proxy, .. } = launch;
    // When the outer launcher ends, so does everything inside.
    if let Err(e) = nix::sys::prctl::set_pdeathsig(nix::sys::signal::Signal::SIGKILL) {
        return refuse(&format!("cannot tie the sandbox to the launcher: {e}"));
    }
    let person = match linux::person_ids() {
        Ok(ids) => ids,
        Err(e) => return refuse(&e),
    };
    if let Err(e) = linux::build_root(policy, *proxy) {
        return refuse(&e);
    }
    // `listen_loopback` (SPEC-0347 v3.5 behaviour 9a) and hosts (behaviour 10): the namespace's own
    // loopback, brought up while this process still holds the capabilities of the launch namespaces.
    if (policy.listen_loopback() || proxy.is_some())
        && let Err(e) = linux::bring_up_loopback()
    {
        return refuse(&e);
    }
    if let Err(e) = linux::become_person(person) {
        return refuse(&e);
    }
    use std::os::unix::process::CommandExt;
    // `/proc/self/exe` reaches this program although the old root is detached.
    let e = std::process::Command::new("/proc/self/exe")
        .arg("--contained")
        .args(args)
        .exec();
    refuse(&format!("cannot give up root of the namespaces: {e}"))
}

/// The same process without capabilities: with hosts the forwarder's listener, Landlock and
/// seccomp, the forwarder, then the program.
#[cfg(target_os = "linux")]
fn contained(launch: &Launch<'_>) -> ExitCode {
    use ferris_idea_sandbox::linux;
    let Launch { policy, proxy, run } = launch;
    if let Err(e) = nix::sys::prctl::set_pdeathsig(nix::sys::signal::Signal::SIGKILL) {
        return refuse(&format!("cannot tie the sandbox to the launcher: {e}"));
    }
    if nix::unistd::getpid().as_raw() != 1 {
        return refuse("`--contained` runs only as the sandbox's first process");
    }
    if let Err(e) = linux::holds_no_capabilities() {
        return refuse(&e);
    }
    let forwarder = match proxy.map(linux::Forwarder::listen).transpose() {
        Ok(f) => f,
        Err(e) => return refuse(&e),
    };
    if let Err(e) = linux::confine(policy, linux::landlock_abi(), true, *proxy) {
        return refuse(&e);
    }
    if let Some(f) = forwarder
        && let Err(e) = f.start()
    {
        return refuse(&e);
    }
    match run {
        None => ExitCode::SUCCESS,
        Some((program, args)) => {
            let mut cmd = std::process::Command::new(program);
            cmd.args(*args);
            supervise(&mut cmd)
        }
    }
}

/// Starts `cmd`, passes `SIGTERM`, `SIGINT` and `SIGHUP` on to it, reaps every child that ends
/// and answers the started one's exit status (128 + the signal when a signal ended it).
#[cfg(target_os = "linux")]
fn supervise(cmd: &mut std::process::Command) -> ExitCode {
    use nix::sys::signal::{SigSet, Signal, kill};
    use nix::sys::signalfd::SignalFd;
    use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
    let mut mask = SigSet::empty();
    for s in [
        Signal::SIGTERM,
        Signal::SIGINT,
        Signal::SIGHUP,
        Signal::SIGCHLD,
    ] {
        mask.add(s);
    }
    // Blocked before the start so no signal is lost; the child starts with an empty mask.
    if let Err(e) = mask.thread_block() {
        return refuse(&format!("cannot block signals: {e}"));
    }
    let signals = match SignalFd::new(&mask) {
        Ok(s) => s,
        Err(e) => return refuse(&format!("cannot watch signals: {e}")),
    };
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ferris-idea-sandbox: cannot start the program: {e}");
            return ExitCode::from(127);
        }
    };
    let pid = nix::unistd::Pid::from_raw(child.id() as i32);
    loop {
        let sig = match signals.read_signal() {
            Ok(Some(info)) => info.ssi_signo as i32,
            Ok(None) => continue,
            Err(nix::errno::Errno::EINTR) => continue,
            Err(e) => return refuse(&format!("cannot read signals: {e}")),
        };
        if sig != Signal::SIGCHLD as i32 {
            if let Ok(s) = Signal::try_from(sig) {
                let _ = kill(pid, s);
            }
            continue;
        }
        loop {
            match waitpid(None, Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::Exited(p, code)) if p == pid => {
                    return ExitCode::from(code.clamp(0, 255) as u8);
                }
                Ok(WaitStatus::Signaled(p, s, _)) if p == pid => {
                    return ExitCode::from((128 + s as i32).clamp(0, 255) as u8);
                }
                Ok(WaitStatus::StillAlive) | Err(_) => break,
                Ok(_) => {}
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn offered() -> ExitCode {
    refuse("this launcher sandboxes on Linux only")
}

#[cfg(not(target_os = "linux"))]
fn outer(_: &Launch<'_>) -> ExitCode {
    refuse("this launcher sandboxes on Linux only")
}

#[cfg(not(target_os = "linux"))]
fn inner(_: &Launch<'_>, _: &[OsString]) -> ExitCode {
    refuse("this launcher sandboxes on Linux only")
}

#[cfg(not(target_os = "linux"))]
fn contained(_: &Launch<'_>) -> ExitCode {
    refuse("this launcher sandboxes on Linux only")
}

#[cfg(target_os = "linux")]
fn exec(program: &std::ffi::OsStr, args: &[OsString]) -> ExitCode {
    use std::os::unix::process::CommandExt;
    // Only returns on failure; the sandbox is already in force.
    let e = std::process::Command::new(program).args(args).exec();
    eprintln!(
        "ferris-idea-sandbox: cannot execute {}: {e}",
        program.to_string_lossy()
    );
    ExitCode::from(127)
}
