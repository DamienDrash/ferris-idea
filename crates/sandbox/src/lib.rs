//! Sandbox for agent processes on the desktop (`SPEC-0347`, ROADMAP M19.9).
//!
//! A [`Policy`] names the folders a process may read and write and the hosts it may reach;
//! [`SandboxCommand`] starts a program inside the operating system's sandbox built from it — on
//! macOS Seatbelt through `/usr/bin/sandbox-exec` ([`seatbelt`]), on Linux Landlock and a user and
//! network namespace through the launcher `ferris-idea-sandbox-launch` — and refuses to start it
//! when the sandbox cannot be applied (behaviour 11). There is no switch that turns the sandbox
//! off. Hosts are reached only through the [`proxy::AllowlistProxy`] that the sandbox alone lets
//! the process reach.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use serde::Serialize;

pub mod engine;
pub mod layers;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod policy;
pub mod proxy;
pub mod seatbelt;
#[cfg(target_os = "linux")]
pub mod seccomp;

pub use policy::{HostName, HostRule, MAX_SOCKET_PATH, Policy, Problem, ValidPolicy};
pub use proxy::{AllowlistProxy, Decision};

/// Exit code of the Linux launcher when it refuses (behaviour 8).
pub const REFUSED_EXIT: i32 = 125;
/// The start of the launcher's refusal line on standard error.
pub const REFUSED_PREFIX: &str = "ferris-idea-sandbox: refused:";
/// File name of the Linux launcher.
pub const LAUNCHER: &str = "ferris-idea-sandbox-launch";
/// The macOS sandbox program.
pub const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";
/// Why a policy with `keychain` is refused on every system but macOS (behaviour 9b).
pub const KEYCHAIN_ONLY_MACOS: &str = "keychain names the macOS login keychain, which this system does not have; an agent with it is not started here (SPEC-0347 behaviour 9b)";

/// The sandbox mechanism of this system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mechanism {
    /// Seatbelt through `sandbox-exec`.
    MacosSeatbelt,
    /// Landlock and namespaces through the launcher.
    LinuxLandlock,
    /// No sandbox: every launch is refused.
    Unsupported,
}

impl Mechanism {
    /// The mechanism of the running system.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacosSeatbelt
        } else if cfg!(target_os = "linux") {
            Self::LinuxLandlock
        } else {
            Self::Unsupported
        }
    }
}

/// Whether the mechanism can be used here, and why not (behaviour 13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Availability {
    /// The mechanism.
    pub mechanism: Mechanism,
    /// Whether it is available.
    pub available: bool,
    /// What was checked, or why it is not available.
    pub reason: String,
}

/// Checks the mechanism without starting anything, for a process without hosts.
pub fn availability() -> Availability {
    availability_for(false)
}

/// Checks the mechanism without starting anything; with `hosts` for a process that has some, which
/// on Linux needs the namespaces layer (behaviours 8d and 13).
pub fn availability_for(hosts: bool) -> Availability {
    let mechanism = Mechanism::current();
    let (available, reason) = match mechanism {
        Mechanism::MacosSeatbelt if Path::new(SANDBOX_EXEC).exists() => {
            (true, format!("{SANDBOX_EXEC} is present"))
        }
        Mechanism::MacosSeatbelt => (false, format!("{SANDBOX_EXEC} is missing")),
        Mechanism::LinuxLandlock => linux_available(hosts),
        Mechanism::Unsupported => (
            false,
            "this operating system has no sandbox for agent processes; launches are refused".into(),
        ),
    };
    Availability {
        mechanism,
        available,
        reason,
    }
}

#[cfg(target_os = "linux")]
fn linux_available(hosts: bool) -> (bool, String) {
    let Some(launcher) = default_launcher().filter(|l| l.is_file()) else {
        return (
            false,
            format!("{LAUNCHER} is not beside the running executable"),
        );
    };
    match offered_by(&launcher).map(|o| layers::check(o, hosts, false)) {
        Ok(Ok(c)) => (
            true,
            format!(
                "the layers give every protection: {}",
                offered_line(c.offered)
            ),
        ),
        Ok(Err(r)) => (false, linux::with_help(&r, &launcher)),
        Err(e) => (false, e),
    }
}

/// The line the launcher's `--offered` prints for `o`.
pub fn offered_line(o: layers::Offered) -> String {
    format!(
        "user_namespaces={} landlock_abi={} seccomp={}",
        u8::from(o.user_namespaces),
        o.landlock_abi,
        u8::from(o.seccomp)
    )
}

