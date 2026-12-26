//! Claude with the person's own plan through their installed Claude Code (`SPEC-0368`): finding the
//! program where no project can plant it (behaviour 8), its version (behaviour 9), the sign-in
//! state read from an allowlist of `claude auth status` fields (behaviour 11), the environment it
//! runs with (behaviour 13), the install and sign-in commands typed into a terminal (behaviours 10
//! and 12) and the named reasons of behaviour 33.
//!
//! Ferris IDEA never reads Claude Code's credentials — no keychain entry, no `.credentials.json`,
//! no cookie — and has no sign-in of its own (S1); `setup-token` is offered only typed into a
//! private terminal tab for the Claude Agent's sign-in token (v2.5 behaviour 12a), never as an
//! install or sign-in way. No key reaches the program: its environment is an allowlist (S2).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// The program's file name.
pub const PROGRAM: &str = if cfg!(windows) {
    "claude.exe"
} else {
    "claude"
};

/// The version this specification was written against and the lowest one used (behaviour 9).
pub const TESTED_VERSION: Version = Version(2, 1, 334);

/// Anthropic's setup page, linked from the install sheet (behaviour 10).
pub const SETUP_PAGE: &str = "https://code.claude.com/docs/en/setup";

/// How long `claude --version` may take (behaviour 9).
pub const VERSION_TIMEOUT: Duration = Duration::from_secs(5);

/// How long `claude auth status --json` may take (behaviour 11).
pub const AUTH_TIMEOUT: Duration = Duration::from_secs(10);

/// What the settings say under the switch (behaviour 3), also the first switch's confirmation.
pub const PLAN_NOTE: &str = "Runs Claude Code installed on this computer, signed in with your own \
Claude account. Use counts against your plan's limits, which Anthropic sets and may change. \
Ferris IDEA never sees your sign-in.";

/// What the completion settings say while Claude runs on the plan without an endpoint of its own
/// for inline completion (behaviour 6).
pub const COMPLETION_NOTE: &str = "Inline completion never uses your Claude plan: it would start \
Claude Code at every pause in typing. Set a completion endpoint with its own key, or use Claude \
through the API key.";

/// The environment variables Claude Code gets from Ferris IDEA's own environment (behaviour 13);
/// every other name — `ANTHROPIC_API_KEY`, `CLAUDE_CODE_OAUTH_TOKEN`, `CLAUDE_CODE_SIMPLE` and any
/// credential — never reaches it. `PATH` is filtered, `USER` and `LOGNAME` filled in when missing,
/// `TERM` is `dumb`, and `CLAUDE_CONFIG_DIR` is passed on only as Ferris IDEA got it.
pub const PASSED: [&str; 20] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "LC_MESSAGES",
    "TZ",
    "TMPDIR",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
];

/// Claude Code's configuration folder variable: never set by Ferris IDEA, only passed on.
pub const CONFIG_DIR_VAR: &str = "CLAUDE_CONFIG_DIR";

/// A version `X.Y.Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Reads `claude --version`'s answer, `X.Y.Z (Claude Code)` (behaviour 9).
    pub fn parse(answer: &str) -> Option<Version> {
        let text = answer.trim();
        let number = text.strip_suffix("(Claude Code)")?.trim();
        let mut parts = number.split('.');
        let mut next = || -> Option<u32> {
            let p = parts.next()?;
            (!p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()))
                .then(|| p.parse().ok())
                .flatten()
        };
        let v = Version(next()?, next()?, next()?);
        parts.next().is_none().then_some(v)
    }

    /// Whether this version is newer than [`TESTED_VERSION`] in its minor or major number, which
    /// the status block says (behaviour 9).
    pub fn newer_than_tested(self) -> bool {
        (self.0, self.1) > (TESTED_VERSION.0, TESTED_VERSION.1)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A failure with its code over MCP, its sentence and its fix (behaviour 33).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// No program found.
    NotInstalled,
    /// The program found fails a check of behaviour 8.
    UnsafeProgram {
        /// The program's path.
        path: PathBuf,
        /// The check it failed.
        check: String,
    },
    /// Below [`TESTED_VERSION`].
    VersionTooOld(Version),
    /// `--version` failed or had another form.
    VersionUnreadable,
    /// `loggedIn` false.
    NotSignedIn,
    /// Signed in to the Console or a cloud provider; the sentence of behaviour 11.
    NotAPlan(String),
    /// Claude Code did not use the stored sign-in; the source it used, when known.
    SignInNotUsed(Option<String>),
    /// The sign-in ended during a turn.
    SignedOut,
    /// A limit is reached: the window and until when.
    LimitReached {
        /// The window as shown ("weekly").
        window: String,
        /// The reset time as shown.
        until: String,
    },
    /// This many plan sessions are running.
    SessionLimit(usize),
    /// Ferris IDEA's tools did not connect.
    BridgeFailed,
    /// An answer in an unknown form, from this version.
    ProtocolMismatch(Option<Version>),
    /// No answer while a turn runs.
    NoAnswer,
    /// No answer to `initialize` after the start (behaviour 28, v2.2).
    NoFirstAnswer,
    /// The process ended during a turn, with its exit code.
    ProgramExited(Option<i32>),
    /// It changed a file, or went to a mode that changes files, without asking (v2.10).
    UnaskedChange,
    /// Stopped by the person.
    Cancelled,
}

impl Reason {
    /// The code answered over MCP.
    pub fn code(&self) -> &'static str {
        match self {
            Reason::NotInstalled => "not_installed",
            Reason::UnsafeProgram { .. } => "unsafe_program",
            Reason::VersionTooOld(_) => "version_too_old",
            Reason::VersionUnreadable => "version_unreadable",
            Reason::NotSignedIn => "not_signed_in",
            Reason::NotAPlan(_) => "not_a_plan",
            Reason::SignInNotUsed(_) => "sign_in_not_used",
            Reason::SignedOut => "signed_out",
            Reason::LimitReached { .. } => "limit_reached",
            Reason::SessionLimit(_) => "session_limit",
            Reason::BridgeFailed => "bridge_failed",
            Reason::ProtocolMismatch(_) => "protocol_mismatch",
            Reason::NoAnswer | Reason::NoFirstAnswer => "no_answer",
            Reason::ProgramExited(_) => "program_exited",
            Reason::UnaskedChange => "unasked_change",
            Reason::Cancelled => "cancelled",
        }
    }

    /// The one sentence shown on the error card and in the status block.
    pub fn sentence(&self) -> String {
        match self {
            Reason::NotInstalled => "Claude Code is not installed.".into(),
            Reason::UnsafeProgram { path, check } => {
                format!("Claude Code at {} is not used: {check}.", path.display())
            }
            Reason::VersionTooOld(v) => {
                format!("Claude Code {v} is older than {TESTED_VERSION}.")
            }
            Reason::VersionUnreadable => "Claude Code's version could not be read.".into(),
            Reason::NotSignedIn => "Claude Code is not signed in.".into(),
            Reason::NotAPlan(s) => s.clone(),
            Reason::SignInNotUsed(source) => match source {
                Some(s) => {
                    format!("Claude Code did not use your sign-in for this run: it used {s}.")
                }
                None => "Claude Code did not use your sign-in for this run.".into(),
            },
            Reason::SignedOut => "Claude Code's sign-in has ended.".into(),
            Reason::LimitReached { window, until } => {
                format!("Your plan's {window} limit is reached until {until}.")
            }
            Reason::SessionLimit(n) => format!("{n} plan sessions are running."),
            Reason::BridgeFailed => "Ferris IDEA's tools did not connect to Claude Code.".into(),
            Reason::ProtocolMismatch(v) => format!(
                "Claude Code {} answered in a form Ferris IDEA does not know.",
                v.map(|v| v.to_string()).unwrap_or_default()
            )
            .replace("Code  answered", "Code answered"),
            Reason::NoAnswer => "Claude Code did not answer for 5 minutes.".into(),
            Reason::NoFirstAnswer => "Claude Code did not answer after its start.".into(),
            Reason::ProgramExited(code) => format!(
                "Claude Code stopped (exit {}).",
                code.map(|c| c.to_string())
                    .unwrap_or_else(|| "signal".into())
            ),
            Reason::UnaskedChange => "Claude Code may have changed files without asking you, so the session was stopped. Review the changes, then start a new session.".into(),
            Reason::Cancelled => "Stopped.".into(),
        }
    }

    /// The fix action's label.
    pub fn fix(&self) -> &'static str {
        match self {
            Reason::NotInstalled => "Install Claude Code…",
            Reason::UnsafeProgram { .. } => "Choose program…",
            Reason::VersionTooOld(_) => "Update in terminal",
            Reason::VersionUnreadable | Reason::SignInNotUsed(_) => "Check again",
            Reason::NotSignedIn | Reason::SignedOut => "Sign in…",
            Reason::NotAPlan(_) => "Continue for this session",
            Reason::LimitReached { .. } => "Use the API key instead",
            Reason::SessionLimit(_) => "Show",
            Reason::BridgeFailed | Reason::ProgramExited(_) | Reason::NoFirstAnswer => "Retry",
            Reason::ProtocolMismatch(_) => "Show log",
            Reason::NoAnswer => "Stop",
            Reason::UnaskedChange => "Review changes",
            Reason::Cancelled => "",
        }
    }
}

