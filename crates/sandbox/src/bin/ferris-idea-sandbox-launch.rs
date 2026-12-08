//! `ferris-idea-sandbox-launch <policy as JSON> (--probe | -- <program> <args>…)`: the Linux
//! launcher of `SPEC-0347` v3 behaviours 8–8d. It checks which layers the kernel offers and
//! refuses when a protection would have none (behaviour 8d); then, with user namespaces, it
//! enters new user, mount, PID and network namespaces and starts itself again as the PID
//! namespace's first process (`--inner`), which builds the new root, applies Landlock and seccomp
//! and starts the program, passing `SIGTERM`, `SIGINT` and `SIGHUP` on and ending with the
//! program's exit status; without them it applies Landlock and seccomp and executes the program
//! itself. `--probe` does every step but starting the program and prints the layers as JSON.
//! `--offered` prints what the kernel offers. Every failure ends it with exit code 125 and a line
//! starting with `ferris-idea-sandbox: refused:`; it never starts the program after a failed step.

use std::ffi::OsString;
use std::process::ExitCode;

use ferris_idea_sandbox::{Policy, REFUSED_EXIT, REFUSED_PREFIX, ValidPolicy};

fn refuse(reason: &str) -> ExitCode {
    eprintln!("{REFUSED_PREFIX} {reason}");
    ExitCode::from(REFUSED_EXIT as u8)
}

const USAGE: &str =
    "usage: ferris-idea-sandbox-launch <policy as JSON> (--probe | -- <program> <args>…)";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|a| a.to_str()) {
        Some("--offered") if args.len() == 1 => offered(),
        Some("--inner") => match parse(&args[1..]) {
            Ok((policy, run)) => inner(&policy, run),
            Err(e) => refuse(&e),
        },
        Some(_) => match parse(&args) {
            Ok((policy, run)) => outer(&policy, run),
            Err(e) => refuse(&e),
        },
        None => refuse(USAGE),
    }
}

/// `None` for `--probe`, else the program and its arguments.
type Run<'a> = Option<(&'a OsString, &'a [OsString])>;

fn parse(args: &[OsString]) -> Result<(ValidPolicy, Run<'_>), String> {
    let json = args.first().and_then(|a| a.to_str()).ok_or(USAGE)?;
    let policy: Policy =
        serde_json::from_str(json).map_err(|e| format!("the policy is not valid JSON: {e}"))?;
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let valid = policy.validate(home.as_deref()).map_err(|problems| {
        let text: Vec<String> = problems.iter().map(ToString::to_string).collect();
        format!("invalid policy: {}", text.join("; "))
    })?;
    let run = match args.get(1).and_then(|a| a.to_str()) {
        Some("--probe") if args.len() == 2 => None,
        Some("--") if args.len() > 2 => Some((&args[2], &args[3..])),
        _ => return Err("expected `--probe` or `-- <program> <args>…` after the policy".into()),
    };
    Ok((valid, run))
}

#[cfg(target_os = "linux")]
fn offered() -> ExitCode {
    let o = ferris_idea_sandbox::linux::offered_by_trying();
    println!("{}", ferris_idea_sandbox::offered_line(o));
    ExitCode::SUCCESS
}

#[cfg(target_os = "linux")]
fn outer(policy: &ValidPolicy, run: Run<'_>) -> ExitCode {
    use ferris_idea_sandbox::{layers, linux};
    let Ok(me) = std::env::current_exe() else {
        return refuse("the launcher cannot find itself");
    };
    let offered = match ferris_idea_sandbox::offered_by(&me) {
        Ok(o) => o,
        Err(e) => return refuse(&e),
    };
    let coverage = match layers::check(offered, !policy.hosts().is_empty()) {
        Ok(c) => c,
        Err(r) => return refuse(&r.reason),
    };
    if !policy.hosts().is_empty() {
        return refuse("a policy with hosts cannot be enforced on Linux in this version");
    }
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
    if let Err(e) = linux::confine(policy, offered.landlock_abi, false) {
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

/// The PID namespace's first process: the new root, Landlock and seccomp, then the program.
#[cfg(target_os = "linux")]
fn inner(policy: &ValidPolicy, run: Run<'_>) -> ExitCode {
    use ferris_idea_sandbox::linux;
    // When the outer launcher ends, so does everything inside.
    if let Err(e) = nix::sys::prctl::set_pdeathsig(nix::sys::signal::Signal::SIGKILL) {
        return refuse(&format!("cannot tie the sandbox to the launcher: {e}"));
    }
    if let Err(e) = linux::build_root(policy) {
        return refuse(&e);
    }
    if let Err(e) = linux::confine(policy, linux::landlock_abi(), true) {
        return refuse(&e);
    }
    match run {
        None => ExitCode::SUCCESS,
        Some((program, args)) => {
            let mut cmd = std::process::Command::new(program);
            cmd.args(args);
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
fn outer(_: &ValidPolicy, _: Run<'_>) -> ExitCode {
    refuse("this launcher sandboxes on Linux only")
}

#[cfg(not(target_os = "linux"))]
fn inner(_: &ValidPolicy, _: Run<'_>) -> ExitCode {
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