/// Reads a line of [`offered_line`].
pub fn parse_offered(line: &str) -> Option<layers::Offered> {
    let mut o = layers::Offered {
        user_namespaces: false,
        landlock_abi: 0,
        seccomp: false,
    };
    let mut seen = 0;
    for part in line.split_whitespace() {
        let (k, v) = part.split_once('=')?;
        match k {
            "user_namespaces" => o.user_namespaces = v == "1",
            "landlock_abi" => o.landlock_abi = v.parse().ok()?,
            "seccomp" => o.seccomp = v == "1",
            _ => return None,
        }
        seen += 1;
    }
    (seen == 3).then_some(o)
}

/// What the kernel offers, asked of the launcher at `launcher` (`--offered`), which tries the
/// user namespace in a process of its own.
pub fn offered_by(launcher: &Path) -> Result<layers::Offered, String> {
    let out = Command::new(launcher)
        .arg("--offered")
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("cannot ask the launcher what the kernel offers: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    match (out.status.success(), parse_offered(text.trim())) {
        (true, Some(o)) => Ok(o),
        _ => Err(format!(
            "the launcher did not say what the kernel offers ({})",
            out.status
        )),
    }
}

#[cfg(not(target_os = "linux"))]
fn linux_available(_: bool) -> (bool, String) {
    (false, "not Linux".into())
}

/// The fixed locations beside the policy on this system (behaviour 5).
pub fn fixed_locations() -> Vec<&'static str> {
    match Mechanism::current() {
        Mechanism::MacosSeatbelt => seatbelt::SYSTEM_READ
            .iter()
            .chain(seatbelt::DEVICES)
            .copied()
            .collect(),
        #[cfg(target_os = "linux")]
        Mechanism::LinuxLandlock => linux::SYSTEM_READ
            .iter()
            .chain(linux::DEVICES)
            .copied()
            .collect(),
        _ => Vec::new(),
    }
}

/// Why a launch did not start.
#[derive(Debug)]
pub enum SandboxError {
    /// The sandbox cannot be applied here or failed; nothing was started.
    Refused(String),
    /// Starting the sandboxed process failed.
    Io(std::io::Error),
}

impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(m) => write!(f, "sandbox refused: {m}"),
            Self::Io(e) => write!(f, "cannot start the sandboxed process: {e}"),
        }
    }
}

impl std::error::Error for SandboxError {}

/// What the agent host shows about a sandboxed process (behaviour 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// The mechanism.
    pub mechanism: Mechanism,
    /// The read roots.
    pub read: Vec<PathBuf>,
    /// The write roots.
    pub write: Vec<PathBuf>,
    /// The host entries.
    pub hosts: Vec<String>,
    /// The allowlist proxy's port, when there is one; on Linux the forwarder's inside the sandbox.
    pub proxy_port: Option<u16>,
    /// Whether the process may listen on loopback (behaviour 9a, v3.4).
    pub listen_loopback: bool,
    /// Whether the process may use the person's login keychain (behaviour 9b, v3.7).
    #[serde(default)]
    pub keychain: bool,
    /// The one Unix socket the process may bind and connect to (behaviour 9c, v3.10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unix_socket: Option<PathBuf>,
    /// Whether the process may connect to the host's one socket (behaviour 9d, v3.11). Only
    /// whether: the path never goes into the summary, the start entry or a log.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub connect_socket: bool,
    /// The proxy's decisions so far.
    pub decisions: Vec<Decision>,
    /// On Linux the layers the launcher applied and the protections each gives (v3 behaviour
    /// 12), as its probe reported them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layers: Option<serde_json::Value>,
}

/// A program to start inside the sandbox.
pub struct SandboxCommand {
    policy: ValidPolicy,
    program: OsString,
    args: Vec<OsString>,
    env: Vec<(OsString, OsString)>,
    cwd: Option<PathBuf>,
    launcher: Option<PathBuf>,
    stdin: Option<Stdio>,
    stdout: Option<Stdio>,
    stderr: Option<Stdio>,
    own_group: bool,
}