/// How the program was found (`claude_plan` answers it as `found_by`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundBy {
    /// `ai.claude_program`.
    Setting,
    /// An entry of `PATH`.
    Path,
    /// One of the usual install folders.
    Folder,
}

impl FoundBy {
    /// The value answered over MCP.
    pub fn id(self) -> &'static str {
        match self {
            FoundBy::Setting => "setting",
            FoundBy::Path => "path",
            FoundBy::Folder => "folder",
        }
    }
}

/// The program found and checked (behaviour 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// The resolved path, links followed.
    pub path: PathBuf,
    /// How it was found.
    pub found_by: FoundBy,
}

static PROJECTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Notes the folders of the open projects (the workbench calls it when a project opens or
/// closes): no program inside one is used, and no `PATH` entry inside one is searched or passed on.
pub fn set_project_folders(folders: Vec<PathBuf>) {
    let folders = folders
        .into_iter()
        .map(|f| f.canonicalize().unwrap_or(f))
        .collect();
    if let Ok(mut p) = PROJECTS.lock() {
        *p = folders;
    }
}

/// Adds an opened project's folder to [`set_project_folders`]' list; it stays for the rest of
/// the process (a closed project's folder is no safer).
pub fn add_project_folder(folder: &Path) {
    let folder = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    if let Ok(mut p) = PROJECTS.lock()
        && !p.contains(&folder)
    {
        p.push(folder);
    }
}

/// The folders noted by [`set_project_folders`].
pub fn project_folders() -> Vec<PathBuf> {
    PROJECTS.lock().map(|p| p.clone()).unwrap_or_default()
}

fn inside(path: &Path, folders: &[PathBuf]) -> bool {
    folders.iter().any(|f| path.starts_with(f))
}

/// The usual install folders after `PATH` (behaviour 8, SPEC-0160 behaviour 2's folders).
fn install_folders(home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = home {
        for d in [
            ".local/bin",
            ".claude/local",
            ".npm-global/bin",
            ".local/node/bin",
            ".volta/bin",
            ".bun/bin",
        ] {
            dirs.push(home.join(d));
        }
    }
    for d in ["/opt/homebrew/bin", "/usr/local/bin"] {
        dirs.push(PathBuf::from(d));
    }
    dirs
}

/// The program, or why none is used (behaviour 8): the absolute `configured` path when given,
/// else the first `claude` in the absolute `PATH` entries outside the open projects, then the
/// install folders. Checks of [`check_program`] apply to the one found.
pub fn find(configured: &str) -> Result<Program, Reason> {
    let path = std::env::var_os("PATH");
    let home = std::env::var_os("HOME").map(PathBuf::from);
    #[cfg(debug_assertions)]
    let first = crate::subscription::test_programs();
    #[cfg(not(debug_assertions))]
    let first = None;
    find_in(
        configured,
        first,
        path.as_deref(),
        &install_folders(home.as_deref()),
        &project_folders(),
        own_uid(),
    )
}

/// [`find`] with its inputs named: `first` is searched before `PATH` (debug builds: the folder of
/// test stand-ins, SPEC-0160 `use_test_programs`), `folders` after it.
pub fn find_in(
    configured: &str,
    first: Option<PathBuf>,
    path: Option<&OsStr>,
    folders: &[PathBuf],
    projects: &[PathBuf],
    uid: Option<u32>,
) -> Result<Program, Reason> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        if !p.is_absolute() {
            return Err(Reason::UnsafeProgram {
                path: p,
                check: "the configured path is not absolute".into(),
            });
        }
        if std::fs::symlink_metadata(&p).is_err() {
            return Err(Reason::NotInstalled);
        }
        return check_program(&p, projects, uid).map(|path| Program {
            path,
            found_by: FoundBy::Setting,
        });
    }
    let mut candidates: Vec<(PathBuf, FoundBy)> = Vec::new();
    candidates.extend(first.map(|d| (d.join(PROGRAM), FoundBy::Folder)));
    let mut skipped = None;
    for dir in path
        .map(|p| std::env::split_paths(p).collect::<Vec<_>>())
        .unwrap_or_default()
    {
        let file = dir.join(PROGRAM);
        if !dir.is_absolute() {
            if skipped.is_none() && file.exists() {
                skipped = Some((file, "it is in a relative PATH entry"));
            }
            continue;
        }
        if inside(&dir, projects) || inside(&dir.canonicalize().unwrap_or(dir.clone()), projects) {
            if skipped.is_none() && file.exists() {
                skipped = Some((file, "it is inside a project folder"));
            }
            continue;
        }
        candidates.push((file, FoundBy::Path));
    }
    candidates.extend(folders.iter().map(|d| (d.join(PROGRAM), FoundBy::Folder)));
    for (file, found_by) in candidates {
        if std::fs::symlink_metadata(&file).is_ok() {
            return check_program(&file, projects, uid).map(|path| Program { path, found_by });
        }
    }
    Err(match skipped {
        Some((path, check)) => Reason::UnsafeProgram {
            path,
            check: check.into(),
        },
        None => Reason::NotInstalled,
    })
}

