//! Starting this test program as the sandboxed child (`super::sandbox_child`).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::Stdio;

use ferris_idea_sandbox::{Policy, SandboxCommand, SandboxError, Summary, ValidPolicy};

/// The folder of this test program, which the child needs to read.
pub fn exe_dir() -> PathBuf {
    std::fs::canonicalize(std::env::current_exe().unwrap())
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// A policy with this program's folder as a read root.
pub fn policy(write: &[PathBuf], hosts: &[String]) -> ValidPolicy {
    Policy {
        read: vec![exe_dir()],
        write: write.to_vec(),
        hosts: hosts.to_vec(),
        listen_loopback: false,
        keychain: false,
        unix_socket: None,
        connect_socket: None,
    }
    .validate(std::env::var_os("HOME").map(PathBuf::from).as_deref())
    .unwrap()
}

/// Runs `actions` in the sandbox; the outcome of each (`ok` or `denied …`), or the refusal.
pub fn run(
    policy: ValidPolicy,
    actions: &[String],
) -> Result<BTreeMap<String, String>, SandboxError> {
    run_with_summary(policy, actions).map(|(r, _)| r)
}

/// As [`run`], with the process's summary after it ended (the proxy's decisions).
pub fn run_with_summary(
    policy: ValidPolicy,
    actions: &[String],
) -> Result<(BTreeMap<String, String>, Summary), SandboxError> {
    let mut cmd = SandboxCommand::new(policy, std::env::current_exe().unwrap())
        .args([
            "sandbox_child",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("FERRIS_IDEA_SANDBOX_CHILD", actions.join(";"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(l) = option_env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch") {
        cmd = cmd.launcher(l);
    }
    let mut child = cmd.spawn()?;
    let (mut text, mut errors) = (String::new(), String::new());
    let mut stdout = child.child.stdout.take().unwrap();
    let mut stderr = child.child.stderr.take().unwrap();
    std::thread::scope(|s| {
        s.spawn(|| stderr.read_to_string(&mut errors));
        stdout.read_to_string(&mut text).unwrap();
    });
    let status = child.child.wait().unwrap();
    let results: BTreeMap<String, String> = text
        .lines()
        .filter_map(|l| l.find("RESULT ").map(|i| &l[i + 7..]))
        .filter_map(|l| l.split_once(' '))
        .map(|(a, r)| (a.to_string(), r.to_string()))
        .collect();
    assert_eq!(
        results.len(),
        actions.len(),
        "status {status}, stdout {text}, stderr {errors}",
    );
    Ok((results, child.summary()))
}

/// A pseudo-terminal created outside the sandbox, standing in for one of the person's terminals
/// (SPEC-0347 v3.9 AK-20): the test opens a new pair itself and holds it open while the value
/// lives; the path is the terminal's name. The descriptors are closed on exec, so no child
/// inherits them: a sandboxed child reaches the terminal only by its name.
///
/// The pair is not made with `script`: its proxy hands the terminal's name over a second
/// pseudo-terminal hop and a pipe, and on a busy hosted runner the name arrived only when the
/// shell ended, when the terminal was gone again.
pub struct OutsideTerminal {
    #[cfg(target_os = "linux")]
    _held: nix::pty::PtyMaster,
    #[cfg(not(target_os = "linux"))]
    _held: nix::pty::OpenptyResult,
    pub path: String,
}

impl OutsideTerminal {
    /// On Linux the controller is opened with `O_CLOEXEC` in one step.
    #[cfg(target_os = "linux")]
    pub fn new() -> Self {
        use nix::fcntl::OFlag;
        use nix::pty::{grantpt, posix_openpt, ptsname_r, unlockpt};
        let master = posix_openpt(OFlag::O_RDWR | OFlag::O_NOCTTY | OFlag::O_CLOEXEC)
            .expect("a new pseudo-terminal pair");
        grantpt(&master).expect("grantpt");
        unlockpt(&master).expect("unlockpt");
        let path = ptsname_r(&master).expect("the terminal's name");
        Self {
            _held: master,
            path,
        }
    }

    /// macOS has no safe `ptsname`; `openpty` names the terminal through its open end, and both
    /// ends are marked close-on-exec right away.
    #[cfg(not(target_os = "linux"))]
    pub fn new() -> Self {
        use nix::fcntl::{FcntlArg, FdFlag, fcntl};
        let pair = nix::pty::openpty(None, None).expect("a new pseudo-terminal pair");
        for fd in [&pair.master, &pair.slave] {
            fcntl(fd, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC)).expect("close on exec");
        }
        let path = nix::unistd::ttyname(&pair.slave)
            .expect("the terminal's name")
            .to_string_lossy()
            .into_owned();
        Self { _held: pair, path }
    }
}