impl SandboxCommand {
    /// A command for `program` under `policy`; the environment starts empty.
    pub fn new(policy: ValidPolicy, program: impl AsRef<OsStr>) -> Self {
        Self {
            policy,
            program: program.as_ref().to_os_string(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
            launcher: None,
            stdin: None,
            stdout: None,
            stderr: None,
            own_group: false,
        }
    }

    /// Adds arguments.
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args
            .extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    /// Sets one environment variable; nothing else is inherited (behaviour 11).
    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self {
        self.env
            .push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        self
    }

    /// The working folder.
    pub fn current_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    /// The Linux launcher (default: `ferris-idea-sandbox-launch` beside the running executable).
    pub fn launcher(mut self, path: impl Into<PathBuf>) -> Self {
        self.launcher = Some(path.into());
        self
    }

    /// Starts the program as the leader of a process group of its own, so that whoever ends it can
    /// tell what it started from the rest (`SPEC-0393` behaviour 11). A Ctrl+C in this program's
    /// terminal then no longer reaches it. Unix only; elsewhere nothing starts in a sandbox yet.
    pub fn own_group(mut self, own: bool) -> Self {
        self.own_group = own;
        self
    }

    /// Standard input.
    pub fn stdin(mut self, s: Stdio) -> Self {
        self.stdin = Some(s);
        self
    }

    /// Standard output.
    pub fn stdout(mut self, s: Stdio) -> Self {
        self.stdout = Some(s);
        self
    }

    /// Standard error.
    pub fn stderr(mut self, s: Stdio) -> Self {
        self.stderr = Some(s);
        self
    }

    /// Probes the sandbox, then starts the program in it. Any failure to apply the sandbox is
    /// [`SandboxError::Refused`] and nothing is started.
    pub fn spawn(self) -> Result<SandboxedChild, SandboxError> {
        self.spawn_on(Mechanism::current())
    }

    fn spawn_on(self, mechanism: Mechanism) -> Result<SandboxedChild, SandboxError> {
        if self.policy.keychain().is_some() && mechanism != Mechanism::MacosSeatbelt {
            return Err(SandboxError::Refused(KEYCHAIN_ONLY_MACOS.into()));
        }
        let proxy = match (mechanism, self.policy.hosts().is_empty()) {
            (_, true) => None,
            (Mechanism::MacosSeatbelt, false) => Some(
                AllowlistProxy::start(self.policy.hosts().to_vec())
                    .map_err(|e| SandboxError::Refused(format!("allowlist proxy: {e}")))?,
            ),
            #[cfg(unix)]
            (Mechanism::LinuxLandlock, false) => Some(
                AllowlistProxy::start_on_socket(self.policy.hosts().to_vec(), self.policy.write())
                    .map_err(|e| SandboxError::Refused(format!("allowlist proxy: {e}")))?,
            ),
            #[cfg(not(unix))]
            (Mechanism::LinuxLandlock, false) => None,
            (Mechanism::Unsupported, false) => None,
        };
        let layers: Option<serde_json::Value>;
        let mut cmd = match mechanism {
            Mechanism::MacosSeatbelt => {
                if !Path::new(SANDBOX_EXEC).exists() {
                    return Err(SandboxError::Refused(format!("{SANDBOX_EXEC} is missing")));
                }
                let profile = seatbelt::profile(&self.policy, proxy.as_ref().map(|p| p.port()));
                layers = None;
                probe(
                    Command::new(SANDBOX_EXEC)
                        .arg("-p")
                        .arg(&profile)
                        .arg("--")
                        .arg("/usr/bin/true"),
                )?;
                let mut c = Command::new(SANDBOX_EXEC);
                c.arg("-p").arg(&profile).arg("--").arg(&self.program);
                c
            }
            Mechanism::LinuxLandlock => {
                let launcher = match &self.launcher {
                    Some(l) => l.clone(),
                    None => default_launcher().ok_or_else(|| {
                        SandboxError::Refused(format!(
                            "{LAUNCHER} is not beside the running executable"
                        ))
                    })?,
                };
                if !launcher.is_file() {
                    return Err(SandboxError::Refused(format!(
                        "the launcher {} is missing",
                        launcher.display()
                    )));
                }
                let json = serde_json::to_string(&self.policy.to_policy())
                    .map_err(|e| SandboxError::Refused(e.to_string()))?;
                // The proxy's socket, which the launcher needs exactly with hosts (behaviour 8f).
                let socket: Vec<&OsStr> = proxy
                    .as_ref()
                    .and_then(AllowlistProxy::socket)
                    .map(|s| vec![OsStr::new("--proxy"), s.as_os_str()])
                    .unwrap_or_default();
                let mut p = Command::new(&launcher);
                p.arg(&json).args(&socket).arg("--probe");
                if let Some(d) = &self.cwd {
                    p.current_dir(d);
                }
                layers = serde_json::from_str(probe(&mut p)?.trim()).ok();
                let mut c = Command::new(&launcher);
                c.arg(&json).args(&socket).arg("--").arg(&self.program);
                c
            }
            Mechanism::Unsupported => {
                return Err(SandboxError::Refused(availability().reason));
            }
        };
        cmd.args(&self.args)
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)));
        if let Some(p) = &proxy {
            cmd.envs(p.env());
        }
        if let Some(d) = &self.cwd {
            cmd.current_dir(d);
        }
        for (s, set) in [
            (
                self.stdin,
                Command::stdin as fn(&mut Command, Stdio) -> &mut Command,
            ),
            (self.stdout, Command::stdout),
            (self.stderr, Command::stderr),
        ] {
            if let Some(s) = s {
                set(&mut cmd, s);
            }
        }
        #[cfg(unix)]
        if self.own_group {
            std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        }
        let child = cmd.spawn().map_err(SandboxError::Io)?;
        Ok(SandboxedChild {
            child,
            mechanism,
            policy: self.policy,
            proxy,
            layers,
        })
    }
}