/// The checks of behaviour 8 on one found file: once links are resolved a regular executable file,
/// owned by the person or by root, not writable by group or others, not inside a project folder.
/// The resolved path.
pub fn check_program(
    file: &Path,
    projects: &[PathBuf],
    uid: Option<u32>,
) -> Result<PathBuf, Reason> {
    let fail = |check: &str| Reason::UnsafeProgram {
        path: file.to_path_buf(),
        check: check.into(),
    };
    let real = file
        .canonicalize()
        .map_err(|_| fail("the file or its link target is missing"))?;
    if inside(&real, projects) {
        return Err(fail("it is inside a project folder"));
    }
    let meta = std::fs::metadata(&real).map_err(|_| fail("it cannot be read"))?;
    if !meta.is_file() {
        return Err(fail("it is not a regular file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = meta.mode();
        if mode & 0o111 == 0 {
            return Err(fail("it is not executable"));
        }
        if mode & 0o022 != 0 {
            return Err(fail("it is writable by group or others"));
        }
        if meta.uid() != 0 && Some(meta.uid()) != uid {
            return Err(fail("it is owned by another user"));
        }
    }
    #[cfg(not(unix))]
    let _ = uid;
    Ok(real)
}

fn own_uid() -> Option<u32> {
    ferris_idea_core::shell_env::own_account().map(|(uid, _)| uid)
}

/// Claude Code's environment from Ferris IDEA's own `env` (behaviour 13): only the [`PASSED`]
/// names; `PATH` without relative entries and project folders; `USER` and `LOGNAME` set to
/// `account` when missing; [`CONFIG_DIR_VAR`] only as given; `TERM=dumb`.
pub fn environment(
    env: &[(OsString, OsString)],
    projects: &[PathBuf],
    account: Option<&str>,
) -> Vec<(OsString, OsString)> {
    let get = |name: &str| {
        env.iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    };
    let mut out: Vec<(OsString, OsString)> = Vec::new();
    for name in PASSED {
        let value = match name {
            "PATH" => get(name).map(|p| {
                let kept: Vec<PathBuf> = std::env::split_paths(&p)
                    .filter(|d| d.is_absolute() && !inside(d, projects))
                    .collect();
                std::env::join_paths(kept).unwrap_or_default()
            }),
            "USER" | "LOGNAME" => get(name).or_else(|| account.map(OsString::from)),
            _ => get(name),
        };
        if let Some(v) = value {
            out.push((name.into(), v));
        }
    }
    if let Some(v) = get(CONFIG_DIR_VAR) {
        out.push((CONFIG_DIR_VAR.into(), v));
    }
    out.push(("TERM".into(), "dumb".into()));
    out
}

/// The sign-in token the Claude Agent got from the vault inside its sandbox (`SPEC-0368` v2.3
/// behaviour 39): read once by `ferris-idea claude-acp` from its own environment, never by the
/// window, so a token in the person's shell never reaches Claude Code (behaviour 13).
static SIGN_IN_TOKEN: OnceLock<String> = OnceLock::new();

/// Takes the sign-in token ([`ferris_idea_core::agent_host::claude_adapter::OAUTH_TOKEN_VAR`])
/// from this process's environment for the Claude Code it starts; only `ferris-idea claude-acp`,
/// which the host starts in the sandbox with the token from the vault, calls it.
pub fn take_sign_in_token() {
    use ferris_idea_core::agent_host::claude_adapter::OAUTH_TOKEN_VAR;
    if let Some(t) = std::env::var(OAUTH_TOKEN_VAR)
        .ok()
        .filter(|t| !t.is_empty())
    {
        let _ = SIGN_IN_TOKEN.set(t);
    }
}

/// What Claude Code gets besides [`environment`] when the Claude Agent has its sign-in token
/// (behaviour 39): the token, and Claude Code's own switches that keep credentials out of the
/// processes it starts (Bash commands, hooks, MCP servers): `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB`
/// and `CLAUDE_CODE_MCP_ALLOWLIST_ENV`. Nothing without a token.
pub fn sign_in_environment(token: Option<&str>) -> Vec<(OsString, OsString)> {
    use ferris_idea_core::agent_host::claude_adapter::OAUTH_TOKEN_VAR;
    match token {
        Some(t) => vec![
            (OAUTH_TOKEN_VAR.into(), t.into()),
            ("CLAUDE_CODE_SUBPROCESS_ENV_SCRUB".into(), "1".into()),
            ("CLAUDE_CODE_MCP_ALLOWLIST_ENV".into(), "1".into()),
        ],
        None => Vec::new(),
    }
}

/// Whether `claude-acp` took a sign-in token (behaviour 39).
pub fn has_sign_in_token() -> bool {
    SIGN_IN_TOKEN.get().is_some()
}

/// [`sign_in_environment`] of this process.
pub fn own_sign_in_environment() -> Vec<(OsString, OsString)> {
    sign_in_environment(SIGN_IN_TOKEN.get().map(String::as_str))
}

/// [`environment`] of this process.
pub fn own_environment() -> Vec<(OsString, OsString)> {
    let env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    let account = ferris_idea_core::shell_env::own_account().map(|(_, name)| name);
    environment(&env, &project_folders(), account.as_deref())
}

static RUN: AtomicU64 = AtomicU64::new(0);

/// Runs `program args` with the environment of behaviour 13, without a shell, in an empty folder
/// of its own; its standard output (at most 64 KiB), or `None` when it could not start or took
/// longer than `timeout` (then it is ended).
fn run_short(program: &Path, args: &[&str], timeout: Duration) -> Option<Vec<u8>> {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-claude-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).ok()?;
    let out = (|| {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(&dir)
            .env_clear()
            .envs(own_environment())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut stdout = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = (&mut stdout).take(64 * 1024).read_to_end(&mut buf);
            buf
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if start.elapsed() < timeout => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        reader.join().ok()
    })();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

type VersionKey = (PathBuf, u64, Option<SystemTime>);
static VERSIONS: Mutex<Option<HashMap<VersionKey, Result<Version, Reason>>>> = Mutex::new(None);

/// The program's version, checked against [`TESTED_VERSION`] (behaviour 9); kept per path, size
/// and modification time.
pub fn version(program: &Path) -> Result<Version, Reason> {
    let meta = std::fs::metadata(program).ok();
    let key = (
        program.to_path_buf(),
        meta.as_ref().map_or(0, |m| m.len()),
        meta.and_then(|m| m.modified().ok()),
    );
    if let Some(v) = VERSIONS
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned()))
    {
        return v;
    }
    let v = run_short(program, &["--version"], VERSION_TIMEOUT)
        .and_then(|out| Version::parse(&String::from_utf8_lossy(&out)))
        .ok_or(Reason::VersionUnreadable)
        .and_then(|v| {
            if v < TESTED_VERSION {
                Err(Reason::VersionTooOld(v))
            } else {
                Ok(v)
            }
        });
    if let Ok(mut m) = VERSIONS.lock() {
        m.get_or_insert_with(HashMap::new).insert(key, v.clone());
    }
    v
}

/// The fields of `claude auth status --json` Ferris IDEA reads (behaviour 11). Every other field
/// — the email address, the organisation, folders, whatever a later version adds — is skipped by
/// the parser and never kept, shown, logged or stored (S8).
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthWire {
    logged_in: Option<bool>,
    auth_method: Option<String>,
    api_provider: Option<String>,
    subscription_type: Option<String>,
    plan_tier: Option<String>,
    login_expires_at: Option<TimeWire>,
    stored_claude_ai_login: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum TimeWire {
    Number(f64),
    Text(String),
}

/// What the sign-in check says (behaviour 11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInState {
    /// Signed in with a Claude plan; its name when Claude Code gives one.
    Plan(Option<String>),
    /// Signed in to the Anthropic Console.
    Console,
    /// Claude Code uses another provider.
    OtherProvider(String),
    /// A plan sign-in is stored, but Claude Code did not find it.
    StoredNotUsed,
    /// Not signed in.
    NotSignedIn,
}