/// Runs the probe with an empty environment; a failure refuses the launch.
fn probe(cmd: &mut Command) -> Result<String, SandboxError> {
    let out = cmd
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| SandboxError::Refused(format!("the sandbox probe did not start: {e}")))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default();
    Err(SandboxError::Refused(format!(
        "the sandbox probe failed ({}){}",
        out.status,
        if line.is_empty() {
            String::new()
        } else {
            format!(": {line}")
        }
    )))
}

fn default_launcher() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(LAUNCHER))
}

/// A process running inside the sandbox; the allowlist proxy lives as long as this value.
pub struct SandboxedChild {
    /// The process (on macOS `sandbox-exec`, which became the program; on Linux the launcher,
    /// which executed it).
    pub child: Child,
    mechanism: Mechanism,
    policy: ValidPolicy,
    proxy: Option<AllowlistProxy>,
    layers: Option<serde_json::Value>,
}

impl SandboxedChild {
    /// What the agent host shows (behaviour 12).
    pub fn summary(&self) -> Summary {
        Summary {
            mechanism: self.mechanism,
            read: self.policy.read().to_vec(),
            write: self.policy.write().to_vec(),
            hosts: self
                .policy
                .hosts()
                .iter()
                .map(ToString::to_string)
                .collect(),
            proxy_port: self.proxy.as_ref().map(AllowlistProxy::port),
            listen_loopback: self.policy.listen_loopback(),
            keychain: self.policy.keychain().is_some(),
            unix_socket: self.policy.unix_socket().map(Path::to_path_buf),
            connect_socket: self.policy.connect_socket().is_some(),
            decisions: self
                .proxy
                .as_ref()
                .map(AllowlistProxy::decisions)
                .unwrap_or_default(),
            layers: self.layers.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(hosts: &[&str]) -> (tempfile::TempDir, ValidPolicy) {
        let dir = tempfile::tempdir().unwrap();
        let p = Policy {
            write: vec![dir.path().to_path_buf()],
            hosts: hosts.iter().map(|h| h.to_string()).collect(),
            ..Policy::default()
        }
        .validate(None)
        .unwrap();
        (dir, p)
    }

    /// SPEC-0347 AK-6: an unsupported system and a missing launcher refuse; nothing starts.
    #[test]
    fn launches_that_cannot_be_sandboxed_are_refused() {
        let (dir, p) = policy(&[]);
        let marker = dir.path().join("ran");
        let script = format!("touch {}", marker.display());
        let run = |m: Mechanism, launcher: Option<&Path>| {
            let mut c = SandboxCommand::new(p.clone(), "/bin/sh").args(["-c", &script]);
            if let Some(l) = launcher {
                c = c.launcher(l);
            }
            c.spawn_on(m)
        };
        let unsupported = run(Mechanism::Unsupported, None);
        assert!(matches!(unsupported, Err(SandboxError::Refused(_))));
        let missing = run(
            Mechanism::LinuxLandlock,
            Some(&dir.path().join("no-launcher")),
        );
        match missing {
            Err(SandboxError::Refused(m)) => assert!(m.contains("missing"), "{m}"),
            other => panic!("{:?}", other.map(|_| ())),
        }
        // A launcher whose probe fails (here: a program that refuses everything).
        let refusing = dir.path().join("refusing");
        std::fs::write(
            &refusing,
            "#!/bin/sh\necho 'ferris-idea-sandbox: refused: test' >&2\nexit 125\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&refusing, std::fs::Permissions::from_mode(0o755)).unwrap();
            match run(Mechanism::LinuxLandlock, Some(&refusing)) {
                Err(SandboxError::Refused(m)) => {
                    assert!(m.contains("ferris-idea-sandbox: refused: test"), "{m}")
                }
                other => panic!("{:?}", other.map(|_| ())),
            }
        }
        // v3.5: `listen_loopback` reaches the launcher on Linux (behaviour 9a), whose check
        // decides; here the refusing launcher's reason comes back, not one of this crate.
        let listening = Policy {
            write: vec![dir.path().to_path_buf()],
            listen_loopback: true,
            keychain: false,
            ..Policy::default()
        }
        .validate(None)
        .unwrap();
        match SandboxCommand::new(listening, "/bin/sh")
            .args(["-c", &script])
            .launcher(&refusing)
            .spawn_on(Mechanism::LinuxLandlock)
        {
            Err(SandboxError::Refused(m)) => {
                assert!(m.contains("ferris-idea-sandbox: refused: test"), "{m}")
            }
            other => panic!("{:?}", other.map(|_| ())),
        }
        // v3.7: `keychain` is refused on every system but macOS, naming the key (behaviour 9b).
        std::fs::create_dir_all(dir.path().join("h/Library/Keychains")).unwrap();
        let keychain = Policy {
            write: vec![dir.path().join("h/Library/Keychains")],
            keychain: true,
            ..Policy::default()
        }
        .validate(Some(&dir.path().join("h")));
        // Validation refuses it on every system but macOS; a validated one is refused at launch
        // too.
        match keychain {
            Ok(keychain) => {
                for m in [Mechanism::LinuxLandlock, Mechanism::Unsupported] {
                    match SandboxCommand::new(keychain.clone(), "/bin/sh")
                        .args(["-c", &script])
                        .launcher(&refusing)
                        .spawn_on(m)
                    {
                        Err(SandboxError::Refused(m)) => assert_eq!(m, KEYCHAIN_ONLY_MACOS),
                        other => panic!("{:?}", other.map(|_| ())),
                    }
                }
            }
            Err(p) => {
                assert_ne!(Mechanism::current(), Mechanism::MacosSeatbelt, "{p:?}");
                assert_eq!(p[0].message, KEYCHAIN_ONLY_MACOS);
            }
        }
        assert!(!marker.exists());
    }

    /// SPEC-0347 v3.14 AK-24: the launcher gets `--proxy` with a socket exactly when the policy has
    /// hosts, and a write root that holds the proxy's folder refuses the launch.
    #[cfg(unix)]
    #[test]
    fn the_launcher_gets_the_proxy_socket_exactly_with_hosts() {
        use std::os::unix::fs::PermissionsExt;
        // A launcher that refuses with what it was given.
        let given = |hosts: &[&str]| {
            let (dir, p) = policy(hosts);
            let launcher = dir.path().join("launcher");
            std::fs::write(
                &launcher,
                "#!/bin/sh\n[ -S \"$3\" ] && kind=socket\necho \"given $2 $kind $4\" >&2\nexit 125\n",
            )
            .unwrap();
            std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755)).unwrap();
            match SandboxCommand::new(p, "/bin/true")
                .launcher(&launcher)
                .spawn_on(Mechanism::LinuxLandlock)
            {
                Err(SandboxError::Refused(m)) => m,
                other => panic!("{:?}", other.map(|_| ())),
            }
        };
        let m = given(&["api.example.com"]);
        assert!(m.contains("given --proxy socket --probe"), "{m}");
        let m = given(&[]);
        assert!(m.contains("given --probe"), "{m}");
        let base = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let rules = policy(&["api.example.com"]).1.hosts().to_vec();
        let e = AllowlistProxy::start_on_socket(rules, &[base])
            .err()
            .unwrap();
        assert!(e.to_string().contains("write root"), "{e}");
    }
}