/// The sign-in check's result (behaviour 11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIn {
    /// What the check says.
    pub state: SignInState,
    /// When the sign-in ends, Unix seconds; only for the line of [`SignIn::ending_line`], never
    /// logged, kept past the check or answered over MCP.
    pub expires_at: Option<u64>,
}

/// Keeps a value Claude Code gives as a short plain name (it is untrusted text).
pub fn plain(value: &str) -> Option<String> {
    let v = value.trim();
    (!v.is_empty()
        && v.len() <= 40
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.')))
    .then(|| v.to_owned())
}

fn capitalised(value: &str) -> String {
    let mut c = value.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl SignIn {
    /// Reads `claude auth status --json`'s answer through the allowlist; `None` when it is no
    /// JSON object.
    pub fn parse(answer: &[u8]) -> Option<SignIn> {
        let w: AuthWire = serde_json::from_slice(answer).ok()?;
        let first_party = w.api_provider.as_deref().is_none_or(|p| p == "firstParty");
        let state = if w.logged_in == Some(true) {
            if !first_party {
                SignInState::OtherProvider(
                    w.api_provider
                        .as_deref()
                        .and_then(plain)
                        .unwrap_or_else(|| "another provider".into()),
                )
            } else if w.auth_method.as_deref() == Some("claude.ai") {
                SignInState::Plan(
                    w.subscription_type
                        .as_deref()
                        .and_then(plain)
                        .or_else(|| w.plan_tier.as_deref().and_then(plain))
                        .map(|p| capitalised(&p)),
                )
            } else {
                SignInState::Console
            }
        } else if w.stored_claude_ai_login == Some(true) {
            SignInState::StoredNotUsed
        } else {
            SignInState::NotSignedIn
        };
        let expires_at = match w.login_expires_at {
            Some(TimeWire::Number(n)) if n.is_finite() && n > 0.0 => {
                // Milliseconds when the number is too large for seconds.
                Some(if n > 1e11 { n / 1000.0 } else { n } as u64)
            }
            Some(TimeWire::Text(t)) => iso_seconds(&t),
            _ => None,
        };
        Some(SignIn { state, expires_at })
    }

    /// Whether Claude Code is signed in with a plan.
    pub fn is_plan(&self) -> bool {
        matches!(self.state, SignInState::Plan(_))
    }

    /// The status block's sentence.
    pub fn sentence(&self) -> String {
        match &self.state {
            SignInState::Plan(Some(p)) => format!("Signed in with your Claude plan ({p})"),
            SignInState::Plan(None) => "Signed in with your Claude plan".into(),
            SignInState::Console => "Signed in to the Anthropic Console — use is billed to that \
account, not to a plan"
                .into(),
            SignInState::OtherProvider(p) => format!("Claude Code uses {p} — not your plan"),
            SignInState::StoredNotUsed => {
                "A plan sign-in is stored but Claude Code did not find it".into()
            }
            SignInState::NotSignedIn => "Not signed in".into(),
        }
    }

    /// Why a plan session cannot start with this sign-in, if it cannot.
    pub fn reason(&self) -> Option<Reason> {
        match &self.state {
            SignInState::Plan(_) => None,
            SignInState::Console | SignInState::OtherProvider(_) => {
                Some(Reason::NotAPlan(self.sentence()))
            }
            SignInState::StoredNotUsed => Some(Reason::SignInNotUsed(None)),
            SignInState::NotSignedIn => Some(Reason::NotSignedIn),
        }
    }

    /// "Your Claude Code sign-in ends on <date>" when that is less than 7 days after `now`.
    pub fn ending_line(&self, now: u64) -> Option<String> {
        let at = self.expires_at?;
        (at >= now && at - now < 7 * 86_400)
            .then(|| format!("Your Claude Code sign-in ends on {}", date_of(at)))
    }
}

/// Asks Claude Code whether it is signed in (behaviour 11): `None` when it gave no readable answer.
pub fn sign_in(program: &Path) -> Option<SignIn> {
    run_short(program, &["auth", "status", "--json"], AUTH_TIMEOUT).and_then(|o| SignIn::parse(&o))
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DDTHH:MM:SS…` (UTC) as Unix seconds.
fn iso_seconds(text: &str) -> Option<u64> {
    let t = text.trim();
    let num = |r: std::ops::Range<usize>| t.get(r)?.parse::<u32>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = if t.len() >= 19 {
        (num(11..13)?, num(14..16)?, num(17..19)?)
    } else {
        (0, 0, 0)
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let days = days_from_civil(y as i64, m, d);
    u64::try_from(days * 86_400 + (hh * 3600 + mm * 60 + ss) as i64).ok()
}

/// Unix seconds as `YYYY-MM-DD HH:MM UTC`: the adapter's sandbox has no local time zone.
pub(crate) fn utc_time(secs: u64) -> String {
    let (h, m) = (secs / 3600 % 24, secs / 60 % 60);
    format!("{} {h:02}:{m:02} UTC", date_of(secs))
}

/// Unix seconds as `YYYY-MM-DD` (UTC).
fn date_of(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The program, its version and its sign-in, checked now (behaviours 8, 9 and 11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The program found, or why none is used.
    pub program: Result<Program, Reason>,
    /// Its version, once a program is found.
    pub version: Option<Result<Version, Reason>>,
    /// The sign-in, once the version is supported; `None` when not asked or unreadable.
    pub sign_in: Option<SignIn>,
}

impl Check {
    /// Runs the checks with `configured` as `ai.claude_program`.
    pub fn run(configured: &str) -> Check {
        let program = find(configured);
        let version = program.as_ref().ok().map(|p| version(&p.path));
        let sign_in = match (&program, &version) {
            (Ok(p), Some(Ok(_))) => sign_in(&p.path),
            _ => None,
        };
        Check {
            program,
            version,
            sign_in,
        }
    }

    /// Why a plan session cannot start now; `None` when it can.
    pub fn reason(&self) -> Option<Reason> {
        if let Err(r) = &self.program {
            return Some(r.clone());
        }
        if let Some(Err(r)) = &self.version {
            return Some(r.clone());
        }
        match &self.sign_in {
            Some(s) => s.reason(),
            None => Some(Reason::NotSignedIn),
        }
    }

    /// The status block's lines (behaviours 9 and 11).
    pub fn lines(&self, now: u64) -> Vec<String> {
        let mut out = Vec::new();
        match (&self.program, &self.version) {
            (Err(r), _) | (Ok(_), Some(Err(r))) => out.push(r.sentence()),
            (Ok(p), Some(Ok(v))) => {
                let newer = if v.newer_than_tested() {
                    format!(" — newer than tested ({TESTED_VERSION})")
                } else {
                    String::new()
                };
                out.push(format!("Claude Code {v} at {}{newer}", p.path.display()));
                if let Some(dir) = std::env::var_os(CONFIG_DIR_VAR).filter(|d| !d.is_empty()) {
                    out.push(format!(
                        "Claude Code's configuration folder: {}",
                        PathBuf::from(dir).display()
                    ));
                }
                match &self.sign_in {
                    Some(s) => {
                        out.push(s.sentence());
                        out.extend(s.ending_line(now));
                    }
                    None => out.push("Claude Code's sign-in could not be checked".into()),
                }
            }
            (Ok(_), None) => {}
        }
        out
    }
}

/// The latest check for the settings' status block and waiting sessions (behaviours 8, 11, 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// The check, with the sign-in's end time dropped (behaviour 11).
    pub check: Check,
    /// The status block's lines as they were at the check.
    pub lines: Vec<String>,
    /// When it was checked, Unix seconds.
    pub at: u64,
}

/// The latest check per `ai.claude_program` value, so a watch of an earlier value never shows.
static LATEST: Mutex<Option<HashMap<String, Status>>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static WATCH: AtomicU64 = AtomicU64::new(0);

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Runs the checks now and keeps the result as [`latest`] (behaviours 8, 9, 11; Check again).
pub fn check_now(configured: &str) -> Status {
    let mut check = Check::run(configured);
    let at = now_secs();
    let lines = check.lines(at);
    if let Some(s) = check.sign_in.as_mut() {
        s.expires_at = None;
    }
    let status = Status { check, lines, at };
    if let Ok(mut l) = LATEST.lock() {
        l.get_or_insert_with(HashMap::new)
            .insert(configured.trim().to_owned(), status.clone());
    }
    GENERATION.fetch_add(1, Ordering::Relaxed);
    status
}

/// The latest check with `configured` as `ai.claude_program`, if any ran.
pub fn latest(configured: &str) -> Option<Status> {
    LATEST
        .lock()
        .ok()
        .and_then(|l| l.as_ref().and_then(|m| m.get(configured.trim()).cloned()))
}

/// Counts the checks, so a view redraws when it changed.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// While an install or sign-in terminal is open (behaviours 10 and 12): checks every `every` for
/// at most `limit`, until a plan session could start or a newer watch begins.
pub fn watch(configured: String, every: Duration, limit: Duration) {
    let id = WATCH.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        let start = Instant::now();
        while start.elapsed() < limit && WATCH.load(Ordering::Relaxed) == id {
            std::thread::sleep(every);
            if WATCH.load(Ordering::Relaxed) != id {
                break;
            }
            if check_now(&configured).check.reason().is_none() {
                break;
            }
        }
    });
}

/// Ends a running [`watch`] (the terminal tab closed).
pub fn stop_watch() {
    WATCH.fetch_add(1, Ordering::Relaxed);
}

/// One of Anthropic's install ways, typed into a terminal and not run (behaviour 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallWay {
    /// Its name in the sheet.
    pub name: &'static str,
    /// The command as Anthropic's setup page gives it.
    pub command: &'static str,
}

/// Anthropic's install ways on this system (behaviour 10).
pub fn install_ways() -> &'static [InstallWay] {
    if cfg!(windows) {
        &[
            InstallWay {
                name: "Native installer",
                command: "irm https://claude.ai/install.ps1 | iex",
            },
            InstallWay {
                name: "npm",
                command: "npm install -g @anthropic-ai/claude-code",
            },
        ]
    } else {
        &[
            InstallWay {
                name: "Native installer",
                command: "curl -fsSL https://claude.ai/install.sh | bash",
            },
            InstallWay {
                name: "Homebrew",
                command: "brew install --cask claude-code",
            },
            InstallWay {
                name: "npm",
                command: "npm install -g @anthropic-ai/claude-code",
            },
        ]
    }
}

/// The command a terminal tab runs for `args` of `program` (behaviour 12): `claude …` when the
/// first `claude` on `PATH` is this program, else its full path in quotes.
pub fn terminal_command(program: &Path, args: &str) -> String {
    let on_path = std::env::var_os("PATH")
        .and_then(|p| ferris_idea_core::shell_env::find_in(&p, PROGRAM))
        .and_then(|p| p.canonicalize().ok())
        .is_some_and(|p| p == program);
    let name = if on_path {
        "claude".to_owned()
    } else {
        format!("'{}'", program.display().to_string().replace('\'', "'\\''"))
    };
    format!("{name} {args}")
}

/// `claude auth login` for the Sign in… terminal (behaviour 12).
pub fn sign_in_command(program: &Path) -> String {
    terminal_command(program, "auth login")
}

/// `claude setup-token` for the private terminal tab of the Claude Agent's sign-in token (v2.5
/// behaviour 12a): the full path in quotes when the program is outside `PATH`.
pub fn setup_token_command(program: &Path) -> String {
    terminal_command(program, "setup-token")
}

/// `claude auth logout` for Sign out (behaviour 12).
pub fn sign_out_command(program: &Path) -> String {
    terminal_command(program, "auth logout")
}

/// `claude update` for a version that is too old (behaviour 33).
pub fn update_command(program: &Path) -> String {
    terminal_command(program, "update")
}

/// The Claude Code a hosted Claude ACP adapter runs (behaviour 37): found as behaviour 8 says
/// with `configured` as `ai.claude_program`, and of a supported version (behaviour 9).
pub fn adapter_program_for(
    configured: &str,
) -> Result<PathBuf, ferris_idea_core::agent_host::claude_adapter::Unusable> {
    let unusable = |r: Reason| ferris_idea_core::agent_host::claude_adapter::Unusable {
        code: r.code(),
        sentence: r.sentence(),
    };
    let program = find(configured).map_err(unusable)?;
    version(&program.path).map_err(unusable)?;
    Ok(program.path)
}

/// [`adapter_program_for`] with `ai.claude_program` of the saved settings: the finder the app
/// gives the agent host (`ferris_idea_core::agent_host::claude_adapter::set_finder`).
pub fn adapter_program() -> Result<PathBuf, ferris_idea_core::agent_host::claude_adapter::Unusable>
{
    let configured = ferris_idea_core::ide_settings_file()
        .map(|f| ferris_idea_core::load_ide_settings(&f).ai.claude_program)
        .unwrap_or_default();
    adapter_program_for(&configured)
}

/// A new session folder for a Claude Agent below the system's temporary folder (the person's own
/// on macOS), not yet created: the name is short so that the bridge socket inside it, resolved,
/// stays within the 103 bytes of a Unix socket path (`SPEC-0347` behaviour 9c); 60 random bits.
pub fn session_folder() -> PathBuf {
    let id: String = ferris_idea_core::random::uuid_v4()
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(16)
        .collect();
    std::env::temp_dir().join(format!("fi-claude-{id}"))
}

/// What a Claude Agent's process sandbox allows besides the workspace (behaviour S9 with
/// `SPEC-0347`): its own session folder and Claude Code's own settings (`~/.claude`,
/// `~/.claude.json`, those that exist) to change, and of the network only Anthropic's API through
/// the allowlist proxy. Nothing else of the home folder, and no telemetry hosts; of the Unix
/// sockets only the bridge's own in the session folder (v2.3 behaviour 39).
pub fn sandbox(folder: &Path, home: Option<&Path>) -> ferris_idea_core::agent_host::AgentSandbox {
    let mut write = vec![folder.to_path_buf()];
    if let Some(home) = home {
        write.extend(
            [home.join(".claude"), home.join(".claude.json")]
                .into_iter()
                .filter(|p| p.exists()),
        );
    }
    ferris_idea_core::agent_host::AgentSandbox {
        read: Vec::new(),
        write,
        hosts: vec!["api.anthropic.com".into()],
        listen_loopback: false,
        keychain: false,
        // The adapter's bridge socket, the one Unix socket of the sandbox (behaviour 39).
        unix_socket: Some(folder.join(crate::claude_acp::SOCKET)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-claude-plan-{name}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    #[cfg(unix)]
    fn program(dir: &Path, script: &str, mode: u32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join(PROGRAM);
        std::fs::write(&p, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
        p
    }

    fn uid() -> Option<u32> {
        own_uid()
    }

    /// AK-5: a `claude` in a project folder, in a relative `PATH` entry, world-writable, or a link
    /// into a project is not used and names its reason; the configured path wins.
    #[cfg(unix)]
    #[test]
    fn finding_refuses_programs_a_project_could_plant() {
        let project = folder("project");
        let good = folder("good");
        let planted = program(&project, "exit 0", 0o755);
        let real = program(&good, "exit 0", 0o755);
        let projects = [project.clone()];
        // A PATH entry inside the project is not searched; the good folder after it is used.
        let path = std::env::join_paths([project.clone(), good.clone()]).unwrap();
        let found = find_in("", None, Some(&path), &[], &projects, uid()).unwrap();
        assert_eq!(found.path, real);
        assert_eq!(found.found_by, FoundBy::Path);
        // Only the project entry: named, not used.
        let path = std::env::join_paths([project.clone()]).unwrap();
        let err = find_in("", None, Some(&path), &[], &projects, uid()).unwrap_err();
        assert_eq!(err.code(), "unsafe_program");
        assert!(
            err.sentence().contains("inside a project folder"),
            "{err:?}"
        );
        // A relative entry.
        let err = find_in("", None, Some(OsStr::new("relative/bin")), &[], &[], uid());
        assert!(matches!(err, Err(Reason::NotInstalled)), "{err:?}");
        // World-writable.
        let loose = folder("loose");
        program(&loose, "exit 0", 0o777);
        let path = std::env::join_paths([loose.clone()]).unwrap();
        let err = find_in("", None, Some(&path), &[], &[], uid()).unwrap_err();
        assert!(
            err.sentence().contains("writable by group or others"),
            "{err:?}"
        );
        // A link outside pointing into the project.
        let links = folder("links");
        std::os::unix::fs::symlink(&planted, links.join(PROGRAM)).unwrap();
        let path = std::env::join_paths([links.clone()]).unwrap();
        let err = find_in("", None, Some(&path), &[], &projects, uid()).unwrap_err();
        assert!(
            err.sentence().contains("inside a project folder"),
            "{err:?}"
        );
        // Another owner.
        let err = check_program(&real, &[], uid().map(|u| u + 1)).unwrap_err();
        assert!(err.sentence().contains("another user"), "{err:?}");
        // The configured path wins, and must be absolute.
        let path = std::env::join_paths([good.clone()]).unwrap();
        let other = folder("other");
        let configured = program(&other, "exit 0", 0o755);
        let found = find_in(
            configured.to_str().unwrap(),
            None,
            Some(&path),
            &[],
            &[],
            uid(),
        )
        .unwrap();
        assert_eq!((found.path, found.found_by), (configured, FoundBy::Setting));
        assert_eq!(
            find_in("bin/claude", None, Some(&path), &[], &[], uid())
                .unwrap_err()
                .code(),
            "unsafe_program"
        );
        // The install folders after PATH.
        let home = folder("home");
        std::fs::create_dir_all(home.join(".local/bin")).unwrap();
        let in_home = program(&home.join(".local/bin"), "exit 0", 0o755);
        let found = find_in("", None, None, &install_folders(Some(&home)), &[], uid()).unwrap();
        assert_eq!((found.path, found.found_by), (in_home, FoundBy::Folder));
        for d in [project, good, loose, links, other, home] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// AK-6: versions 2.1.333, 2.1.334, 2.2.0 and garbage.
    #[cfg(unix)]
    #[test]
    fn versions_are_checked_against_the_tested_one() {
        assert_eq!(
            Version::parse("2.1.334 (Claude Code)\n"),
            Some(Version(2, 1, 334))
        );
        for bad in [
            "garbage",
            "2.1 (Claude Code)",
            "2.1.x (Claude Code)",
            "2.1.334",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        let cases = [
            ("2.1.333 (Claude Code)", Err("version_too_old")),
            ("2.1.334 (Claude Code)", Ok(false)),
            ("2.2.0 (Claude Code)", Ok(true)),
            ("garbage", Err("version_unreadable")),
        ];
        for (answer, want) in cases {
            let dir = folder("version");
            let p = program(&dir, &format!("echo '{answer}'"), 0o755);
            let got = version(&p)
                .map(|v| v.newer_than_tested())
                .map_err(|r| r.code());
            assert_eq!(got, want, "{answer}");
            let _ = std::fs::remove_dir_all(dir);
        }
        assert_eq!(
            Reason::VersionTooOld(Version(2, 1, 333)).sentence(),
            "Claude Code 2.1.333 is older than 2.1.334."
        );
    }

    /// AK-19: the adapter gets the configured program only when its version is supported; a
    /// `claude` of version 2.1.44 (the adapter's bundled copy) keeps it from starting.
    #[cfg(unix)]
    #[test]
    fn the_adapter_gets_a_found_program_of_a_supported_version() {
        let dir = folder("adapter");
        let p = program(&dir, "echo '2.1.44 (Claude Code)'", 0o755);
        let refused = adapter_program_for(p.to_str().unwrap()).unwrap_err();
        assert_eq!(refused.code, "version_too_old");
        assert_eq!(
            refused.sentence,
            "Claude Code 2.1.44 is older than 2.1.334."
        );
        let _ = std::fs::remove_dir_all(dir);
        let dir = folder("adapter-ok");
        let p = program(&dir, "echo '2.1.334 (Claude Code)'", 0o755);
        assert_eq!(adapter_program_for(p.to_str().unwrap()), Ok(p.clone()));
        let _ = std::fs::remove_dir_all(dir);
        let missing = adapter_program_for("/nowhere/claude").unwrap_err();
        assert!(
            ["not_installed", "unsafe_program"].contains(&missing.code),
            "{missing:?}"
        );
    }

    /// AK-15 (the check's part): each code a stand-in's `--version` or `auth status` answer
    /// produces, with its sentence and fix; every code of behaviour 33 has both.
    #[cfg(unix)]
    #[test]
    fn each_check_code_comes_from_a_stand_in_with_its_sentence_and_fix() {
        let auth = |json: &str| {
            format!(
                "case \"$1\" in\n--version) echo '2.1.334 (Claude Code)';;\nauth) echo '{json}';;\nesac"
            )
        };
        let cases = [
            (
                "echo '2.1.44 (Claude Code)'".to_owned(),
                "version_too_old",
                "Update in terminal",
            ),
            (
                "echo 'garbage'".to_owned(),
                "version_unreadable",
                "Check again",
            ),
            (auth(r#"{"loggedIn":false}"#), "not_signed_in", "Sign in…"),
            (
                auth(r#"{"loggedIn":true,"authMethod":"console","apiProvider":"firstParty"}"#),
                "not_a_plan",
                "Continue for this session",
            ),
            (
                auth(r#"{"loggedIn":false,"storedClaudeAiLogin":true}"#),
                "sign_in_not_used",
                "Check again",
            ),
        ];
        for (script, code, fix) in cases {
            let dir = folder("codes");
            let p = program(&dir, &script, 0o755);
            let reason = Check::run(p.to_str().unwrap()).reason().expect(code);
            assert_eq!((reason.code(), reason.fix()), (code, fix), "{script}");
            assert!(!reason.sentence().is_empty());
            let _ = std::fs::remove_dir_all(dir);
        }
        let dir = folder("codes-unsafe");
        let p = program(&dir, "echo '2.1.334 (Claude Code)'", 0o777);
        let reason = Check::run(p.to_str().unwrap()).reason().unwrap();
        assert_eq!(
            (reason.code(), reason.fix()),
            ("unsafe_program", "Choose program…")
        );
        let _ = std::fs::remove_dir_all(dir);
        let none = find_in("", None, Some(OsStr::new("")), &[], &[], uid()).unwrap_err();
        assert_eq!(
            (none.code(), none.fix()),
            ("not_installed", "Install Claude Code…")
        );
        // The rest come from the stream (`claude_session`, `claude_acp`) and the session limit;
        // each still has its one sentence and fix, and only Stop has no card.
        for r in [
            Reason::SignedOut,
            Reason::LimitReached {
                window: "weekly".into(),
                until: "Mon 10:00".into(),
            },
            Reason::SessionLimit(2),
            Reason::BridgeFailed,
            Reason::ProtocolMismatch(Some(Version(2, 1, 334))),
            Reason::NoAnswer,
            Reason::ProgramExited(Some(1)),
        ] {
            assert!(!r.sentence().is_empty() && !r.fix().is_empty(), "{r:?}");
        }
        assert_eq!(Reason::Cancelled.fix(), "");
    }

    /// AK-7: the four sentences; no account detail is kept; `planTier` names the plan when
    /// `subscriptionType` is absent; a stored sign-in not found; the ending line.
    #[test]
    fn sign_in_reads_only_the_allowed_fields() {
        let full = r#"{"analyticsDisabled":false,"apiProvider":"firstParty","authMethod":"claude.ai",
            "configDirectory":"/Users/someone/.claude","consoleProfileSignInOffered":false,
            "email":"someone@example.com","loggedIn":true,"loginExpiresAt":"2026-12-09T10:00:00Z",
            "orgId":"org-123","orgName":"Example Org","planTier":"max_20x",
            "projectsDirectory":"/Users/someone/.claude/projects","storedClaudeAiLogin":true,
            "storedLoginOrganizationUuid":"0000-1111","subscriptionType":"max"}"#;
        let s = SignIn::parse(full.as_bytes()).unwrap();
        assert_eq!(s.sentence(), "Signed in with your Claude plan (Max)");
        assert!(s.reason().is_none());
        let kept = format!("{s:?} {}", s.sentence());
        for secret in [
            "someone@example.com",
            "org-123",
            "Example Org",
            "0000-1111",
            "/Users/someone",
        ] {
            assert!(!kept.contains(secret), "{secret} kept: {kept}");
        }
        let now = iso_seconds("2026-12-06T10:00:00Z").unwrap();
        assert_eq!(
            s.ending_line(now).as_deref(),
            Some("Your Claude Code sign-in ends on 2026-12-09")
        );
        assert_eq!(s.ending_line(now - 30 * 86_400), None, "far away");
        let tier = SignIn::parse(
            br#"{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","planTier":"pro"}"#,
        )
        .unwrap();
        assert_eq!(tier.sentence(), "Signed in with your Claude plan (Pro)");
        let console = SignIn::parse(
            br#"{"loggedIn":true,"authMethod":"console","apiProvider":"firstParty"}"#,
        )
        .unwrap();
        assert!(console.sentence().contains("Anthropic Console"));
        assert_eq!(console.reason().unwrap().code(), "not_a_plan");
        let cloud =
            SignIn::parse(br#"{"loggedIn":true,"authMethod":"none","apiProvider":"bedrock"}"#)
                .unwrap();
        assert_eq!(cloud.sentence(), "Claude Code uses bedrock — not your plan");
        let out = SignIn::parse(br#"{"loggedIn":false,"authMethod":"none"}"#).unwrap();
        assert_eq!(
            (out.sentence().as_str(), out.reason().unwrap().code()),
            ("Not signed in", "not_signed_in")
        );
        let stored = SignIn::parse(br#"{"loggedIn":false,"storedClaudeAiLogin":true}"#).unwrap();
        assert_eq!(stored.reason().unwrap().code(), "sign_in_not_used");
        assert!(SignIn::parse(b"not json").is_none());
        // A hostile provider name is not shown as given.
        let odd =
            SignIn::parse(br#"{"loggedIn":true,"apiProvider":"evil\u001b[31m; rm -rf"}"#).unwrap();
        assert_eq!(
            odd.sentence(),
            "Claude Code uses another provider — not your plan"
        );
    }

    /// v2.3 AK-27 (behaviour 39): Claude Code gets the sign-in token and the two scrub switches
    /// only from a token `claude-acp` took; the allowlist of behaviour 13 still drops one in the
    /// own environment; the sandbox names the bridge socket of the session folder, whose resolved
    /// path fits a socket address.
    #[test]
    fn the_sign_in_token_reaches_claude_code_only_from_the_agent() {
        use ferris_idea_core::agent_host::claude_adapter::OAUTH_TOKEN_VAR;
        assert!(sign_in_environment(None).is_empty());
        let with = sign_in_environment(Some("dummy-token"));
        let get = |k: &str| {
            with.iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.to_string_lossy().into_owned())
        };
        assert_eq!(get(OAUTH_TOKEN_VAR).as_deref(), Some("dummy-token"));
        assert_eq!(
            get("CLAUDE_CODE_SUBPROCESS_ENV_SCRUB").as_deref(),
            Some("1")
        );
        assert_eq!(get("CLAUDE_CODE_MCP_ALLOWLIST_ENV").as_deref(), Some("1"));
        assert_eq!(with.len(), 3);
        let own: Vec<(OsString, OsString)> = vec![(OAUTH_TOKEN_VAR.into(), "shell".into())];
        assert!(
            !environment(&own, &[], None)
                .iter()
                .any(|(k, _)| k == OAUTH_TOKEN_VAR)
        );

        let folder = session_folder();
        assert!(!folder.exists());
        std::fs::create_dir_all(&folder).unwrap();
        let socket = folder
            .canonicalize()
            .unwrap()
            .join(crate::claude_acp::SOCKET);
        assert!(
            // SPEC-0347 behaviour 9c: 103 bytes, `sun_path` with its NUL on macOS.
            socket.as_os_str().len() <= 103,
            "{}",
            socket.display()
        );
        let sandbox = sandbox(&folder, None);
        assert_eq!(
            sandbox.unix_socket,
            Some(folder.join(crate::claude_acp::SOCKET))
        );
        assert_eq!(sandbox.write, std::slice::from_ref(&folder));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// AK-9 (environment part): only the allowlist, even with keys in Ferris IDEA's own
    /// environment; `USER` and `LOGNAME` filled in; `CLAUDE_CONFIG_DIR` only as given.
    #[test]
    fn the_environment_is_an_allowlist() {
        let project = PathBuf::from("/work/project");
        let own: Vec<(OsString, OsString)> = [
            (
                "PATH",
                "/usr/bin:relative:/work/project/bin:/opt/homebrew/bin",
            ),
            ("HOME", "/Users/p"),
            ("ANTHROPIC_API_KEY", "sk-ant-secret"),
            ("ANTHROPIC_AUTH_TOKEN", "t"),
            ("CLAUDE_CODE_OAUTH_TOKEN", "o"),
            ("ANTHROPIC_BASE_URL", "http://proxy"),
            ("CLAUDE_CODE_SIMPLE", "1"),
            ("CLAUDE_CODE_USE_BEDROCK", "1"),
            ("GITHUB_TOKEN", "g"),
            ("LANG", "de_DE.UTF-8"),
            ("TERM", "xterm-256color"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
        let env = environment(&own, std::slice::from_ref(&project), Some("person"));
        let get = |k: &str| {
            env.iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.to_string_lossy().into_owned())
        };
        assert_eq!(get("PATH").as_deref(), Some("/usr/bin:/opt/homebrew/bin"));
        assert_eq!(get("USER").as_deref(), Some("person"));
        assert_eq!(get("LOGNAME").as_deref(), Some("person"));
        assert_eq!(get("TERM").as_deref(), Some("dumb"));
        assert_eq!(get("LANG").as_deref(), Some("de_DE.UTF-8"));
        assert_eq!(get(CONFIG_DIR_VAR), None, "never set by Ferris IDEA");
        for (name, value) in &env {
            let name = name.to_string_lossy();
            assert!(
                PASSED.contains(&name.as_ref()) || name == "TERM",
                "{name} passed"
            );
            assert!(!value.to_string_lossy().contains("secret"));
        }
        let mut own = own;
        own.push(("USER".into(), "me".into()));
        own.push((CONFIG_DIR_VAR.into(), "/Users/p/.claude-work".into()));
        let env = environment(&own, &[], None);
        let get = |k: &str| {
            env.iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.to_string_lossy().into_owned())
        };
        assert_eq!(get("USER").as_deref(), Some("me"));
        assert_eq!(get("LOGNAME"), None, "no account to fill in");
        assert_eq!(
            get(CONFIG_DIR_VAR).as_deref(),
            Some("/Users/p/.claude-work")
        );
    }

    /// The stand-in sees only the allowlist and an empty folder of its own; `auth status` is
    /// asked as `--json` and its account details stay out of the check.
    #[cfg(unix)]
    #[test]
    fn the_check_runs_the_program_with_the_allowlist() {
        let dir = folder("check");
        let seen = dir.join("seen");
        let p = program(
            &dir,
            &format!(
                "env > '{s}.env.'\"$1\"\npwd > '{s}.cwd'\ncase \"$1\" in\n--version) echo '2.1.334 (Claude Code)';;\nauth) printf '%s' \"$*\" > '{s}.auth'; echo '{{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"apiProvider\":\"firstParty\",\"subscriptionType\":\"pro\",\"email\":\"x@example.com\"}}';;\nesac",
                s = seen.display()
            ),
            0o755,
        );
        let check = Check::run(p.to_str().unwrap());
        assert_eq!(check.reason(), None, "{check:?}");
        let lines = check.lines(0).join("\n");
        assert!(lines.contains("Claude Code 2.1.334 at"), "{lines}");
        assert!(
            lines.contains("Signed in with your Claude plan (Pro)"),
            "{lines}"
        );
        assert!(!lines.contains("example.com"));
        assert_eq!(
            std::fs::read_to_string(seen.with_extension("auth")).unwrap(),
            "auth status --json"
        );
        let env = std::fs::read_to_string(seen.with_extension("env.auth")).unwrap();
        for line in env.lines() {
            let name = line.split('=').next().unwrap();
            assert!(
                PASSED.contains(&name) || ["TERM", "PWD", "SHLVL", "_", "OLDPWD"].contains(&name),
                "{name} reached the program"
            );
        }
        assert!(env.contains("TERM=dumb"));
        let cwd = std::fs::read_to_string(seen.with_extension("cwd")).unwrap();
        assert!(cwd.contains("ferris-idea-claude-"), "{cwd}");
        assert!(!Path::new(cwd.trim()).exists(), "the folder is removed");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// AK-5 (watch part), AK-8: a program appearing while the install terminal is open is found
    /// within 3 s, and the latest status follows a sign-in without any action.
    #[cfg(unix)]
    #[test]
    fn the_watch_finds_the_program_and_the_sign_in() {
        let dir = folder("watch");
        let target = dir.join(PROGRAM);
        let flag = dir.join("signed");
        let configured = target.to_str().unwrap().to_owned();
        assert_eq!(
            check_now(&configured).check.reason().unwrap().code(),
            "not_installed"
        );
        let before = generation();
        watch(
            configured.clone(),
            Duration::from_millis(100),
            Duration::from_secs(20),
        );
        program(
            &dir,
            &format!(
                "case \"$1\" in\n--version) echo '2.1.334 (Claude Code)';;\nauth) if [ -f '{f}' ]; then echo '{{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"apiProvider\":\"firstParty\",\"loginExpiresAt\":\"2026-12-09T10:00:00Z\"}}'; else echo '{{\"loggedIn\":false}}'; fi;;\nesac",
                f = flag.display()
            ),
            0o755,
        );
        let start = Instant::now();
        let code = |s: Option<Status>| s.and_then(|s| s.check.reason()).map(|r| r.code());
        while code(latest(&configured)) != Some("not_signed_in")
            && start.elapsed() < Duration::from_secs(3)
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(
            code(latest(&configured)),
            Some("not_signed_in"),
            "found within 3 s"
        );
        std::fs::write(&flag, "").unwrap();
        while latest(&configured).is_some_and(|s| s.check.reason().is_some())
            && start.elapsed() < Duration::from_secs(15)
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        let status = latest(&configured).unwrap();
        assert_eq!(status.check.reason(), None);
        assert!(generation() > before);
        assert!(
            status
                .lines
                .iter()
                .any(|l| l == "Signed in with your Claude plan")
        );
        assert_eq!(status.check.sign_in.unwrap().expires_at, None, "not kept");
        stop_watch();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn commands_and_reasons() {
        let p = PathBuf::from("/nowhere/it's/claude");
        assert_eq!(sign_in_command(&p), "'/nowhere/it'\\''s/claude' auth login");
        assert!(sign_out_command(&p).ends_with(" auth logout"));
        assert!(update_command(&p).ends_with(" update"));
        assert_eq!(
            setup_token_command(&p),
            "'/nowhere/it'\\''s/claude' setup-token"
        );
        assert!(
            install_ways()
                .iter()
                .all(|w| !w.command.contains("setup-token"))
        );
        for r in [
            Reason::NotInstalled,
            Reason::VersionUnreadable,
            Reason::NotSignedIn,
            Reason::SignInNotUsed(Some("ANTHROPIC_API_KEY".into())),
            Reason::SignedOut,
            Reason::SessionLimit(2),
            Reason::BridgeFailed,
            Reason::ProtocolMismatch(None),
            Reason::NoAnswer,
            Reason::ProgramExited(Some(1)),
        ] {
            assert!(r.sentence().ends_with('.'), "{r:?}");
            assert!(!r.fix().is_empty(), "{r:?}");
        }
        assert_eq!(
            Reason::ProtocolMismatch(None).sentence(),
            "Claude Code answered in a form Ferris IDEA does not know."
        );
        assert_eq!(
            Reason::SignInNotUsed(Some("ANTHROPIC_API_KEY".into())).sentence(),
            "Claude Code did not use your sign-in for this run: it used ANTHROPIC_API_KEY."
        );
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(
            iso_seconds("2026-12-06").map(date_of).as_deref(),
            Some("2026-12-06")
        );
    }

    #[test]
    fn the_sandbox_allows_the_session_folder_claude_codes_settings_and_anthropic_only() {
        let home = folder("home");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        let session = home.join("session");
        let s = sandbox(&session, Some(&home));
        assert_eq!(s.write, [session.clone(), home.join(".claude")]);
        assert!(s.read.is_empty());
        assert_eq!(s.hosts, ["api.anthropic.com"]);
        std::fs::write(home.join(".claude.json"), "{}").unwrap();
        let s = sandbox(&session, Some(&home));
        assert_eq!(s.write.last(), Some(&home.join(".claude.json")));
        assert_eq!(sandbox(&session, None).write, [session]);
        let _ = std::fs::remove_dir_all(&home);
    }
}
