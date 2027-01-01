//! The agent host over the Agent Client Protocol (`SPEC-0348`, ROADMAP M19.5, ADR-0013 rule 3,
//! ADR-0023 rules 2 and 9): Ferris IDEA starts an agent the user configured as a child process,
//! speaks ACP version 1 with it over stdin and stdout (JSON-RPC 2.0, one message per line), and
//! derives the agent's state from the protocol: `working`, `waiting_for_approval`,
//! `waiting_for_input`, `idle`, `done`, `failed` or `unknown`.
//!
//! Security (`SPEC-0348` behaviours 11–17): the program and its arguments come only from the
//! user's settings folder, never from the workspace or a tool call; the child gets a cleaned
//! environment (an allowlist of names, no credentials); it starts in the workspace and its session
//! is opened there; the host offers no file system, terminal or MCP capability to it; and a
//! permission request is never answered by the host on its own, and never with a standing
//! approval.
//!
//! Every hosted agent runs inside the sandbox of `SPEC-0347` (`SPEC-0348` v4 behaviours 38–42):
//! the workspace and a private temporary folder are its write roots, its own program files and
//! what the person lists under `[agent.sandbox]` its read roots, and it reaches only the listed
//! hosts, through the allowlist proxy. When the sandbox cannot be applied the agent is not
//! started, and the answer names why; there is no setting that starts it without.
//!
//! Open integration points (`SPEC-0348` open points): the shared agent configuration of M19.8 is
//! not passed on, and no hook of it is ever run here.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent_control::Starter;
use crate::notifications::{Kind, NotificationRegistry};
use crate::permissions::{GRANT_FILE, inside_workspace};
use ferris_idea_sandbox::{Policy, SandboxCommand, SandboxError, SandboxedChild};

pub mod adapter;
pub mod beat;
pub mod budget;
pub mod budget_refusal;
pub mod claude_adapter;
pub mod ending;
#[cfg(all(test, unix))]
mod ending_tests;
pub mod headless;
mod history;
#[cfg(all(test, unix))]
mod late_start_tests;
pub mod link;
#[cfg(unix)]
mod looks;
pub mod mailbox;
pub mod nested;
pub mod outside;
#[cfg(all(test, unix))]
mod outside_tests;
pub mod reported;
pub mod running_time;
pub mod session_env;
pub mod sessions;
pub mod starting;
#[cfg(test)]
mod stop_tests;
pub mod terminal;
mod terminal_size;
#[cfg(unix)]
mod tree;
pub mod vault_env;
pub mod watch;
#[cfg(test)]
mod worktree_tests;

/// The start of the detail of an agent whose process ended by itself with an error (behaviour 7;
/// the watchdog sees it as died, `SPEC-0341` v3 behaviour 19).
pub(crate) const DIED: &str = "the agent ended: ";

/// The ACP version the host speaks (behaviour 3).
pub const PROTOCOL_VERSION: u64 = 1;
/// The configuration file in the user's settings folder, beside the grant file (behaviour 11).
pub const HOST_FILE: &str = "agent-host.toml";
/// The key in the `_meta` of an agent's answer to `session/prompt` that reports the turn's use
/// per model (`SPEC-0344` v5 behaviour 29); the Claude Agent's adapter sends it.
pub const USAGE_META: &str = "ferris-idea/usage";
/// The ACP extension notification with a session's models that the Claude Agent's adapter sends
/// (`SPEC-0368` v2.2 behaviour 30): `sessionId`, `modelChosen`, `modelUsed`, `header` (the text
/// the session's header shows) and `warning` (drawn in the warning style).
pub const MODEL_NOTICE: &str = "_ferris-idea/model";
/// The longest model header kept from an agent, in characters.
const MODEL_HEADER_CHARS: usize = 80;
/// Environment variables every agent gets from Ferris IDEA's own environment, when set
/// (behaviour 13). Nothing else is passed unless the configuration names it.
pub const DEFAULT_ENV: [&str; 12] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "LC_MESSAGES",
    "TERM",
    "TMPDIR",
    "TZ",
];
/// Bounds of the configuration (behaviour 12).
pub const MAX_AGENTS_BOUNDS: [u32; 2] = [1, 8];
/// Agents running at once when the configuration does not say.
pub const MAX_AGENTS_DEFAULT: u32 = 2;
/// Most agent definitions in the configuration.
pub const MAX_DEFINITIONS: usize = 32;
/// Most arguments of one agent, and the longest argument in characters.
pub const MAX_ARGS: usize = 64;
const ARG_CHARS: usize = 4096;
/// Most extra environment names of one agent.
pub const MAX_ENV: usize = 32;
/// The longest prompt in characters (behaviour 6).
pub const PROMPT_MAX_CHARS: usize = 20_000;

/// Whether `text` may be sent as a prompt: 1 to [`PROMPT_MAX_CHARS`] characters, no control
/// characters but line breaks and tabs (behaviour 6).
fn check_prompt(text: &str) -> Result<(), String> {
    let n = text.chars().count();
    if n == 0 || n > PROMPT_MAX_CHARS {
        return Err(format!("a prompt has 1 to {PROMPT_MAX_CHARS} characters"));
    }
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err("a prompt holds no control characters other than line breaks and tabs".into());
    }
    Ok(())
}
/// How many output entries an agent keeps (behaviour 9).
pub const OUTPUT_ENTRIES: usize = 500;
/// The longest output entry in characters.
pub const ENTRY_CHARS: usize = 8_000;
/// The longest line the host reads from the agent; a longer one is dropped (behaviour 10).
pub const LINE_BYTES: usize = 4 * 1024 * 1024;
/// Lines of standard error an agent's log keeps (`SPEC-0363` behaviour 45).
pub const LOG_LINES: usize = 5_000;
/// Finished agents kept in the list.
pub const FINISHED_KEPT: usize = 8;
/// Notices kept per agent.
pub const NOTICES_KEPT: usize = 20;
/// How long `stop` waits for the agent to end by itself before it is killed.
const STOP_GRACE: Duration = Duration::from_secs(3);

/// Why no agent starts while **Use AI features** is off (`SPEC-0357` v5.4 behaviour 2a); the
/// refusal's reason code is `ai_off`.
pub const AI_OFF: &str = "ai_off: AI features are off in Settings › Tools › AI Assistant.";

/// The transcript line of a session stopped because AI features were switched off.
pub const AI_OFF_STOPPED: &str = "AI features were switched off; this session was stopped.";

/// The transcript line of a session stopped by the emergency stop (`SPEC-0367` behaviour 2).
pub const EMERGENCY_STOPPED: &str = "The person stopped all agents; this session was stopped.";

/// Why an agent in a terminal of the project at the canonical `root` must end: the person stopped all
/// agents (`SPEC-0393` behaviour 38).
pub(crate) fn terminal_stop(root: &Path) -> Option<String> {
    let host = lock(&HOSTS)
        .iter()
        .find(|(r, _)| r == root)
        .and_then(|(_, w)| w.upgrade())?;
    host.stop_refusal().map(|_| EMERGENCY_STOPPED.to_owned())
}

/// Why an agent in a terminal that has run for `age` without a window must end: the person's cap of
/// running time (`SPEC-0393` behaviour 41).
pub(crate) fn terminal_over(root: &Path, age: std::time::Duration) -> Option<String> {
    budget::seconds_over(root, age.as_secs())
}

/// How often a host looks at the emergency stop's file (`SPEC-0367` behaviour 2).
pub const STOP_POLL: Duration = Duration::from_millis(500);

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn no_database(id: &str) -> String {
    format!("agent `{id}` has no test database: the server runs it in a container of its own")
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

// ---------------------------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------------------------

/// One agent the user configured (behaviour 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentDef {
    /// 1 to 64 characters of a-z, 0-9, -, _.
    pub id: String,
    /// A name for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The program, an absolute path.
    pub command: PathBuf,
    /// Its arguments.
    #[serde(default)]
    pub args: Vec<String>,
    /// Extra environment names passed on besides [`DEFAULT_ENV`]; never names that look like
    /// credentials.
    #[serde(default)]
    pub env: Vec<String>,
    /// What the agent's sandbox allows besides the workspace (`SPEC-0348` v4 behaviour 42).
    #[serde(default, skip_serializing_if = "AgentSandbox::is_empty")]
    pub sandbox: AgentSandbox,
    /// Environment variables filled from Ferris IDEA's vault, by handle (`SPEC-0348` v5
    /// behaviour 43): only a start through MCP, after the person allowed each use, carries them.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub env_from_vault: std::collections::BTreeMap<String, String>,
    /// Whether the agent works in an agent worktree of its own (`SPEC-0348` v6 behaviour 47):
    /// yes unless the person writes `worktree = false`.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub worktree: bool,
    /// The `[agent.adapter]` table: declared features, denied features, tool kinds and budget
    /// (`SPEC-0348` v8 behaviour 50).
    #[serde(default, skip_serializing_if = "adapter::AdapterSettings::is_empty")]
    pub adapter: adapter::AdapterSettings,
}

fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_yes(b: &bool) -> bool {
    *b
}

/// The `[agent.sandbox]` table: folders and files the agent may read or change besides the
/// workspace, and the hosts it may reach through the allowlist proxy (`SPEC-0348` v4 behaviour
/// 42). Validated with the rules of `SPEC-0347` behaviours 2 and 3 when the agent starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentSandbox {
    /// Absolute paths the agent may read.
    #[serde(default)]
    pub read: Vec<PathBuf>,
    /// Absolute paths the agent may read and change.
    #[serde(default)]
    pub write: Vec<PathBuf>,
    /// Hosts it may reach (`name`, `name:port`, `*.domain`, an IP literal; port 443 by default).
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Whether the agent may listen on loopback and connect to its own listeners (`SPEC-0348`
    /// v5.1 behaviour 42, `SPEC-0347` behaviour 9a): off unless the person writes `true` here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub listen_loopback: bool,
    /// Whether the agent may use the person's login keychain through `/usr/bin/security`
    /// (`SPEC-0348` v5.4 behaviour 42, `SPEC-0347` v3.7 behaviour 9b; macOS only): off unless the
    /// person writes `true` here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keychain: bool,
    /// The one Unix socket the agent may bind and connect to, below one of its write roots
    /// (`SPEC-0347` v3.10 behaviour 9c, `SPEC-0368` v2.3 behaviour 39): only the launch of the
    /// Claude Agent sets it, never `agent-host.toml` (not read from or written to it) and never
    /// a tool call; the host refuses it for every other agent.
    #[serde(skip)]
    pub unix_socket: Option<PathBuf>,
}

impl AgentSandbox {
    /// Nothing besides the workspace.
    pub fn is_empty(&self) -> bool {
        self.read.is_empty()
            && self.write.is_empty()
            && self.hosts.is_empty()
            && !self.listen_loopback
            && !self.keychain
            && self.unix_socket.is_none()
    }
}

/// Most roots an agent's `[agent.sandbox]` may list; the workspace, the private temporary folder
/// and the agent's program folders take the rest of `SPEC-0347`'s 32.
pub const MAX_SANDBOX_ROOTS: usize = 24;

/// The host's configuration: `max_agents` and `[[agent]]` tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostConfig {
    /// Agents running at once (1 to 8).
    #[serde(default = "default_max_agents")]
    pub max_agents: u32,
    /// The agents that can be started.
    #[serde(default)]
    pub agent: Vec<AgentDef>,
    /// Limits for agents that conduct agents (`SPEC-0349` behaviour 8).
    #[serde(default)]
    pub control: crate::agent_control::ControlLimits,
    /// A budget across agents (`SPEC-0348` v9.6 behaviour 62).
    #[serde(default, skip_serializing_if = "budget::BudgetLimits::is_empty")]
    pub budget: budget::BudgetLimits,
    /// Ids of agents that get Ferris IDEA's own MCP server in their session (`SPEC-0348` v3
    /// behaviour 35): the person's opt-in, per agent, in their own file.
    #[serde(default)]
    pub ide_tools: Vec<String>,
    /// Ids of agents that get no shared agent configuration with their first prompt (`SPEC-0348`
    /// v5.7 behaviour 45): the person's opt-out, per agent, in their own file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_shared_config: Vec<String>,
}

fn default_max_agents() -> u32 {
    MAX_AGENTS_DEFAULT
}

impl Default for HostConfig {
    fn default() -> Self {
        HostConfig {
            max_agents: MAX_AGENTS_DEFAULT,
            agent: Vec::new(),
            control: crate::agent_control::ControlLimits::default(),
            budget: budget::BudgetLimits::default(),
            ide_tools: Vec::new(),
            no_shared_config: Vec::new(),
        }
    }
}

/// Whether an environment name looks like it holds a credential (behaviour 13).
pub fn secret_like(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    const WORDS: [&str; 12] = [
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "PASS",
        "KEY",
        "APIKEY",
        "CREDENTIAL",
        "CREDENTIALS",
        "AUTH",
        "COOKIE",
        "PRIVATE",
    ];
    const INSIDE: [&str; 5] = ["TOKEN", "SECRET", "PASSWORD", "CREDENTIAL", "APIKEY"];
    upper.split('_').any(|w| WORDS.contains(&w)) || INSIDE.iter().any(|w| upper.contains(w))
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn valid_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_uppercase() || c == '_')
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && name.len() <= 128
}

impl HostConfig {
    /// Checks the bounds of behaviour 12.
    pub fn check(&self) -> Result<(), String> {
        let [lo, hi] = MAX_AGENTS_BOUNDS;
        if !(lo..=hi).contains(&self.max_agents) {
            return Err(format!("max_agents must be {lo} to {hi}"));
        }
        self.control.check()?;
        self.budget.check()?;
        if self.agent.len() > MAX_DEFINITIONS {
            return Err(format!("at most {MAX_DEFINITIONS} agents"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for a in &self.agent {
            if !valid_id(&a.id) {
                return Err(format!(
                    "agent id `{}`: 1 to 64 characters of a-z, 0-9, -, _",
                    a.id
                ));
            }
            if !seen.insert(a.id.as_str()) {
                return Err(format!("agent id `{}` appears twice", a.id));
            }
            if !a.command.is_absolute() {
                return Err(format!(
                    "agent `{}`: command must be an absolute path",
                    a.id
                ));
            }
            if a.args.len() > MAX_ARGS {
                return Err(format!("agent `{}`: at most {MAX_ARGS} arguments", a.id));
            }
            if a.args
                .iter()
                .any(|x| x.chars().count() > ARG_CHARS || x.contains('\0'))
            {
                return Err(format!(
                    "agent `{}`: an argument is longer than {ARG_CHARS} characters or holds NUL",
                    a.id
                ));
            }
            if a.env.len() > MAX_ENV {
                return Err(format!(
                    "agent `{}`: at most {MAX_ENV} environment names",
                    a.id
                ));
            }
            for n in &a.env {
                if !valid_env_name(n) {
                    return Err(format!(
                        "agent `{}`: `{n}` is no environment name (A-Z, 0-9, _)",
                        a.id
                    ));
                }
                if secret_like(n) {
                    return Err(format!(
                        "agent `{}`: `{n}` looks like a credential and is never passed to an agent; the agent's own program keeps its credentials (ADR-0017)",
                        a.id
                    ));
                }
            }
            vault_env::check(a)?;
            adapter::check(a)?;
            headless::check(a, self.has_ide_tools(&a.id))?;
            let sb = &a.sandbox;
            if sb.read.len() + sb.write.len() > MAX_SANDBOX_ROOTS {
                return Err(format!(
                    "agent `{}`: `sandbox` lists at most {MAX_SANDBOX_ROOTS} paths",
                    a.id
                ));
            }
            if let Some(p) = sb.read.iter().chain(&sb.write).find(|p| !p.is_absolute()) {
                return Err(format!(
                    "agent `{}`: sandbox path `{}` must be absolute",
                    a.id,
                    p.display()
                ));
            }
            if sb.hosts.len() > ferris_idea_sandbox::policy::MAX_HOSTS {
                return Err(format!(
                    "agent `{}`: `sandbox.hosts` lists at most {} hosts",
                    a.id,
                    ferris_idea_sandbox::policy::MAX_HOSTS
                ));
            }
        }
        for (key, ids) in [
            ("ide_tools", &self.ide_tools),
            ("no_shared_config", &self.no_shared_config),
        ] {
            if let Some(id) = ids.iter().find(|id| self.get(id).is_none()) {
                return Err(format!(
                    "`{key}` names `{id}`, which is no agent of this file"
                ));
            }
        }
        // v8 behaviour 50: Ferris IDEA's tools only for an agent whose adapter allows them.
        for a in self.agent.iter().filter(|a| self.has_ide_tools(&a.id)) {
            adapter::Effective::of(a)
                .require(&a.id, adapter::Feature::IdeTools)
                .map_err(|e| format!("`ide_tools`: {e}"))?;
        }
        Ok(())
    }

    /// Whether agent `id` gets the project's shared agent configuration (`SPEC-0348` v5.7
    /// behaviour 45): yes unless the person lists it in `no_shared_config`.
    pub fn passes_shared_config(&self, id: &str) -> bool {
        !self.no_shared_config.iter().any(|i| i == id)
    }

    /// Whether agent `id` gets Ferris IDEA's tools (`SPEC-0348` v3 behaviour 35).
    pub fn has_ide_tools(&self, id: &str) -> bool {
        self.ide_tools.iter().any(|i| i == id)
    }

    /// The definition with this id.
    pub fn get(&self, id: &str) -> Option<&AgentDef> {
        self.agent.iter().find(|a| a.id == id)
    }
}

/// The configuration file beside the grant file (the same prefix, as tests name it).
pub fn host_file(grant_file: &Path) -> PathBuf {
    let name = grant_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name.strip_suffix(GRANT_FILE).unwrap_or("");
    grant_file.with_file_name(format!("{prefix}{HOST_FILE}"))
}

/// The configuration as read, with where it came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LoadedHostConfig {
    /// The configuration; empty when there is none or it has a problem.
    pub config: HostConfig,
    /// The file consulted.
    pub file: PathBuf,
    /// The problem with the file; nothing can be started then.
    pub problem: Option<String>,
}

/// Reads the host's configuration (behaviour 11): a file inside the workspace is ignored and
/// reported, a missing file is the empty configuration, a malformed one or one out of bounds is
/// a problem and starts nothing.
pub fn load_host_config(file: &Path, root: &Path) -> LoadedHostConfig {
    let mut out = LoadedHostConfig {
        file: file.to_path_buf(),
        ..LoadedHostConfig::default()
    };
    if inside_workspace(file, root) {
        out.problem = Some("the agent host's configuration lies inside the workspace and is ignored, so a cloned project cannot start programs".into());
        return out;
    }
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // The person's file is gone: no budget across agents (v9.6 behaviour 62).
            budget::take(root, budget::BudgetLimits::default(), file);
            return out;
        }
        Err(e) => {
            out.problem = Some(e.to_string());
            return out;
        }
    };
    match toml::from_str::<HostConfig>(&text) {
        // v9.6 behaviour 62: the host takes the budget of a file without a problem only.
        Ok(c) => match c.check() {
            Ok(()) => {
                budget::take(root, c.budget, file);
                out.config = c;
            }
            Err(e) => out.problem = Some(e),
        },
        Err(e) => out.problem = Some(e.message().to_owned()),
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Spawn plan
// ---------------------------------------------------------------------------------------------

/// How an agent is started (behaviours 13 and 14, v4 behaviour 38): always inside the sandbox
/// its `sandbox` policy describes; nothing else may change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnPlan {
    /// The program, an absolute path.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
    /// The workspace, resolved; the child starts here and its session is opened here.
    pub cwd: PathBuf,
    /// The whole environment of the child.
    pub env: Vec<(String, OsString)>,
    /// The MCP servers passed in `session/new` (`SPEC-0348` v3 behaviour 35); empty unless the
    /// person gave this agent Ferris IDEA's tools.
    pub mcp_servers: Vec<Value>,
    /// The sandbox policy (v4 behaviour 38): the workspace and the agent's write paths as write
    /// roots, its program folders and read paths as read roots, its hosts. The private temporary
    /// folder is added when the agent starts (behaviour 39).
    pub sandbox: Policy,
    /// The project's shared agent configuration passed with the first prompt, or why none is
    /// (v5.7 behaviour 45); `None` when the caller did not look.
    pub shared_config: Option<SharedConfig>,
    /// The values of the agent's `env_from_vault`, put in by a start through MCP after the
    /// person's approval (v5 behaviour 43); empty from [`plan`].
    pub vault_env: vault_env::VaultEnv,
    /// Where the agent works (v6 behaviour 47).
    pub work_in: WorkIn,
}

/// Where a hosted agent works (`SPEC-0348` v6 behaviour 47).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "name")]
pub enum WorkIn {
    /// The workspace itself (`worktree = false`, or a saved session that worked there).
    Workspace,
    /// An agent worktree of its own, made at the start and named after the hosted id; the
    /// workspace itself when it is not in a Git repository.
    OwnWorktree,
    /// The existing agent worktree of this name (the resume of a saved session).
    Worktree(String),
}

/// The agent worktree name of the hosted id `id` (`SPEC-0340` behaviour 27): `_` becomes `-`, and
/// a long definition is cut so that `-<n>` stays.
pub fn worktree_name(id: &str) -> Option<String> {
    let (def, n) = id.rsplit_once('-')?;
    let def: String = def
        .chars()
        .map(|c| if c == '_' { '-' } else { c })
        .collect();
    let def = def.trim_start_matches('-');
    let room = 40usize.checked_sub(n.len() + 1)?;
    let def: String = def.chars().take(room).collect();
    let name = format!("{}-{n}", def.trim_end_matches('-'));
    crate::agent_worktree::check_name(&name).ok().map(|_| name)
}

/// What the person can do when no agent worktree can be made.
const WITHOUT_WORKTREE: &str =
    "; `worktree = false` in agent-host.toml lets it work in the workspace";

/// Where a started agent works (v6 behaviour 47).
struct Place {
    /// Its working folder: the workspace, or the workspace's place in its worktree.
    cwd: PathBuf,
    /// Its worktree's name.
    name: Option<String>,
    /// Its worktree's folder.
    top: Option<PathBuf>,
    /// The worktree made by this start, removed again when the start fails.
    fresh: Option<crate::agent_worktree::Plan>,
    /// Why it works in the workspace although it would have a worktree.
    note: Option<String>,
}

/// What [`AgentHost::enter`] takes: an agent that was started and what is known of it.
struct Entering {
    /// Its hosted id and its definition's.
    id: String,
    agent: String,
    launched: Launched,
    place: Place,
    tmp: Option<PathBuf>,
    session: Option<session_env::SessionEnv>,
    known_as: Option<outside::Names>,
    open_requests: Option<PathBuf>,
    mcp_servers: Vec<Value>,
    shared_config: Option<SharedConfig>,
    listen_loopback: bool,
    resumes: Option<String>,
    limits: adapter::Effective,
    /// The use and the block kept from before a resume.
    carried: Option<(u64, Option<String>)>,
    /// Its first output entries.
    words: Vec<String>,
}

impl Place {
    /// The output entry saying where the agent works.
    fn words(&self) -> String {
        match (&self.name, &self.note) {
            (Some(name), _) => format!(
                "works in its agent worktree {} on the branch {}{name}{}; it writes only there and reads the repository's Git folder, so it cannot change the workspace, other branches or the repository's hooks; its commits go to its branch after each turn, checked",
                self.cwd.display(),
                crate::agent_worktree::BRANCH_PREFIX,
                if self.fresh.is_some() {
                    ", made for this start"
                } else {
                    ""
                }
            ),
            (None, Some(note)) => format!("works in the workspace: {note}"),
            (None, None) => "works in the workspace (worktree = false)".to_owned(),
        }
    }
}

/// Most characters of the shared agent configuration passed to a hosted agent (v5.7 behaviour
/// 45); a longer rendering is cut at a line and says so.
pub const SHARED_CONFIG_MAX_CHARS: usize = 64_000;

/// The project's rules and skills as passed to a hosted agent (`SPEC-0348` v5.7 behaviour 45,
/// `SPEC-0346` v2 behaviour 19): rendered and checked for secrets by the shared agent
/// configuration; with the project's hooks only from a project the person trusted explicitly
/// (v3 behaviour 19a).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SharedConfig {
    /// Whether anything is passed.
    pub passed: bool,
    /// What is passed, or why nothing is, in one sentence.
    pub summary: String,
    /// Rules passed.
    pub rules: usize,
    /// Skills listed (name, description and path).
    pub skills: usize,
    /// Sections withheld for secret-looking values.
    pub withheld: usize,
    /// Hooks found; Ferris IDEA never runs them.
    pub hooks_not_run: usize,
    /// Hooks passed in the text: only from a project the person trusted explicitly (`SPEC-0346`
    /// v3 behaviour 19a), otherwise 0.
    #[serde(default)]
    pub hooks_passed: usize,
    /// The files the rules and skills came from, relative to the workspace.
    pub sources: Vec<String>,
    /// The text that goes ahead of the first prompt; empty when nothing is passed.
    #[serde(skip)]
    pub text: String,
}

impl SpawnPlan {
    /// The names of the environment passed, never the values.
    pub fn env_names(&self) -> Vec<&str> {
        self.env.iter().map(|(n, _)| n.as_str()).collect()
    }
}

/// The plan for `def` in the workspace `root`, with values taken from `lookup` (Ferris IDEA's own
/// environment in the real host).
pub fn plan(
    def: &AgentDef,
    root: &Path,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> Result<SpawnPlan, String> {
    if !def.command.is_absolute() {
        return Err(format!("`{}` is no absolute path", def.command.display()));
    }
    if !def.command.is_file() {
        return Err(format!(
            "the program `{}` of agent `{}` does not exist",
            def.command.display(),
            def.id
        ));
    }
    let cwd = canon(root);
    if !cwd.is_dir() {
        return Err(format!("the workspace `{}` is no folder", cwd.display()));
    }
    let mut env = Vec::new();
    for name in DEFAULT_ENV
        .iter()
        .map(|n| n.to_string())
        .chain(def.env.iter().cloned())
    {
        // SPEC-0365 v3 behaviour 20: never the person's database connection.
        if secret_like(&name) || !session_env::passes(&name) || env.iter().any(|(n, _)| *n == name)
        {
            continue;
        }
        if let Some(v) = lookup(&name) {
            env.push((name, v));
        }
    }
    let mut read = program_folders(&def.command, &def.args);
    read.extend(def.sandbox.read.iter().cloned());
    let mut write = vec![cwd.clone()];
    write.extend(def.sandbox.write.iter().cloned());
    Ok(SpawnPlan {
        program: def.command.clone(),
        args: def.args.clone(),
        cwd,
        env,
        mcp_servers: Vec::new(),
        shared_config: None,
        vault_env: Default::default(),
        work_in: if def.worktree {
            WorkIn::OwnWorktree
        } else {
            WorkIn::Workspace
        },
        sandbox: Policy {
            read,
            write,
            // v9 behaviour 56: a headless CLI reaches only the hosts the person listed for it.
            hosts: match def.adapter.confined() {
                Some(h) => h.hosts.clone(),
                None => def.sandbox.hosts.clone(),
            },
            listen_loopback: def.sandbox.listen_loopback,
            keychain: def.sandbox.keychain,
            unix_socket: def.sandbox.unix_socket.clone(),
            // Behaviour 9d: only the host sets it, when it starts an agent (SPEC-0349 v3).
            connect_socket: None,
        },
    })
}

/// The folders of the agent's own program files (v4 behaviour 38): the program's and those of the
/// arguments that name an existing file (a script the program runs), each as given and resolved,
/// without the system locations every sandboxed process may read anyway.
fn program_folders(program: &Path, args: &[String]) -> Vec<PathBuf> {
    let fixed = ferris_idea_sandbox::fixed_locations();
    let mut out: Vec<PathBuf> = Vec::new();
    let files = std::iter::once(program.to_path_buf()).chain(
        args.iter()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file()),
    );
    for file in files {
        for f in [file.clone(), canon(&file)] {
            let Some(dir) = f.parent() else { continue };
            let system = fixed
                .iter()
                .any(|l| *l != "/" && dir.starts_with(l) && Path::new(l).is_dir());
            if !system && dir.is_dir() && !out.iter().any(|d| d == dir) {
                out.push(dir.to_path_buf());
            }
        }
    }
    out
}

/// Whether hosted agents can be started on this machine (v4 behaviour 40): the sandbox mechanism
/// is available and, on Linux, its launcher lies beside the running program.
pub fn sandbox_ready() -> Result<(), String> {
    let a = ferris_idea_sandbox::availability();
    if !a.available {
        return Err(a.reason);
    }
    if a.mechanism == ferris_idea_sandbox::Mechanism::LinuxLandlock {
        let beside = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|d| d.join(ferris_idea_sandbox::LAUNCHER)));
        if !beside.as_deref().is_some_and(Path::is_file) {
            return Err(format!(
                "the sandbox launcher `{}` is not beside the running program",
                ferris_idea_sandbox::LAUNCHER
            ));
        }
    }
    Ok(())
}

/// What a dry run shows about an agent's sandbox (v4 behaviour 40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SandboxReport {
    /// The mechanism of this machine.
    pub mechanism: ferris_idea_sandbox::Mechanism,
    /// Whether an agent can be started in it here.
    pub ready: bool,
    /// What was checked, or why not.
    pub reason: String,
    /// The policy, resolved when valid.
    pub policy: Policy,
    /// Its problems; any problem refuses the start.
    pub problems: Vec<ferris_idea_sandbox::Problem>,
    /// The private temporary folder added at the start (behaviour 39).
    pub private_tmp: &'static str,
    /// Where the agent works (v6 behaviour 47).
    pub work_in: String,
    /// Its runtime folder, `CARGO_TARGET_DIR` and test database (`SPEC-0365` v3 behaviour 23).
    pub session_env: String,
}

/// The sandbox `plan` would start in, checked without starting anything.
pub fn sandbox_report(plan: &SpawnPlan) -> SandboxReport {
    // On Linux an agent with hosts needs more of the kernel (SPEC-0347 v3.14 behaviour 8d).
    let a = ferris_idea_sandbox::availability_for(!plan.sandbox.hosts.is_empty());
    let (ready, reason) = match sandbox_ready() {
        Ok(()) => (a.available, a.reason),
        Err(e) => (false, e),
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let (policy, problems) = match plan.sandbox.validate(home.as_deref()) {
        Ok(v) => (v.to_policy(), Vec::new()),
        Err(p) => (plan.sandbox.clone(), p),
    };
    SandboxReport {
        mechanism: a.mechanism,
        ready,
        reason,
        policy,
        problems,
        private_tmp: "a temporary folder of its own, created at the start, named by TMPDIR and removed when the agent ends",
        work_in: match &plan.work_in {
            WorkIn::Workspace => "the workspace (worktree = false)".to_owned(),
            WorkIn::OwnWorktree if crate::agent_worktree::in_repository(&plan.cwd) => format!(
                "an agent worktree of its own in {}/<hosted id> on the branch {}<hosted id>, made at the start; it writes only there, and reads the repository's Git folder",
                crate::agent_worktree::WORKTREES_DIR,
                crate::agent_worktree::BRANCH_PREFIX
            ),
            WorkIn::OwnWorktree => {
                "the workspace: it is not in a Git repository, so there is no worktree".to_owned()
            }
            WorkIn::Worktree(name) => format!("its agent worktree `{name}`"),
        },
        session_env: format!(
            "its private temporary folder is its runtime folder ({}), with CARGO_TARGET_DIR `target` inside it and a throwaway SQLite test database `db/test.sqlite` ({} and DATABASE_URL) that starts {}; the person's DATABASE_URL, PG* and MYSQL_* never reach it",
            session_env::SESSION_DIR,
            session_env::TEST_DATABASE,
            match session_env::open_seed(&plan.cwd) {
                Ok(Some(_)) => format!("as a copy of {}", session_env::SEED),
                Ok(None) => format!("empty ({} is not there)", session_env::SEED),
                Err(e) => format!("nowhere: the start is refused, {e}"),
            }
        ),
    }
}

/// The `ferris-idea` program that serves MCP for hosted agents, set once by the app; tests set a
/// stand-in.
static IDE_PROGRAM: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Names the `ferris-idea` program whose `mcp` command hosted agents get (`SPEC-0348` v3
/// behaviour 35). The first call wins.
pub fn set_ide_program(path: PathBuf) {
    let _ = IDE_PROGRAM.set(path);
}

/// `plan` with Ferris IDEA's own MCP server when the configuration gives agent `def` the IDE's
/// tools (`SPEC-0348` v3 behaviour 35): `ferris-idea mcp <workspace>` over stdio, with no
/// environment of its own. The server applies the rights the person granted agents in this
/// workspace; nothing more is passed.
pub fn with_ide_tools(
    mut plan: SpawnPlan,
    def: &AgentDef,
    config: &HostConfig,
) -> Result<SpawnPlan, String> {
    if !config.has_ide_tools(&def.id)
        || !adapter::Effective::of(def).allows(adapter::Feature::IdeTools)
    {
        return Ok(plan);
    }
    let program = IDE_PROGRAM
        .get()
        .ok_or("Ferris IDEA's MCP program is not known in this process")?;
    plan.mcp_servers = vec![json!({
        "name": "ferris-idea",
        "command": program,
        // The server knows it serves a hosted agent and starts none (SPEC-0349 v2.2 behaviour 3a).
        "args": ["mcp", plan.cwd, nested::HOSTED_FLAG],
        "env": [],
    })];
    // The server runs inside the agent's sandbox: it may read its own program (v4 behaviour 38).
    for dir in program_folders(program, &[]) {
        if !plan.sandbox.read.contains(&dir) {
            plan.sandbox.read.push(dir);
        }
    }
    Ok(plan)
}

// ---------------------------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------------------------

/// The visible state of a hosted agent (ADR-0023 rule 9, `SPEC-0348` behaviour 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// Starting, or a prompt is running.
    Working,
    /// A permission request waits for an answer.
    WaitingForApproval,
    /// The session waits for the person: the first prompt, or the last turn stopped short.
    WaitingForInput,
    /// The last turn ended normally; the agent waits for the next prompt.
    Idle,
    /// The agent ended normally.
    Done,
    /// The agent ended otherwise, or the protocol failed.
    Failed,
    /// The host cannot tell; never counted as idle.
    Unknown,
}

impl AgentState {
    /// The name over MCP.
    pub fn name(self) -> &'static str {
        match self {
            AgentState::Working => "working",
            AgentState::WaitingForApproval => "waiting_for_approval",
            AgentState::WaitingForInput => "waiting_for_input",
            AgentState::Idle => "idle",
            AgentState::Done => "done",
            AgentState::Failed => "failed",
            AgentState::Unknown => "unknown",
        }
    }

    /// Every state, in the order of the ADR.
    pub const ALL: [AgentState; 7] = [
        AgentState::Working,
        AgentState::WaitingForApproval,
        AgentState::WaitingForInput,
        AgentState::Idle,
        AgentState::Done,
        AgentState::Failed,
        AgentState::Unknown,
    ];

    /// The state of this name.
    pub fn from_name(name: &str) -> Option<AgentState> {
        AgentState::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Whether the state needs the person and raises a notice (behaviour 8).
    pub fn notifies(self) -> bool {
        matches!(
            self,
            AgentState::WaitingForApproval
                | AgentState::WaitingForInput
                | AgentState::Failed
                | AgentState::Unknown
        )
    }

    /// Whether the agent has ended.
    pub fn ended(self) -> bool {
        matches!(self, AgentState::Done | AgentState::Failed)
    }
}

/// One option of a permission request, as the agent sent it (untrusted text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PermissionOption {
    /// The agent's id of the option.
    pub option_id: String,
    /// Its label.
    pub name: String,
    /// `allow_once`, `allow_always`, `reject_once`, `reject_always` or what the agent sent.
    pub kind: String,
}

/// A choice an agent offers: a session mode, a model or a way to sign in (`SPEC-0348` v3
/// behaviours 32–34). Names and descriptions are the agent's (untrusted text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// The agent's id of it.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is, if the agent says.
    pub description: String,
}

fn offers(list: &Value, id_key: &str) -> Vec<Offer> {
    list.as_array()
        .map(|a| {
            a.iter()
                .take(50)
                .filter_map(|o| {
                    let id = o[id_key].as_str()?.chars().take(200).collect::<String>();
                    Some(Offer {
                        name: o["name"]
                            .as_str()
                            .unwrap_or(&id)
                            .chars()
                            .take(200)
                            .collect(),
                        description: o["description"]
                            .as_str()
                            .unwrap_or("")
                            .chars()
                            .take(500)
                            .collect(),
                        id,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A permission request waiting for an answer (behaviour 15).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PendingPermission {
    /// The host's number of the request, to answer it.
    pub request: u64,
    /// The tool call's title as the agent sent it (untrusted text).
    pub title: String,
    /// The tool call's kind as the agent sent it.
    pub kind: String,
    /// The options.
    pub options: Vec<PermissionOption>,
    /// When it was asked (Unix seconds).
    pub asked_at: u64,
    /// The edits the tool call proposes, as the agent sent them (behaviour 24; untrusted text).
    pub diffs: Vec<ProposedDiff>,
    /// The number of a request of the same kind the person refused earlier in this turn whose
    /// command or files this one repeats (behaviour 25, IMP-0547).
    pub similar_refused: Option<u64>,
    /// For a request to run a command: the whole command (agent words, `SPEC-0363` behaviour 26).
    pub command: Option<String>,
    /// The folder the command is to run in, when the agent says.
    pub cwd: Option<String>,
    #[serde(skip)]
    rpc_id: Value,
}

/// One edit a permission request proposes (behaviour 24): the `diff` content of its tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProposedDiff {
    /// The file as the agent named it.
    pub path: String,
    /// The text before; `None` for a new file.
    pub old_text: Option<String>,
    /// The text after.
    pub new_text: String,
    /// A side was longer than [`DIFF_SIDE_CHARS`] and was cut.
    pub cut: bool,
}

/// Most proposed edits kept per request (behaviour 24).
pub const DIFFS_PER_REQUEST: usize = 8;
/// Longest side of a proposed edit kept (characters).
pub const DIFF_SIDE_CHARS: usize = 64 * 1024;

fn proposed_diffs(tool_call: &Value) -> Vec<ProposedDiff> {
    let cut = |t: &str| -> (String, bool) {
        if t.chars().count() > DIFF_SIDE_CHARS {
            (t.chars().take(DIFF_SIDE_CHARS).collect(), true)
        } else {
            (t.to_owned(), false)
        }
    };
    tool_call["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| c["type"] == "diff")
                .filter_map(|c| {
                    let path = c["path"].as_str()?.to_owned();
                    let (new_text, c1) = cut(c["newText"].as_str().unwrap_or(""));
                    let (old_text, c2) = match c["oldText"].as_str() {
                        Some(t) => {
                            let (t, c) = cut(t);
                            (Some(t), c)
                        }
                        None => (None, false),
                    };
                    Some(ProposedDiff {
                        path,
                        old_text,
                        new_text,
                        cut: c1 || c2,
                    })
                })
                .take(DIFFS_PER_REQUEST)
                .collect()
        })
        .unwrap_or_default()
}

/// What a refused request is compared by (behaviour 25): its kind, its last command (the part
/// after the last `&&`, `;` or `|`) and the files of its edits.
#[derive(Debug, Clone)]
struct Refused {
    request: u64,
    kind: String,
    command: String,
    paths: Vec<String>,
}

fn last_command(title: &str) -> String {
    title
        .rsplit(['&', ';', '|'])
        .next()
        .unwrap_or(title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The command and working folder of a tool call that runs one (`SPEC-0363` behaviour 26): the
/// `command` or `cmd` of its input, a list joined by spaces.
fn requested_command(tool_call: &Value) -> (Option<String>, Option<String>) {
    let input = &tool_call["rawInput"];
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => Some(
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    };
    if tool_call["kind"].as_str() != Some("execute") {
        return (None, None);
    }
    let command = ["command", "cmd"].iter().find_map(|k| text(&input[*k]));
    let cwd = ["cwd", "workdir"].iter().find_map(|k| text(&input[*k]));
    (command, cwd)
}

/// What a request asks for, in words for the decision line (`SPEC-0363` behaviour 34).
fn asked_for(p: &PendingPermission) -> String {
    if let Some(c) = &p.command {
        return c.clone();
    }
    if !p.diffs.is_empty() && matches!(p.kind.as_str(), "edit" | "delete" | "move" | "") {
        let verb = if p.kind.is_empty() {
            "edit"
        } else {
            p.kind.as_str()
        };
        let paths: Vec<&str> = p.diffs.iter().map(|d| d.path.as_str()).collect();
        return format!("{verb} {}", paths.join(", "));
    }
    p.title.clone()
}

fn similar_to(refused: &[Refused], kind: &str, title: &str, diffs: &[ProposedDiff]) -> Option<u64> {
    let command = last_command(title);
    let paths: Vec<String> = diffs.iter().map(|d| d.path.clone()).collect();
    refused
        .iter()
        .rev()
        .find(|r| {
            r.kind == kind
                && ((!command.is_empty() && r.command == command)
                    || (!paths.is_empty() && r.paths == paths))
        })
        .map(|r| r.request)
}

/// One entry of an agent's output (behaviour 9). The text comes from the agent and is untrusted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutputEntry {
    /// Grows by one per entry.
    pub seq: u64,
    /// Unix seconds.
    pub time: u64,
    /// `prompt`, `message`, `thought`, `tool_call`, `plan`, `permission`, `answer`, `refused`,
    /// `stderr`, `state`, `host` or `changes`.
    pub kind: String,
    /// The text.
    pub text: String,
    /// For a `tool_call` entry: the call it reports (`SPEC-0363` behaviour 41).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolCall>,
}

/// What a `tool_call` entry reports beside its text (`SPEC-0363` behaviour 41). An update that
/// leaves out the kind or the target takes them from the call's earlier entry. Agent words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ToolCall {
    /// The agent's id of the call; its updates carry the same id.
    pub id: String,
    /// The ACP kind (`read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`,
    /// `other`), empty when the agent did not say.
    pub kind: String,
    /// `pending`, `in_progress`, `completed` or `failed`.
    pub status: String,
    /// What it works on: a path relative to the workspace, a command, a query, an address, else
    /// the agent's title.
    pub target: String,
    /// Lines added and removed by the edit it proposes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<(usize, usize)>,
}

/// A line that offers one answer of a question: "- [1] a.txt", "2. b.txt", "* yes", "(a) no".
pub fn is_option_line(line: &str) -> bool {
    let bullet = ["- ", "* ", "• "].iter().find_map(|b| line.strip_prefix(b));
    let rest = bullet.map_or(line, str::trim_start);
    let short = |m: &str| !m.is_empty() && m.chars().count() <= 3;
    let marked = [('[', ']'), ('(', ')')].iter().any(|&(open, close)| {
        rest.strip_prefix(open)
            .and_then(|r| r.split_once(close))
            .is_some_and(|(m, _)| short(m) && m.chars().all(char::is_alphanumeric))
    });
    let numbered = rest
        .find(['.', ')'])
        .map(|i| rest.split_at(i))
        .is_some_and(|(m, after)| {
            short(m) && m.chars().all(|c| c.is_ascii_digit()) && after[1..].starts_with(' ')
        });
    bullet.is_some() || marked || numbered
}

/// What a tool call of `update` works on (`SPEC-0363` behaviour 41): by its kind the command,
/// address or query of its input, else its first location (relative to `root` inside it), else
/// a path of its input, else its title.
fn tool_target(update: &Value, root: &Path) -> String {
    let input = &update["rawInput"];
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => Some(
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    };
    let first = |keys: &[&str]| keys.iter().find_map(|k| text(&input[*k]));
    let by_kind = match update["kind"].as_str().unwrap_or("") {
        "execute" => first(&["command", "cmd"]),
        "fetch" => first(&["url", "uri"]),
        "search" => first(&["pattern", "query", "regex"]),
        _ => None,
    };
    let path = update["locations"][0]["path"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| first(&["file_path", "path", "abs_path"]))
        .map(|p| {
            Path::new(&p)
                .strip_prefix(root)
                .map_or(p.clone(), |r| r.display().to_string())
        });
    by_kind
        .or(path)
        .or_else(|| update["title"].as_str().map(str::to_owned))
        .unwrap_or_default()
        .chars()
        .take(500)
        .collect()
}

/// Lines added and removed by the edits a tool call proposes.
fn proposed_lines(tool_call: &Value) -> Option<(usize, usize)> {
    let diffs = proposed_diffs(tool_call);
    (!diffs.is_empty()).then(|| {
        diffs.iter().fold((0, 0), |(a, r), d| {
            let unified = crate::agent_turns::unified_diff(
                "",
                d.old_text.as_deref().unwrap_or(""),
                &d.new_text,
            );
            let lines = unified.lines().skip(2);
            let (mut add, mut rem) = (0, 0);
            for l in lines {
                if l.starts_with('+') {
                    add += 1;
                } else if l.starts_with('-') {
                    rem += 1;
                }
            }
            (a + add, r + rem)
        })
    })
}

/// A notice for the person (behaviour 8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    /// Unix seconds.
    pub time: u64,
    /// The hosted agent.
    pub agent: String,
    /// The state that raised it.
    pub state: AgentState,
    /// The text.
    pub text: String,
}

/// What an agent looks like now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentSnapshot {
    /// The hosted agent's id (`<definition>-<n>`).
    pub id: String,
    /// The definition it was started from.
    pub agent: String,
    /// The state.
    pub state: AgentState,
    /// Why, in words.
    pub detail: String,
    /// When the state was entered (Unix seconds).
    pub state_since: u64,
    /// When it was started (Unix seconds).
    pub started_at: u64,
    /// The process id.
    pub pid: u32,
    /// Whether the session is open.
    pub session_ready: bool,
    /// The protocol version the agent answered.
    pub protocol_version: Option<u64>,
    /// Prompts answered.
    pub turns: u64,
    /// Grows with every sign of progress (updates, answers).
    pub progress: u64,
    /// The stop reason of the last turn.
    pub last_stop_reason: Option<String>,
    /// Permission requests waiting for an answer.
    pub pending_approvals: Vec<PendingPermission>,
    /// The exit code once the process ended (`None` when killed by a signal or still running).
    pub exit_code: Option<i32>,
    /// Whether the process ended.
    pub exited: bool,
    /// The newest output entry's number (0: none yet).
    pub output_seq: u64,
    /// Notices of this agent, newest last.
    pub notices: Vec<Notice>,
    /// The first line of the first prompt (`SPEC-0348` v3 behaviour 36).
    pub title: Option<String>,
    /// The session modes the agent offers and the one it reports in force (behaviour 32).
    pub modes: Vec<Offer>,
    /// See `modes`.
    pub current_mode: Option<String>,
    /// The models the agent offers and the one it reports in force (behaviour 33).
    pub models: Vec<Offer>,
    /// See `models`.
    pub current_model: Option<String>,
    /// The model the agent reports as actually used, as its header text, and whether it is drawn
    /// in the warning style because it is not the one chosen (`SPEC-0368` v2.8 behaviour 30,
    /// [`MODEL_NOTICE`]); agent words without control codes.
    pub model_header: Option<(String, bool)>,
    /// The numbers of the output entries that say how the agent was started (`SPEC-0363` v1.9
    /// behaviour 40).
    pub start_entries: Vec<u64>,
    /// The last ended turn's use and the plan's limits as the agent reported them (`SPEC-0368`
    /// v2.12 behaviour 29).
    pub reported: reported::Reported,
    /// The ways to sign in the agent offers (behaviour 34).
    pub auth_methods: Vec<Offer>,
    /// The session could not open until the person signs in (behaviour 34).
    pub needs_sign_in: bool,
    /// A sign-in through the agent failed; its methods are offered to try again (v3.1).
    pub sign_in_retry: bool,
    /// The agent got Ferris IDEA's own MCP server (behaviour 35).
    pub ide_tools: bool,
    /// The shared agent configuration passed with its first prompt, or why none is (v5.7
    /// behaviour 45).
    pub shared_config: Option<SharedConfig>,
    /// The method of the sign-in that runs (`SPEC-0363` behaviour 31).
    pub signing: Option<String>,
    /// The method of the last sign-in that did not work, and why (agent words).
    pub sign_in_failure: Option<(String, String)>,
    /// A reason for Don't allow that waits to go to the agent as its next prompt (`SPEC-0363`
    /// behaviour 27).
    pub pending_reason: Option<String>,
    /// The sandbox it runs in, with the proxy's decisions so far (`SPEC-0348` v4 behaviour 41).
    pub sandbox: Option<ferris_idea_sandbox::Summary>,
    /// The web address the agent asks to open for its sign-in, checked; opened only by the
    /// person's click (`SPEC-0348` v5.3 behaviour 44).
    pub open_request: Option<crate::agent_open_url::OpenRequest>,
    /// Where it works: the workspace or its place in its agent worktree (v6 behaviour 47).
    pub cwd: PathBuf,
    /// Its agent worktree's name, on the branch `agent/<name>`, when it has one.
    pub worktree: Option<String>,
}

/// One line of an agent's log (`SPEC-0363` behaviour 45): its standard error, control codes
/// taken out at intake. Agent words, not masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogLine {
    /// Unix seconds.
    pub time: u64,
    /// The line.
    pub text: String,
}

#[derive(Debug, Default)]
struct Facts {
    /// The newest [`LOG_LINES`] lines of standard error.
    log: VecDeque<LogLine>,
    next_id: u64,
    init_id: Option<u64>,
    new_id: Option<u64>,
    prompt_id: Option<u64>,
    session: Option<String>,
    protocol: Option<u64>,
    needs_input: Option<String>,
    permissions: VecDeque<PendingPermission>,
    next_request: u64,
    confused: Option<String>,
    fatal: Option<String>,
    stopping: bool,
    /// The person stopped the running turn; the agent has not confirmed yet (`SPEC-0363`
    /// behaviour 56).
    cancelling: bool,
    /// The person stopped the last turn; it shows as Stopped until the next prompt
    /// (`SPEC-0363` behaviour 56, hand test 221 finding b).
    stopped_by_you: bool,
    exited: bool,
    exit_code: Option<i32>,
    stdout_closed: bool,
    output: VecDeque<OutputEntry>,
    next_seq: u64,
    progress: u64,
    turns: u64,
    last_stop_reason: Option<String>,
    state: Option<AgentState>,
    detail: String,
    since: u64,
    notices: VecDeque<Notice>,
    /// Requests the person refused in the running turn (behaviour 25).
    refused: Vec<Refused>,
    /// The turn's changes are being recorded (behaviour 27).
    recording: bool,
    /// v3 (behaviours 32–36).
    title: Option<String>,
    modes: Vec<Offer>,
    current_mode: Option<String>,
    models: Vec<Offer>,
    current_model: Option<String>,
    /// `SPEC-0368` behaviour 30.
    model_header: Option<(String, bool)>,
    /// See [`AgentSnapshot::start_entries`].
    start_entries: Vec<u64>,
    /// `SPEC-0368` behaviour 29.
    reported: reported::Reported,
    auth_methods: Vec<Offer>,
    /// Why the session waits for a sign-in.
    sign_in: Option<String>,
    /// The method of the sign-in that runs (v3.1).
    signing: Option<String>,
    /// The last sign-in failed, in words (v3.1).
    sign_in_failed: Option<String>,
    /// The method the agent signed in through (v3.1).
    signed_in: Option<String>,
    /// The method of the last sign-in that did not work, and why (`SPEC-0363` behaviour 31).
    sign_in_failure: Option<(String, String)>,
    /// A reason for Don't allow waiting to be sent (`SPEC-0363` behaviour 27).
    reason: Option<String>,
    /// Requests of the host other than the session's own, by id.
    asked: std::collections::HashMap<u64, Asked>,
    /// The checked address the agent asks to open (v5.3 behaviour 44) and the rate limit.
    open_request: Option<crate::agent_open_url::OpenRequest>,
    open_rate: crate::agent_open_url::RateLimit,
    /// The shared agent configuration went with a prompt (v5.7 behaviour 45).
    shared_config_sent: bool,
    /// The agent advertised `loadSession` (v5.8 behaviour 46).
    load_session: bool,
    /// The id of the `session/load` request while it runs (v5.8 behaviour 46).
    load_id: Option<u64>,
    /// The session was loaded again through `session/load` (v5.8 behaviour 46).
    resumed: bool,
    /// The use reported against its budget, and why prompts are refused (v8 behaviour 52).
    spent_micros: u64,
    /// What its turns reported in US dollars and the budget across agents counted, in
    /// millionths (`SPEC-0375` v2 behaviour 13).
    counted_micros: u64,
    blocked: Option<String>,
    /// The session budgets (`SPEC-0367` v2 behaviour 10): calls and files seen, use not kept
    /// yet, when running time was last taken and when the use was last checked.
    calls_seen: std::collections::HashSet<String>,
    files_seen: std::collections::HashSet<String>,
    use_pending: budget::kept::SessionUse,
    run_mark: Option<Instant>,
    use_checked: Option<Instant>,
    /// The host ended the running turn for a tool call of a kind not allowed (v8 behaviour 51).
    kind_cancelled: bool,
    /// A headless CLI (v9 behaviour 55) and how many of its proxy's decisions are logged.
    headless: bool,
    connections_logged: usize,
    /// A terminal agent and what its confined terminal showed (v9.4 behaviour 61).
    terminal: bool,
    screen: terminal::Screen,
}

/// The use a hosted agent reported against its budget (`SPEC-0348` v8 behaviour 53).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Spent {
    /// The hosted id.
    pub id: String,
    /// The configured agent's id.
    pub agent: String,
    /// The sum of the `cost_micros` it reported, counted only with a budget.
    pub spent_micros: u64,
    /// Why a prompt is refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
}

/// A request the host sent besides initialize, session/new and session/prompt (v3).
#[derive(Debug, Clone)]
enum Asked {
    Mode(String),
    Model(String),
    SignIn(String),
}

impl Facts {
    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn push(&mut self, kind: &str, text: impl Into<String>) {
        let mut text: String = text.into();
        if text.chars().count() > ENTRY_CHARS {
            text = text.chars().take(ENTRY_CHARS).collect::<String>() + " …";
        }
        self.next_seq += 1;
        self.output.push_back(OutputEntry {
            seq: self.next_seq,
            time: unix_now(),
            kind: kind.into(),
            text,
            tool: None,
        });
        while self.output.len() > OUTPUT_ENTRIES {
            self.output.pop_front();
        }
    }

    /// A `tool_call` entry for `tool`; what an update leaves out comes from the call's earlier
    /// entry (`SPEC-0363` behaviour 41).
    /// A line that says how the agent was started: the window folds these into one row
    /// (`SPEC-0363` v1.9 behaviour 40). Refusals are never among them.
    fn push_start(&mut self, text: impl Into<String>) {
        self.push("host", text);
        self.start_entries.push(self.next_seq);
    }

    fn push_tool(&mut self, text: String, mut tool: ToolCall) {
        if let Some(earlier) = self
            .output
            .iter()
            .rev()
            .find_map(|e| e.tool.as_ref().filter(|t| t.id == tool.id))
        {
            if tool.kind.is_empty() {
                tool.kind = earlier.kind.clone();
            }
            if tool.target.is_empty() {
                tool.target = earlier.target.clone();
            }
            tool.lines = tool.lines.or(earlier.lines);
        }
        self.push("tool_call", text);
        if let Some(last) = self.output.back_mut() {
            last.tool = Some(tool);
        }
    }

    /// The running turn's newest message ends with a question mark.
    /// The running turn ends with a question: its newest message ends with a question mark,
    /// or with a question and the options it offers ("- [1] a.txt"), or a call of the agent's
    /// own question tool still waits (`ask_question` of Antigravity, hand test 221 finding a).
    fn ends_with_question(&self) -> bool {
        let turn = || self.output.iter().rev().take_while(|e| e.kind != "prompt");
        let asks = turn().find(|e| e.kind == "message").is_some_and(|e| {
            e.text
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty() && (l.ends_with('?') || !is_option_line(l)))
                .is_some_and(|l| l.ends_with('?'))
        });
        asks || turn()
            .filter_map(|e| e.tool.as_ref())
            .any(|t| crate::ai_sessions::tool_rows::is_question(t) && t.status == "pending")
    }

    /// The paths the running turn's edit, delete and move calls name, relative to `root`.
    fn edited(&self, root: &Path) -> Vec<String> {
        self.output
            .iter()
            .rev()
            .take_while(|e| e.kind != "prompt")
            .filter_map(|e| e.tool.as_ref())
            .filter(|t| matches!(t.kind.as_str(), "edit" | "delete" | "move"))
            .map(|t| {
                Path::new(&t.target)
                    .strip_prefix(root)
                    .map_or(t.target.clone(), |r| r.display().to_string())
                    .replace('\\', "/")
            })
            .collect()
    }

    /// Streamed chunks of one kind join the newest entry while it is of that kind.
    fn append(&mut self, kind: &str, chunk: &str) {
        match self.output.back_mut() {
            Some(last) if last.kind == kind && last.text.chars().count() < ENTRY_CHARS => {
                last.text.push_str(chunk);
                last.time = unix_now();
            }
            _ => self.push(kind, chunk),
        }
    }

    /// Sign-in buttons apply (behaviour 34, v3.1): no session, none running, the agent alive
    /// and not failed, and it asked for a sign-in.
    fn needs_sign_in(&self) -> bool {
        self.session.is_none()
            && self.signing.is_none()
            && self.fatal.is_none()
            && !self.exited
            && (self.sign_in.is_some() || self.sign_in_failed.is_some())
    }

    /// The state the facts say (behaviour 7), in this order.
    fn derive(&self) -> (AgentState, String) {
        if self.exited {
            if let Some(f) = &self.fatal {
                return (AgentState::Failed, f.clone());
            }
            let how = match self.exit_code {
                Some(c) => format!("exit code {c}"),
                None => "ended by a signal".into(),
            };
            if self.stopping {
                return (AgentState::Done, format!("stopped ({how})"));
            }
            return if self.exit_code == Some(0) {
                (AgentState::Done, "the agent ended (exit code 0)".into())
            } else {
                (AgentState::Failed, format!("{DIED}{how}"))
            };
        }
        if let Some(f) = &self.fatal {
            return (AgentState::Failed, f.clone());
        }
        if self.stopping {
            return (AgentState::Working, "stopping".into());
        }
        if self.headless {
            return (
                AgentState::Working,
                "running its one prompt (headless CLI)".into(),
            );
        }
        if self.terminal {
            return (
                AgentState::Working,
                "running in its confined terminal".into(),
            );
        }
        if let Some(c) = &self.confused {
            return (AgentState::Unknown, c.clone());
        }
        if self.stdout_closed {
            return (
                AgentState::Unknown,
                "the agent closed its output but its process still runs".into(),
            );
        }
        if let Some(p) = self.permissions.front() {
            return (
                AgentState::WaitingForApproval,
                format!(
                    "{} permission request(s) wait; the first: request {}",
                    self.permissions.len(),
                    p.request
                ),
            );
        }
        if self.session.is_none() {
            // The outcome of a sign-in through the agent (behaviour 34, v3.1).
            if let Some(m) = &self.signing {
                return (
                    AgentState::Working,
                    format!(
                        "signing in through `{m}`: finish it where the agent opened it, its browser page or program"
                    ),
                );
            }
            if let Some(failed) = &self.sign_in_failed {
                return (AgentState::WaitingForInput, failed.clone());
            }
            if let Some(why) = &self.sign_in {
                return (
                    AgentState::WaitingForInput,
                    format!("sign in through the agent to open the session: {why}"),
                );
            }
            return (
                AgentState::Working,
                "starting: initialize and open the session".into(),
            );
        }
        if self.prompt_id.is_some() && self.cancelling {
            return (
                AgentState::Working,
                "stopping the turn on your request".into(),
            );
        }
        if self.prompt_id.is_some() {
            return (AgentState::Working, "a prompt is running".into());
        }
        if self.recording {
            return (
                AgentState::Working,
                "recording what the turn changed in the workspace".into(),
            );
        }
        if let Some(n) = &self.needs_input {
            return (AgentState::WaitingForInput, n.clone());
        }
        // Not the person: a cap ended the turn (`SPEC-0367` v2 behaviour 10).
        if self.stopped_by_you
            && let Some(why) = &self.blocked
        {
            return (
                AgentState::Idle,
                format!("its turn was stopped; it takes no further prompt: {why}"),
            );
        }
        if self.stopped_by_you {
            return (
                AgentState::Idle,
                "you stopped the turn; waits for the next prompt".into(),
            );
        }
        if self.turns == 0 && self.resumed {
            return (
                AgentState::WaitingForInput,
                "resumed its saved session; waits for your next prompt".into(),
            );
        }
        if self.turns == 0 {
            return (
                AgentState::WaitingForInput,
                match &self.signed_in {
                    Some(m) => format!(
                        "signed in through `{m}`; the session is open and waits for the first prompt"
                    ),
                    None => "the session is open and waits for the first prompt".into(),
                },
            );
        }
        (
            AgentState::Idle,
            "the last turn ended; waits for the next prompt".into(),
        )
    }
}

struct Hosted {
    id: String,
    agent: String,
    root: PathBuf,
    /// Where it works: the workspace, or the workspace's place in its agent worktree (v6
    /// behaviour 47).
    cwd: PathBuf,
    /// Its agent worktree's name, when it has one.
    worktree: Option<String>,
    started_at: u64,
    pid: u32,
    /// The process in its sandbox; the allowlist proxy lives as long as it (v4 behaviour 38).
    child: Mutex<Launched>,
    /// How it is ended together with what it started (`SPEC-0393` behaviour 11).
    ending: ending::Ending,
    /// The private temporary folder, removed when the process ended (v4 behaviour 39); none when a server
    /// runs the agent elsewhere (v10.6 behaviour 38a), as with the two after it.
    tmp: Option<PathBuf>,
    /// Its runtime environment and test database inside `tmp` (`SPEC-0365` v3).
    session: Mutex<Option<session_env::SessionEnv>>,
    stdin: Mutex<Option<Box<dyn Write + Send>>>,
    /// Another name of `cwd` that the agent knows (`SPEC-0386` behaviour 67h).
    known_as: Option<outside::Names>,
    facts: Mutex<Facts>,
    changed: Condvar,
    /// The turns' changes (behaviours 26–28). Locked after `facts` when both are needed.
    turns: Mutex<TurnLog>,
    /// The MCP servers of its session (v3 behaviour 35).
    mcp_servers: Vec<Value>,
    /// The shared agent configuration for its first prompt (v5.7 behaviour 45).
    shared_config: Option<SharedConfig>,
    /// Where its stand-ins of `open` and `xdg-open` put addresses (v5.3 behaviour 44).
    open_requests: Option<PathBuf>,
    /// Whether it may listen on loopback (v5.1 behaviour 42): then `http://` to loopback opens.
    listen_loopback: bool,
    /// The saved session it loads instead of opening a new one (v5.8 behaviour 46).
    resumes: Option<String>,
    /// Its record in the session history while the host records (`SPEC-0344` v4). Locked after
    /// `facts` when both are needed.
    history: Mutex<Option<history::HostedHistory>>,
    /// What its adapter offers and allows (v8 behaviour 50).
    adapter: adapter::Effective,
    /// A headless CLI (v9 behaviour 55).
    headless: bool,
    /// A terminal agent in a confined terminal (v9.4 behaviour 61).
    terminal: bool,
    /// The sums of the budget across agents of its host (v9.6 behaviour 63).
    ledger: Arc<budget::Ledger>,
}

/// A running session's runtime environment as `agent_session_env` answers it (`SPEC-0365` v3
/// behaviour 22).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionView {
    /// The hosted id.
    pub id: String,
    /// Its definition's id.
    pub agent: String,
    /// Where it works.
    pub cwd: PathBuf,
    /// Its agent worktree's name, when it has one.
    pub worktree: Option<String>,
    /// That worktree's branch.
    pub branch: Option<String>,
    /// Its runtime folder, `CARGO_TARGET_DIR` and test database.
    pub env: session_env::SessionEnv,
    /// The test database's size in bytes.
    pub database_bytes: Option<u64>,
}

impl Hosted {
    /// `None` for an agent that a server runs: it has none of these here.
    fn session_view(&self) -> Option<SessionView> {
        let env = lock(&self.session).clone()?;
        Some(SessionView {
            id: self.id.clone(),
            agent: self.agent.clone(),
            cwd: self.cwd.clone(),
            worktree: self.worktree.clone(),
            branch: self
                .worktree
                .as_ref()
                .map(|n| format!("{}{n}", crate::agent_worktree::BRANCH_PREFIX)),
            database_bytes: env.database_bytes(),
            env,
        })
    }
}

/// The workspace recorded before the running turn and the changes of the ended turns.
#[derive(Debug, Default)]
struct TurnLog {
    pending: Option<(u64, String, crate::agent_turns::Snapshot)>,
    done: VecDeque<crate::agent_turns::TurnChanges>,
}

/// Compares the workspace after a turn with the record taken before it (behaviour 27), keeps the
/// changes and lets the agent leave `working`.
fn record_turn(h: &Hosted) {
    let pending = lock(&h.turns).pending.take();
    let Some((turn, prompt, before)) = pending else {
        return;
    };
    let mut changes = crate::agent_turns::compare(&h.cwd, &before, turn, &prompt);
    let edited = lock(&h.facts).edited(&h.cwd);
    changes.mark_commands(&edited);
    let summary = if changes.files.is_empty() {
        format!("turn {turn} changed no file in the workspace")
    } else {
        format!(
            "turn {turn} changed {} file(s) in the workspace: {}",
            changes.files.len(),
            changes
                .files
                .iter()
                .map(|c| format!("{} ({:?}, +{} −{})", c.path, c.kind, c.added, c.removed))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    {
        let mut t = lock(&h.turns);
        t.done.push_back(changes);
        while t.done.len() > crate::agent_turns::TURNS_KEPT {
            t.done.pop_front();
        }
    }
    // v7 behaviour 48: the commits it made in its own Git folder go to its branch, checked.
    let commits =
        h.worktree.as_deref().and_then(|name| {
            match crate::agent_worktree::take_commits(&h.root, name) {
                Ok(None) => None,
                Ok(Some(taken)) => Some(taken.words()),
                Err(e) => Some(format!(
                    "commits of {}{name} not taken: {e}",
                    crate::agent_worktree::BRANCH_PREFIX
                )),
            }
        });
    let mut f = lock(&h.facts);
    f.recording = false;
    f.push("changes", summary);
    if let Some(commits) = commits {
        f.push("commits", commits);
    }
    h.settle(&mut f);
}

/// A temporary folder of the agent's own below the system's, readable by the user only
/// (v4 behaviour 39).
/// The number of a hosted id `<definition>-<n>`.
pub(crate) fn id_number(id: &str) -> Option<u64> {
    id.rsplit_once('-').and_then(|(_, n)| n.parse().ok())
}

fn private_tmp(agent: &str, n: u64) -> std::io::Result<PathBuf> {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-agent-{agent}-{}-{made}-{n}-{nanos}",
        std::process::id()
    ));
    crate::private_fs::create_dir(&dir)?;
    Ok(dir)
}

/// A new, empty folder in the temporary folder for one test, never one another test of this
/// process has: the clock alone does not tell tests apart that start at the same moment (macOS
/// counts only microseconds), so a number counts them, and an existing folder is refused rather
/// than shared.
#[cfg(test)]
pub(crate) fn test_folder(prefix: &str) -> PathBuf {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{made}-{nanos}", std::process::id()));
    std::fs::create_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Hosted {
    /// Recomputes the state after a change of the facts; a new state that needs the person
    /// raises a notice (behaviour 8). Wakes every waiter.
    fn settle(&self, f: &mut Facts) {
        let (state, detail) = f.derive();
        if f.state != Some(state) {
            f.state = Some(state);
            f.since = unix_now();
            f.push("state", format!("{}: {detail}", state.name()));
            if state.notifies() {
                let text = format!(
                    "Agent `{}` is {}: {detail}",
                    self.id,
                    state.name().replace('_', " ")
                );
                f.notices.push_back(Notice {
                    time: unix_now(),
                    agent: self.id.clone(),
                    state,
                    text: text.clone(),
                });
                while f.notices.len() > NOTICES_KEPT {
                    f.notices.pop_front();
                }
                let kind = if state == AgentState::Failed {
                    Kind::Error
                } else {
                    Kind::Info
                };
                NotificationRegistry::global().record(&self.root, &text, kind);
            }
        }
        f.detail = detail;
        self.changed.notify_all();
    }

    fn snapshot(&self, f: &Facts) -> AgentSnapshot {
        AgentSnapshot {
            id: self.id.clone(),
            agent: self.agent.clone(),
            state: f.state.unwrap_or(AgentState::Unknown),
            detail: f.detail.clone(),
            state_since: f.since,
            started_at: self.started_at,
            pid: self.pid,
            session_ready: f.session.is_some(),
            protocol_version: f.protocol,
            turns: f.turns,
            progress: f.progress,
            last_stop_reason: f.last_stop_reason.clone(),
            pending_approvals: f.permissions.iter().cloned().collect(),
            exit_code: f.exit_code,
            exited: f.exited,
            output_seq: f.next_seq,
            notices: f.notices.iter().cloned().collect(),
            title: f.title.clone(),
            modes: f.modes.clone(),
            current_mode: f.current_mode.clone(),
            models: f.models.clone(),
            current_model: f.current_model.clone(),
            model_header: f.model_header.clone(),
            start_entries: f.start_entries.clone(),
            reported: f.reported.clone(),
            auth_methods: f.auth_methods.clone(),
            needs_sign_in: f.needs_sign_in(),
            sign_in_retry: f.needs_sign_in() && f.sign_in_failed.is_some(),
            ide_tools: !self.mcp_servers.is_empty(),
            shared_config: self.shared_config.clone(),
            sandbox: lock(&self.child).summary(),
            signing: f.signing.clone(),
            sign_in_failure: f.sign_in_failure.clone(),
            pending_reason: f.reason.clone(),
            open_request: f.open_request.clone(),
            cwd: self.cwd.clone(),
            worktree: self.worktree.clone(),
        }
    }

    /// Takes the addresses the agent's stand-ins handed over (v5.3 behaviour 44): each is
    /// checked; only while a sign-in waits or runs, at most [`crate::agent_open_url::RATE_MAX`]
    /// a minute, is the newest kept for the person to open. Every request leaves an entry.
    fn take_open_requests(&self) {
        let Some(asked) = &self.open_requests else {
            return;
        };
        let got = crate::agent_open_url::take_requests(asked);
        if got.is_empty() {
            return;
        }
        let mut f = lock(&self.facts);
        for req in got {
            let checked = req.and_then(|url| {
                let host = crate::agent_open_url::check_url(&url, self.listen_loopback)?;
                if f.session.is_some() || (f.signing.is_none() && !f.needs_sign_in()) {
                    return Err("only a sign-in's address is opened, and no sign-in runs".into());
                }
                if !f.open_rate.take(Instant::now()) {
                    return Err(format!(
                        "more than {} addresses in a minute",
                        crate::agent_open_url::RATE_MAX
                    ));
                }
                Ok((url, host))
            });
            match checked {
                Ok((url, host)) => {
                    f.push(
                        "host",
                        format!(
                            "the agent asks to open {host} for its sign-in; shown for you to open"
                        ),
                    );
                    f.open_request = Some(crate::agent_open_url::OpenRequest {
                        url,
                        host,
                        time: unix_now(),
                    });
                }
                Err(why) => f.push(
                    "host",
                    format!("refused to open an address for the agent: {why}"),
                ),
            }
        }
        self.settle(&mut f);
    }

    /// What a message from the agent adds to its progress: nothing while a resumed agent loads
    /// its session, so the handshake and the replayed history are no progress (v5.8 behaviour 46).
    fn counts(&self, f: &Facts) -> u64 {
        u64::from(self.resumes.is_none() || f.session.is_some())
    }

    /// `session/load` of the saved session, or `session/new` for a new one; an agent that does
    /// not advertise `loadSession` cannot resume (v5.8 behaviour 46).
    fn open_session(&self, f: &mut Facts) -> Option<Value> {
        let Some(saved) = &self.resumes else {
            return Some(self.session_new(f));
        };
        if !f.load_session {
            f.fatal = Some(
                "the agent no longer advertises `loadSession`, so its saved session cannot be resumed"
                    .into(),
            );
            return None;
        }
        let id = f.id();
        f.load_id = Some(id);
        f.push("host", "loading the saved session (session/load)");
        Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "session/load",
            "params": {"sessionId": saved, "cwd": self.cwd, "mcpServers": self.mcp_servers},
        }))
    }

    /// Takes the modes and models a session's answer offers (behaviours 32, 33).
    fn take_offers(f: &mut Facts, result: &Value) {
        f.modes = offers(&result["modes"]["availableModes"], "id");
        f.current_mode = result["modes"]["currentModeId"].as_str().map(str::to_owned);
        f.models = offers(&result["models"]["availableModels"], "modelId");
        f.current_model = result["models"]["currentModelId"]
            .as_str()
            .map(str::to_owned);
    }

    /// `session/new` for this agent's workspace and MCP servers.
    fn session_new(&self, f: &mut Facts) -> Value {
        let new_id = f.id();
        f.new_id = Some(new_id);
        json!({
            "jsonrpc": "2.0",
            "id": new_id,
            "method": "session/new",
            "params": {"cwd": self.cwd, "mcpServers": self.mcp_servers},
        })
    }

    /// Writes messages to the agent, one per line. A write that fails marks the protocol failed.
    fn send(&self, messages: Vec<Value>) {
        if messages.is_empty() {
            return;
        }
        let mut failed = None;
        {
            let mut stdin = lock(&self.stdin);
            match stdin.as_mut() {
                Some(w) => {
                    for mut m in messages {
                        if let Some(names) = &self.known_as {
                            names.outward(&mut m);
                        }
                        let mut line = m.to_string();
                        line.push('\n');
                        if let Err(e) = w.write_all(line.as_bytes()).and_then(|()| w.flush()) {
                            failed = Some(e.to_string());
                            break;
                        }
                    }
                }
                None => failed = Some("the agent's input is closed".into()),
            }
        }
        if let Some(e) = failed {
            let mut f = lock(&self.facts);
            if !f.stopping && !f.exited {
                f.fatal = Some(format!("writing to the agent failed: {e}"));
                self.settle(&mut f);
            }
        }
    }

    /// Takes its process off the list of behaviour 3a of `SPEC-0349`; an agent elsewhere has none here.
    fn unregister(&self) {
        if self.pid != 0 {
            nested::unregister(self.pid);
        }
    }

    /// Ends it and what it started at once.
    fn kill(&self) {
        self.end_tree(ending::Grace::AT_ONCE, || {});
    }

    /// Logs the proxy's new decisions of a headless CLI, each a line of the agent log and an
    /// output entry; ends it when a line cannot be written or it asked for more connections
    /// than can be logged (v9 behaviour 57).
    fn log_connections(&self) {
        if !self.headless && !self.terminal {
            return;
        }
        let summary = lock(&self.child).summary();
        let decisions = summary.map(|s| s.decisions).unwrap_or_default();
        let mut f = lock(&self.facts);
        let new = decisions.get(f.connections_logged..).unwrap_or_default();
        if new.is_empty() {
            return;
        }
        let mut failed = None;
        for (d, line) in new
            .iter()
            .zip(headless::connection_lines(&self.id, new, unix_now()))
        {
            let verdict = if d.allowed { "allowed" } else { "refused" };
            f.push(
                "network",
                format!("{} {verdict}: {}", d.destination, d.reason),
            );
            if let Err(e) = crate::log_agent_action(&self.root, &line) {
                failed.get_or_insert(format!(
                    "a connection could not be logged ({e}), so the headless CLI was ended"
                ));
            }
        }
        f.connections_logged = decisions.len();
        if decisions.len() > headless::MAX_CONNECTIONS {
            failed.get_or_insert(format!(
                "it asked for more than {} connections, more than can all be logged, so it was ended",
                headless::MAX_CONNECTIONS
            ));
        }
        if let Some(why) = failed {
            f.fatal.get_or_insert(why);
            self.settle(&mut f);
            drop(f);
            self.kill();
        }
    }

    /// Handles one line from the agent's stdout and answers what must be sent back.
    fn handle_line(&self, f: &mut Facts, line: &[u8]) -> Vec<Value> {
        let mut out = Vec::new();
        let msg: Value = match serde_json::from_slice(line) {
            Ok(mut v @ Value::Object(_)) if v["jsonrpc"] == "2.0" => {
                if let Some(names) = &self.known_as {
                    names.inward(&mut v);
                }
                v
            }
            _ => {
                if line.iter().all(u8::is_ascii_whitespace) {
                    return out;
                }
                f.confused = Some("the agent wrote a line that is no JSON-RPC 2.0 message".into());
                f.push("host", "a line that is no JSON-RPC 2.0 message was ignored");
                return out;
            }
        };
        f.confused = None;
        let method = msg["method"].as_str();
        let id = msg.get("id").filter(|v| !v.is_null()).cloned();
        match (method, id) {
            (Some(m), Some(rpc_id)) => self.agent_request(f, m, rpc_id, &msg["params"], &mut out),
            (Some(m), None) => {
                if m == "session/update" {
                    self.session_update(f, &msg["params"]["update"]);
                    self.end_turn_for_kind(f, &msg["params"]["update"], &mut out);
                } else if m == MODEL_NOTICE {
                    model_notice(f, &msg["params"]);
                } else if m == reported::USAGE_NOTICE
                    && f.session.is_some()
                    && msg["params"]["sessionId"].as_str() == f.session.as_deref()
                {
                    let turn = f.turns + 1;
                    f.reported.notice(&msg["params"], turn, unix_now());
                }
            }
            (None, Some(rpc_id)) => self.response(f, &rpc_id, &msg, &mut out),
            (None, None) => {
                f.confused = Some("the agent sent a message without method and id".into());
            }
        }
        if let Some(why) = self.session_cap(f, "call") {
            self.budget_cut(f, why, &mut out);
        }
        out
    }

    /// Counts the session's use and answers why it is at a session cap (`SPEC-0367` v2
    /// behaviour 10): kept when a call or file was added, else checked at most once a second;
    /// a refusal is logged as one of `what`. Nothing without a session budget or once blocked.
    fn session_cap(&self, f: &mut Facts, what: &str) -> Option<String> {
        let session = f.session.clone()?;
        if f.blocked.is_some() || !self.ledger.has_session_caps() {
            return None;
        }
        let now = Instant::now();
        let mark = *f.run_mark.get_or_insert(now);
        let seconds = now.duration_since(mark).as_secs();
        let counted = f.use_pending != budget::kept::SessionUse::default();
        let due = what != "call"
            || f.use_checked
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1));
        if !counted && !due {
            return None;
        }
        f.use_checked = Some(now);
        let key = format!("{}/{session}", self.agent);
        let mut more = std::mem::take(&mut f.use_pending);
        let keep = counted || seconds >= 60;
        let unkept = if keep {
            more.seconds = seconds;
            f.run_mark = Some(mark + Duration::from_secs(seconds));
            0
        } else {
            seconds
        };
        self.ledger
            .use_session(&self.id, &key, keep.then_some(more), unkept, what)
    }

    /// Ends the running turn once the session's running time is used up, also when the agent reports
    /// nothing and no window looks (`SPEC-0393` behaviour 22). Between turns nothing runs, and the
    /// next prompt is checked anyway.
    fn end_at_running_time(&self) {
        if !self.ledger.has_running_time_cap() {
            return;
        }
        let mut out = Vec::new();
        {
            let mut f = lock(&self.facts);
            if f.prompt_id.is_none() || f.cancelling {
                return;
            }
            if let Some(why) = self.session_cap(&mut f, "call") {
                self.budget_cut(&mut f, why, &mut out);
                self.settle(&mut f);
            }
        }
        self.send(out);
    }

    /// Ends the running turn and refuses further prompts at a session cap (`SPEC-0367` v2
    /// behaviour 10): waiting permission requests are cancelled, as Stop cancels them.
    fn budget_cut(&self, f: &mut Facts, why: String, out: &mut Vec<Value>) {
        f.push("host", format!("further prompts are refused: {why}"));
        f.blocked = Some(why);
        if let (Some(s), Some(_)) = (f.session.clone(), f.prompt_id) {
            f.cancelling = true;
            out.extend(f.permissions.drain(..).map(|p| {
                json!({"jsonrpc": "2.0", "id": p.rpc_id, "result": {"outcome": {"outcome": "cancelled"}}})
            }));
            out.push(
                json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}}),
            );
        }
    }

    fn agent_request(
        &self,
        f: &mut Facts,
        method: &str,
        rpc_id: Value,
        params: &Value,
        out: &mut Vec<Value>,
    ) {
        f.progress += 1;
        if method == "session/request_permission" {
            let options: Vec<PermissionOption> = params["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|o| {
                            Some(PermissionOption {
                                option_id: o["optionId"].as_str()?.to_owned(),
                                name: o["name"].as_str().unwrap_or("").to_owned(),
                                kind: o["kind"].as_str().unwrap_or("").to_owned(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            if options.is_empty() || f.stopping || f.blocked.is_some() {
                out.push(json!({"jsonrpc": "2.0", "id": rpc_id, "result": {"outcome": {"outcome": "cancelled"}}}));
                return;
            }
            f.next_request += 1;
            let title = params["toolCall"]["title"]
                .as_str()
                .unwrap_or("(no title)")
                .to_owned();
            let kind = params["toolCall"]["kind"].as_str().unwrap_or("").to_owned();
            // v8 behaviour 51: a kind the adapter does not allow is refused here, never pending.
            if !self.adapter.kind_allowed(&kind) {
                let outcome = match options.iter().find(|o| o.kind == "reject_once") {
                    Some(o) => json!({"outcome": "selected", "optionId": o.option_id}),
                    None => json!({"outcome": "cancelled"}),
                };
                f.push(
                    "refused",
                    format!(
                        "request for a `{}` tool call refused: the agent's adapter allows {}",
                        if kind.is_empty() {
                            "other"
                        } else {
                            kind.as_str()
                        },
                        self.adapter.kinds_words()
                    ),
                );
                out.push(json!({"jsonrpc": "2.0", "id": rpc_id, "result": {"outcome": outcome}}));
                return;
            }
            let diffs = proposed_diffs(&params["toolCall"]);
            let (command, cwd) = requested_command(&params["toolCall"]);
            let similar_refused = similar_to(&f.refused, &kind, &title, &diffs);
            f.push(
                "permission",
                format!(
                    "request {}: {title} — options: {}{}{}",
                    f.next_request,
                    options
                        .iter()
                        .map(|o| format!("{} ({})", o.option_id, o.kind))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if diffs.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " — edits: {}",
                            diffs
                                .iter()
                                .map(|d| d.path.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    },
                    similar_refused
                        .map(|r| format!(
                            " — you refused a similar request in this turn (request {r})"
                        ))
                        .unwrap_or_default()
                ),
            );
            f.permissions.push_back(PendingPermission {
                request: f.next_request,
                title,
                kind,
                options,
                asked_at: unix_now(),
                diffs,
                similar_refused,
                command,
                cwd,
                rpc_id,
            });
            return;
        }
        // No other capability is offered (behaviour 14): file system, terminal, anything else.
        f.push(
            "refused",
            format!("the agent asked for `{method}`, which Ferris IDEA does not offer"),
        );
        out.push(json!({
            "jsonrpc": "2.0",
            "id": rpc_id,
            "error": {"code": -32601, "message": format!("method not found: Ferris IDEA offers no `{method}` to hosted agents (SPEC-0348)")},
        }));
    }

    /// Ends the running turn once when the agent reports a tool call of a kind its adapter does
    /// not allow (v8 behaviour 51).
    fn end_turn_for_kind(&self, f: &mut Facts, update: &Value, out: &mut Vec<Value>) {
        let kind = update["kind"].as_str().unwrap_or("");
        if update["sessionUpdate"] != "tool_call"
            || self.adapter.kind_allowed(kind)
            || f.kind_cancelled
            || f.prompt_id.is_none()
        {
            return;
        }
        let Some(session) = f.session.clone() else {
            return;
        };
        f.kind_cancelled = true;
        f.push(
            "refused",
            format!(
                "the agent reported a `{}` tool call; its adapter allows {}, so the turn was stopped",
                if kind.is_empty() { "other" } else { kind },
                self.adapter.kinds_words()
            ),
        );
        out.push(
            json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}}),
        );
    }

    fn session_update(&self, f: &mut Facts, update: &Value) {
        f.progress += self.counts(f);
        let text_of = |c: &Value| match c["type"].as_str() {
            Some("text") => c["text"].as_str().unwrap_or("").to_owned(),
            Some(t) => format!("[{t} content]"),
            None => String::new(),
        };
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => f.append("message", &text_of(&update["content"])),
            Some("agent_thought_chunk") => f.append("thought", &text_of(&update["content"])),
            Some(u @ ("tool_call" | "tool_call_update")) => {
                let first = u == "tool_call";
                let status = match update["status"].as_str() {
                    Some(s) => s,
                    None if first => "pending",
                    None => return,
                };
                let what = update["title"]
                    .as_str()
                    .or(update["toolCallId"].as_str().filter(|_| !first))
                    .unwrap_or(if first { "(no title)" } else { "(tool call)" });
                let tool = ToolCall {
                    id: update["toolCallId"].as_str().unwrap_or("").to_owned(),
                    kind: update["kind"].as_str().unwrap_or("").to_owned(),
                    status: status.to_owned(),
                    target: if first
                        || update["locations"].is_array()
                        || update["rawInput"].is_object()
                    {
                        tool_target(update, &self.cwd)
                    } else {
                        String::new()
                    },
                    lines: proposed_lines(update),
                };
                // SPEC-0367 v2 behaviour 10: each call once, each written file once.
                if !tool.id.is_empty() && f.calls_seen.insert(tool.id.clone()) {
                    f.use_pending.calls += 1;
                }
                if matches!(tool.kind.as_str(), "edit" | "delete" | "move")
                    && status == "completed"
                    && !tool.target.is_empty()
                    && f.files_seen.insert(tool.target.clone())
                {
                    f.use_pending.files += 1;
                }
                f.push_tool(format!("{what} [{status}]"), tool);
                if let (Some(r), Some(t)) = (
                    lock(&self.history).as_mut(),
                    f.output.back().and_then(|e| e.tool.as_ref()),
                ) {
                    r.tool(t);
                }
            }
            Some("current_mode_update") => {
                if let Some(m) = update["currentModeId"].as_str() {
                    f.push("host", format!("the agent reports mode {m}"));
                    f.current_mode = Some(m.chars().take(200).collect());
                }
            }
            Some("plan") => {
                let items: Vec<String> = update["entries"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|e| {
                                format!(
                                    "- [{}] {}",
                                    e["status"].as_str().unwrap_or("pending"),
                                    e["content"].as_str().unwrap_or("")
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                f.push("plan", items.join("\n"));
            }
            _ => {}
        }
    }

    fn response(&self, f: &mut Facts, rpc_id: &Value, msg: &Value, out: &mut Vec<Value>) {
        f.progress += self.counts(f);
        let id = rpc_id.as_u64();
        let error = msg.get("error").map(|e| {
            e["message"]
                .as_str()
                .unwrap_or("(no message)")
                .chars()
                .take(500)
                .collect::<String>()
        });
        let result = &msg["result"];
        if id.is_some() && id == f.init_id {
            f.init_id = None;
            if let Some(e) = error {
                f.fatal = Some(format!("initialize failed: {e}"));
                return;
            }
            let version = result["protocolVersion"].as_u64();
            f.protocol = version;
            if version != Some(PROTOCOL_VERSION) {
                f.fatal = Some(format!(
                    "the agent answered protocol version {}; Ferris IDEA speaks ACP version {PROTOCOL_VERSION}",
                    result["protocolVersion"]
                ));
                return;
            }
            f.auth_methods = offers(&result["authMethods"], "id");
            f.load_session = result["agentCapabilities"]["loadSession"].as_bool() == Some(true);
            out.extend(self.open_session(f));
        } else if id.is_some() && id == f.load_id {
            f.load_id = None;
            if let Some(e) = error {
                f.fatal = Some(format!("loading the saved session failed: {e}"));
                return;
            }
            f.session = self.resumes.clone();
            f.resumed = true;
            Self::take_offers(f, result);
            f.push("host", "resumed the saved session (session/load)");
        } else if id.is_some() && id == f.new_id {
            f.new_id = None;
            if let Some(e) = error {
                // Signed in, yet no session: asking for the sign-in again would not help
                // (behaviour 34, v3.1).
                if let Some(m) = &f.signed_in {
                    let why =
                        format!("signed in through `{m}`, but the agent opens no session: {e}");
                    f.push("host", why.clone());
                    f.fatal = Some(why);
                    return;
                }
                // An agent that offers ways to sign in waits for the person (v3 behaviour 34).
                if !f.auth_methods.is_empty() {
                    f.push(
                        "host",
                        format!("opening the session failed: {e}; sign in through the agent"),
                    );
                    f.sign_in = Some(e);
                    return;
                }
                f.fatal = Some(format!(
                    "opening the session failed: {e} (sign-in happens in the agent's own program; Ferris IDEA never passes credentials)"
                ));
                return;
            }
            match result["sessionId"].as_str() {
                Some(s) if !s.is_empty() => {
                    f.session = Some(s.to_owned());
                    f.open_request = None;
                    f.sign_in = None;
                    f.sign_in_failed = None;
                    Self::take_offers(f, result);
                    f.push_start("session open");
                }
                _ => f.fatal = Some("the agent opened a session without an id".into()),
            }
        } else if id.is_some() && id == f.prompt_id {
            f.prompt_id = None;
            // The turn the person stopped stays Stopped, whatever reason the agent gives.
            f.stopped_by_you = std::mem::take(&mut f.cancelling);
            f.turns += 1;
            f.reported.turn_ended(f.turns);
            // v9.6 behaviour 63: every turn counts toward the budget across agents.
            let usage = error.is_none().then(|| &result["_meta"][USAGE_META]);
            let cost = budget::cost(usage);
            f.counted_micros = f.counted_micros.saturating_add(cost.unwrap_or(0));
            if budget::without_price(usage) {
                self.ledger.unpriced(&self.id);
            }
            if let Some(why) = self.ledger.charge(&self.id, cost) {
                f.push("host", format!("further prompts are refused: {why}"));
                f.blocked = Some(why);
            }
            if let Some(budget) = self.adapter.budget_micros
                && let Some(why) = adapter::charge(budget, &mut f.spent_micros, usage)
            {
                f.push("host", format!("further prompts are refused: {why}"));
                f.blocked = Some(why);
            }
            if let Some(r) = lock(&self.history).as_mut() {
                let reason = match (&error, result["stopReason"].as_str()) {
                    (Some(_), _) => "error",
                    (None, r) => r.unwrap_or(""),
                };
                // An answer with an error reports nothing (behaviour 29).
                let usage = error.is_none().then(|| &result["_meta"][USAGE_META]);
                r.turn_ended(f.turns, reason, usage);
            }
            if let Some(e) = error {
                f.last_stop_reason = None;
                // An agent that answers Stop with an error has still stopped.
                if !f.stopped_by_you {
                    f.needs_input =
                        Some(format!("the agent answered the prompt with an error: {e}"));
                }
                return;
            }
            let reason = result["stopReason"].as_str().unwrap_or("").to_owned();
            f.needs_input = match reason.as_str() {
                // A turn that ends with a question waits for the answer (`SPEC-0363` b. 32).
                "end_turn" if !f.stopped_by_you && f.ends_with_question() => {
                    Some("the agent asks you".into())
                }
                "end_turn" | "cancelled" => None,
                "max_tokens" => Some("the turn stopped at the token limit".into()),
                "max_turn_requests" => {
                    Some("the turn stopped at the limit of model requests".into())
                }
                "refusal" => Some("the agent refused to go on".into()),
                other => {
                    f.confused = Some(format!(
                        "the agent ended the turn with the unknown stop reason `{other}`"
                    ));
                    None
                }
            };
            f.last_stop_reason = Some(reason);
        } else if let Some(asked) = id.and_then(|i| f.asked.remove(&i)) {
            match (asked, error) {
                (Asked::Mode(m), None) => {
                    f.push("host", format!("mode set to {m}"));
                    f.current_mode = Some(m);
                }
                (Asked::Model(m), None) => {
                    f.push("host", format!("model set to {m}"));
                    f.current_model = Some(m);
                }
                (Asked::SignIn(m), None) => {
                    f.signing = None;
                    f.sign_in_failed = None;
                    f.sign_in_failure = None;
                    f.signed_in = Some(m.clone());
                    f.push(
                        "host",
                        format!("signed in through `{m}`; opening the session"),
                    );
                    let msg = self.session_new(f);
                    out.push(msg);
                }
                (Asked::Mode(m), Some(e)) => {
                    // In the names the person chose from: the id says nothing to them.
                    let name = f.modes.iter().find(|o| o.id == m).map(|o| o.name.clone());
                    let name = name.filter(|n| !n.is_empty()).unwrap_or(m);
                    f.push("host", format!("The mode was not changed to “{name}”: {e}"))
                }
                (Asked::Model(m), Some(e)) => {
                    f.push("host", format!("the agent refused model {m}: {e}"))
                }
                (Asked::SignIn(m), Some(e)) => {
                    f.signing = None;
                    let why = format!(
                        "signing in through `{m}` failed: {e}; try again or choose another way"
                    );
                    f.push("host", why.clone());
                    f.sign_in_failed = Some(why);
                    f.sign_in_failure = Some((m, e.to_string()));
                }
            }
        } else {
            f.confused = Some(format!(
                "the agent answered a request the host never sent ({rpc_id})"
            ));
        }
    }
}

/// Reads one line of at most `max` bytes; `None` at the end. A longer line is consumed and
/// answered as `Some(None)`.
fn read_line(r: &mut impl BufRead, max: usize) -> std::io::Result<Option<Option<Vec<u8>>>> {
    let mut buf = Vec::new();
    let mut too_long = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok(if buf.is_empty() && !too_long {
                None
            } else if too_long {
                Some(None)
            } else {
                Some(Some(buf))
            });
        }
        let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !too_long {
            if buf.len() + take > max {
                too_long = true;
                buf = Vec::new();
            } else {
                buf.extend_from_slice(&chunk[..take]);
            }
        }
        r.consume(take);
        if done {
            if too_long {
                return Ok(Some(None));
            }
            if buf.last() == Some(&b'\n') {
                buf.pop();
            }
            return Ok(Some(Some(buf)));
        }
    }
}

/// What a confined terminal shows, kept as bytes (v9.4 behaviour 61).
fn read_terminal(h: Arc<Hosted>, out: impl Read) {
    terminal::read_all(out, |bytes| {
        let mut f = lock(&h.facts);
        f.screen.push(bytes);
        h.changed.notify_all();
    });
    let mut f = lock(&h.facts);
    f.stdout_closed = true;
    h.settle(&mut f);
}

/// How a launched agent begins: ACP, a headless CLI's one prompt, or a confined terminal.
enum Begin {
    Acp,
    Prompt(String),
    Terminal,
}

/// Refuses a terminal agent outside the confined terminal (v9.4 behaviour 61).
fn refuse_terminal(def: &AgentDef) -> Result<(), String> {
    if def.adapter.terminal.is_some() {
        return Err(format!(
            "agent `{}` is a terminal agent: it starts only in a confined terminal, by the person (SPEC-0348 behaviour 61)",
            def.id
        ));
    }
    Ok(())
}

fn read_stdout(h: Arc<Hosted>, stdout: impl Read) {
    let mut r = BufReader::new(stdout);
    while let Ok(Some(line)) = read_line(&mut r, LINE_BYTES) {
        let send = {
            let mut f = lock(&h.facts);
            let send = match line {
                // v9 behaviour 55: a headless CLI writes plain lines, each a message.
                Some(l) if h.headless => {
                    let text: String = String::from_utf8_lossy(&l).chars().take(2000).collect();
                    if !text.trim().is_empty() {
                        f.push("message", crate::ai_sessions::clean(&text));
                    }
                    Vec::new()
                }
                Some(l) => h.handle_line(&mut f, &l),
                None => {
                    f.confused = Some(format!(
                        "the agent wrote a line longer than {LINE_BYTES} bytes; it was dropped"
                    ));
                    Vec::new()
                }
            };
            let fatal = f.fatal.is_some();
            let ended = f.prompt_id.is_none() && lock(&h.turns).pending.is_some();
            if ended {
                f.recording = true;
            }
            h.settle(&mut f);
            (send, fatal, ended)
        };
        let (send, fatal, ended) = send;
        h.send(send);
        if ended {
            record_turn(&h);
        }
        if fatal {
            // The protocol cannot go on: end the process (behaviour 10).
            h.kill();
        }
    }
    let mut f = lock(&h.facts);
    f.stdout_closed = true;
    h.settle(&mut f);
}

fn read_stderr(h: Arc<Hosted>, stderr: impl Read) {
    let mut r = BufReader::new(stderr);
    while let Ok(Some(line)) = read_line(&mut r, 64 * 1024) {
        let Some(line) = line else { continue };
        let text: String = String::from_utf8_lossy(&line).chars().take(2000).collect();
        if text.trim().is_empty() {
            continue;
        }
        let mut f = lock(&h.facts);
        f.log.push_back(LogLine {
            time: unix_now(),
            text: crate::ai_sessions::clean(&text),
        });
        while f.log.len() > LOG_LINES {
            f.log.pop_front();
        }
        f.push("stderr", text);
        h.changed.notify_all();
    }
}

fn watch_exit(h: Arc<Hosted>) {
    let mut tick = 0u32;
    loop {
        tick = tick.wrapping_add(1);
        if tick.is_multiple_of(4) {
            h.take_open_requests();
            h.log_connections();
        }
        if tick.is_multiple_of(10) {
            h.end_at_running_time();
        }
        let ended = h.reap();
        match ended {
            Ok(Some(ended)) => {
                h.log_connections();
                // Let the reader take what the agent wrote before it ended.
                let deadline = Instant::now() + Duration::from_secs(1);
                let mut f = lock(&h.facts);
                while !f.stdout_closed && Instant::now() < deadline {
                    f = h
                        .changed
                        .wait_timeout(f, Duration::from_millis(50))
                        .unwrap_or_else(|e| e.into_inner())
                        .0;
                }
                f.exited = true;
                if let Some(why) = &ended.why {
                    f.push("host", format!("the server ended it: {why}"));
                }
                h.unregister();
                // SPEC-0367 v2 behaviour 11: its share goes back to its conductor.
                h.ledger.released(&h.id);
                f.open_request = None;
                f.exit_code = ended.code;
                f.prompt_id = None;
                f.permissions.clear();
                h.settle(&mut f);
                drop(f);
                lock(&h.stdin).take();
                // A turn the process ended in the middle of still has its changes.
                record_turn(&h);
                if let Some(tmp) = &h.tmp {
                    let _ = std::fs::remove_dir_all(tmp);
                }
                return;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => {
                let mut f = lock(&h.facts);
                f.exited = true;
                h.unregister();
                h.ledger.released(&h.id);
                f.fatal
                    .get_or_insert_with(|| "the agent's process cannot be watched".into());
                h.settle(&mut f);
                return;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Host
// ---------------------------------------------------------------------------------------------

/// The answer to a permission request (behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// One of the request's options; never one of kind `allow_always`.
    Option(String),
    /// Cancel the request.
    Cancel,
}

/// The agents hosted for one workspace.
pub struct AgentHost {
    root: PathBuf,
    agents: Mutex<Vec<Arc<Hosted>>>,
    started: Mutex<u64>,
    /// The session history folder its agents are recorded in, once a recording server set it
    /// (`SPEC-0344` v4 behaviour 24).
    history: Mutex<Option<PathBuf>>,
    /// **Use AI features** is off: no agent starts (`SPEC-0357` v5.4 behaviour 2a).
    ai_off: std::sync::atomic::AtomicBool,
    /// The refusal while the organisation's AI is off (`SPEC-0386` v2 behaviour 13a): set once,
    /// never lifted while the process runs, and above the person's own switch.
    organisation_off: Mutex<Option<String>>,
    /// The sums of the budget across agents (`SPEC-0348` v9.6 behaviour 63).
    ledger: Arc<budget::Ledger>,
    /// Who started which of its agents (`SPEC-0349` v4 behaviour 6a).
    conductors: crate::agent_control::Conductors,
    /// The emergency stop's file this host follows (`SPEC-0367` behaviour 2).
    stop_file: Mutex<Option<PathBuf>>,
    /// The test seam of `SPEC-0347` v3.2 behaviour 14a; only in this crate's unit tests.
    #[cfg(test)]
    unconfined: std::sync::atomic::AtomicBool,
    /// A stand-in for the app's Claude Code finder; only in this crate's unit tests.
    #[cfg(test)]
    claude_finder: Mutex<Option<claude_adapter::Finder>>,
    /// Told how far a start is; only in this crate's unit tests.
    #[cfg(all(test, unix))]
    at_stage: Mutex<Option<late_start_tests::AtStage>>,
}

/// An agent's process: inside the sandbox, or in this crate's unit tests on a machine without
/// it, unconfined (`SPEC-0347` v3.2 behaviour 14a).
enum Launched {
    Sandboxed(Box<SandboxedChild>),
    /// In a container of its own that a server made (v10.6 behaviour 38a).
    Outside(outside::Agent),
    #[cfg(test)]
    Unconfined(std::process::Child, ferris_idea_sandbox::Summary),
}

/// How an agent ended.
struct Ended {
    /// Its process's exit code, when it is known.
    code: Option<i32>,
    /// The reason that the server says, for an agent it runs.
    why: Option<String>,
}

type Pipes = (
    Option<Box<dyn Write + Send>>,
    Option<Box<dyn Read + Send>>,
    Option<Box<dyn Read + Send>>,
);

impl Launched {
    /// Its process here; `None` when it runs elsewhere.
    fn child(&mut self) -> Option<&mut std::process::Child> {
        match self {
            Self::Sandboxed(s) => Some(&mut s.child),
            #[cfg(test)]
            Self::Unconfined(c, _) => Some(c),
            Self::Outside(_) => None,
        }
    }

    /// Its input, output and error output, once.
    fn pipes(&mut self) -> Pipes {
        if let Self::Outside(a) = self {
            return (a.input.take(), a.output.take(), None);
        }
        let Some(c) = self.child() else {
            return (None, None, None);
        };
        (
            c.stdin.take().map(|p| Box::new(p) as _),
            c.stdout.take().map(|p| Box::new(p) as _),
            c.stderr.take().map(|p| Box::new(p) as _),
        )
    }

    /// Its process number; 0 when it runs elsewhere.
    fn pid(&mut self) -> u32 {
        self.child().map_or(0, |c| c.id())
    }

    fn kill(&mut self) {
        match self {
            Self::Outside(a) => (a.end)(),
            _ => {
                let _ = self.child().map(std::process::Child::kill);
            }
        }
    }

    fn ended(&mut self) -> std::io::Result<Option<Ended>> {
        if let Self::Outside(a) = self {
            let ended = (a.ended)();
            return Ok(ended.map(|why| Ended {
                code: None,
                why: Some(why),
            }));
        }
        let status = self
            .child()
            .map(std::process::Child::try_wait)
            .transpose()?;
        Ok(status.flatten().map(|s| Ended {
            code: s.code(),
            why: None,
        }))
    }

    /// Its sandbox; `None` when a server keeps it apart.
    fn summary(&self) -> Option<ferris_idea_sandbox::Summary> {
        match self {
            Self::Sandboxed(s) => Some(s.summary()),
            #[cfg(test)]
            Self::Unconfined(_, s) => Some(s.clone()),
            Self::Outside(_) => None,
        }
    }
}

/// The network part of the start's output entry (`SPEC-0348` behaviour 41): the hosts or `none`,
/// `listens on loopback` when the agent may (v5.1 behaviour 42), and the warning that it may read
/// the login keychain (v5.4 behaviour 42).
fn network_words(summary: &ferris_idea_sandbox::Summary) -> String {
    let mut words = if summary.hosts.is_empty() {
        "none".to_owned()
    } else {
        summary.hosts.join(", ")
    };
    if summary.listen_loopback {
        words.push_str("; listens on loopback");
    }
    if summary.keychain {
        words.push_str("; may read your login keychain");
    }
    if let Some(socket) = &summary.unix_socket {
        words.push_str(&format!("; its own Unix socket {}", socket.display()));
    }
    if summary.connect_socket {
        // SPEC-0347 behaviour 12d: whether only, never the path.
        words.push_str("; may connect to the host's one socket");
    }
    words
}

/// Starts `plan` without the sandbox: the test seam of `SPEC-0347` v3.2 behaviour 14a, compiled
/// into this crate's unit tests only.
#[cfg(test)]
fn unconfined_for_tests(plan: &SpawnPlan, tmp: &Path) -> std::io::Result<Launched> {
    let mut cmd = std::process::Command::new(&plan.program);
    cmd.args(&plan.args)
        .current_dir(&plan.cwd)
        .env_clear()
        .envs(
            plan.env
                .iter()
                .filter(|(k, _)| k != "TMPDIR")
                .map(|(k, v)| (k, v)),
        )
        .envs(plan.vault_env.iter())
        .env("TMPDIR", tmp)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    if ending::in_own_group() {
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    }
    let summary = ferris_idea_sandbox::Summary {
        mechanism: ferris_idea_sandbox::Mechanism::Unsupported,
        read: plan.sandbox.read.clone(),
        write: plan.sandbox.write.clone(),
        hosts: plan.sandbox.hosts.clone(),
        proxy_port: None,
        listen_loopback: plan.sandbox.listen_loopback,
        keychain: plan.sandbox.keychain,
        unix_socket: plan.sandbox.unix_socket.clone(),
        connect_socket: plan.sandbox.connect_socket.is_some(),
        decisions: Vec::new(),
        layers: None,
    };
    Ok(Launched::Unconfined(cmd.spawn()?, summary))
}

#[cfg(not(test))]
fn unconfined_for_tests(_: &SpawnPlan, _: &Path) -> std::io::Result<Launched> {
    Err(std::io::Error::other(
        "agents never run without the sandbox",
    ))
}

impl std::fmt::Debug for AgentHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentHost")
            .field("root", &self.root)
            .field("agents", &lock(&self.agents).len())
            .finish()
    }
}

impl AgentHost {
    /// A host for the workspace `root` with no agents.
    pub fn new(root: &Path) -> Self {
        AgentHost {
            root: canon(root),
            agents: Mutex::new(Vec::new()),
            started: Mutex::new(0),
            history: Mutex::new(None),
            ai_off: std::sync::atomic::AtomicBool::new(false),
            organisation_off: Mutex::new(None),
            ledger: Arc::new(budget::Ledger::new(canon(root))),
            conductors: crate::agent_control::Conductors::new(),
            stop_file: Mutex::new(None),
            #[cfg(test)]
            unconfined: std::sync::atomic::AtomicBool::new(false),
            #[cfg(test)]
            claude_finder: Mutex::new(None),
            #[cfg(all(test, unix))]
            at_stage: Mutex::new(None),
        }
    }

    /// Test seam: this host gives Claude ACP adapters the program `finder` answers.
    #[cfg(test)]
    pub(crate) fn find_claude_with(&self, finder: claude_adapter::Finder) {
        *lock(&self.claude_finder) = Some(finder);
    }

    /// The finder of Claude Code for Claude ACP adapters (`SPEC-0368` behaviour 37).
    fn claude_finder(&self) -> Option<claude_adapter::Finder> {
        #[cfg(test)]
        if let Some(f) = *lock(&self.claude_finder) {
            return Some(f);
        }
        claude_adapter::finder()
    }

    /// Test seam (`SPEC-0347` v3.2 behaviour 14a): where this machine cannot apply the sandbox,
    /// this host starts agents unconfined, so the logic around them is tested everywhere.
    /// Where the sandbox can be applied it is used as always.
    #[cfg(test)]
    pub(crate) fn unconfined_where_no_sandbox(&self) {
        self.unconfined
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(test)]
    fn unconfined_in_tests(&self) -> bool {
        self.unconfined.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(not(test))]
    fn unconfined_in_tests(&self) -> bool {
        false
    }

    /// Test seam: tells the test how far a start is, and goes on when the test lets it.
    #[cfg(all(test, unix))]
    fn reached(&self, stage: late_start_tests::Stage) {
        let told = lock(&self.at_stage).clone();
        if let Some(told) = told {
            told(stage);
        }
    }

    fn find(&self, id: &str) -> Result<Arc<Hosted>, String> {
        lock(&self.agents)
            .iter()
            .find(|h| h.id == id)
            .cloned()
            .ok_or_else(|| format!("there is no hosted agent `{id}`"))
    }

    /// Records the agents started from now on in the session history folder `dir`
    /// (`SPEC-0344` v4 behaviour 24): set by the servers that record sessions.
    pub fn record_sessions(&self, dir: PathBuf) {
        *lock(&self.history) = Some(dir);
    }

    /// Names what started agent `id` in its record of the session history, e.g. a scheduled run
    /// (`SPEC-0344` v4 behaviour 27); nothing once the record has started.
    pub fn label_session(&self, id: &str, words: &str) {
        if let Ok(h) = self.find(id)
            && let Some(r) = lock(&h.history).as_mut()
        {
            r.label(words);
        }
    }

    /// Follows **Use AI features** (`SPEC-0357` v5.4 behaviour 2a): while it is off no agent
    /// starts; switching it off tells every running agent's transcript and stops it as Stop
    /// does, in the background. Answers the ids of the agents being stopped.
    pub fn set_ai_features(self: &Arc<Self>, on: bool) -> Vec<String> {
        use std::sync::atomic::Ordering;
        let was_off = self.ai_off.swap(!on, Ordering::SeqCst);
        if on || was_off {
            return Vec::new();
        }
        let running: Vec<Arc<Hosted>> = lock(&self.agents)
            .iter()
            .filter(|h| !lock(&h.facts).exited)
            .cloned()
            .collect();
        let mut ids = Vec::new();
        for h in running {
            {
                let mut f = lock(&h.facts);
                f.push("host", AI_OFF_STOPPED);
                h.settle(&mut f);
            }
            let id = h.id.clone();
            let host = Arc::clone(self);
            let stop = id.clone();
            std::thread::spawn(move || {
                let _ = host.stop(&stop);
            });
            ids.push(id);
        }
        ids
    }

    /// Follows the emergency stop in `stop_file` (`SPEC-0367` behaviour 2): while it is set, no
    /// agent starts or takes a prompt, and a watcher stops every running agent within
    /// [`STOP_POLL`], also one started before. The first file given stays; the watcher ends with
    /// the host.
    pub fn watch_stop(self: &Arc<Self>, stop_file: PathBuf) {
        {
            let mut f = lock(&self.stop_file);
            if f.is_some() {
                return;
            }
            *f = Some(stop_file.clone());
        }
        let host = Arc::downgrade(self);
        let _ = std::thread::Builder::new()
            .name("agent-stop".into())
            .spawn(move || {
                while let Some(h) = host.upgrade() {
                    if crate::agent_stop::refusal(&stop_file).is_some() {
                        h.stop_every_agent(EMERGENCY_STOPPED);
                    }
                    drop(h);
                    std::thread::sleep(STOP_POLL);
                }
            });
    }

    /// Why nothing starts or takes a prompt now: the emergency stop is set (`SPEC-0367`).
    fn stop_refusal(&self) -> Option<String> {
        lock(&self.stop_file)
            .as_deref()
            .and_then(crate::agent_stop::refusal)
    }

    /// Tells every running agent not stopping yet why, and stops it in the background.
    fn stop_every_agent(self: &Arc<Self>, why: &str) -> Vec<String> {
        let running: Vec<Arc<Hosted>> = lock(&self.agents)
            .iter()
            .filter(|h| {
                let f = lock(&h.facts);
                !f.exited && !f.stopping
            })
            .cloned()
            .collect();
        let mut ids = Vec::new();
        for h in running {
            {
                let mut f = lock(&h.facts);
                f.push("host", why);
                f.stopping = true;
                h.settle(&mut f);
            }
            let host = Arc::clone(self);
            let stop = h.id.clone();
            std::thread::spawn(move || {
                let _ = host.stop(&stop);
            });
            ids.push(h.id.clone());
        }
        ids
    }

    /// Switches AI off for this host on behalf of organisation `org` (`SPEC-0386` v2 behaviour
    /// 13a): no agent starts again while the process runs, whatever **Use AI features** says, and
    /// running agents are stopped. Answers the ids of the agents being stopped.
    pub fn switch_off_for_organisation(self: &Arc<Self>, org: &str) -> Vec<String> {
        let line = format!("ai_off: AI is switched off for organisation {org}");
        *lock(&self.organisation_off) = Some(line.clone());
        self.stop_every_agent(&line)
    }

    /// The refusal while the organisation's AI is off, if it is.
    pub fn organisation_ai_off(&self) -> Option<String> {
        lock(&self.organisation_off).clone()
    }

    /// Whether **Use AI features** is off for this host.
    pub fn ai_off(&self) -> bool {
        self.ai_off.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Agents whose process still runs.
    pub fn running(&self) -> usize {
        lock(&self.agents)
            .iter()
            .filter(|h| !lock(&h.facts).exited)
            .count()
    }

    /// Refuses a start of `def` by MCP caller `caller` beyond the budget across agents, its own
    /// or the total, or of an agent that does not report its use while one is set; logged
    /// (`SPEC-0348` v9.6 behaviours 63–64). Checked before the start, under the conductors' lock.
    pub fn check_start_budget(&self, def: &AgentDef, caller: &str) -> Result<(), String> {
        let reports = adapter::Effective::of(def).allows(adapter::Feature::Usage);
        self.ledger.refuse_start(&def.id, Some(caller), reports)
    }

    /// Who started which of its agents (`SPEC-0349` behaviours 3 to 6c).
    pub fn conductors(&self) -> &crate::agent_control::Conductors {
        &self.conductors
    }

    /// Starts `def` for a caller of the agent tools whose start
    /// [`Conductors::check_start`](crate::agent_control::Conductors::check_start) allowed:
    /// [`Self::start`], or [`Self::start_headless`] with `prompt`. The agent has its conductor
    /// before anybody sees it (`SPEC-0349` v4 behaviour 6a).
    pub fn start_for(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        prompt: Option<&str>,
        origin: crate::agent_control::Origin,
    ) -> Result<String, String> {
        let caller = origin.conductor.clone();
        let starter = Starter::Caller(origin);
        let id = match prompt {
            Some(p) => self.start_headless_by(def, plan, max_agents, p, starter)?,
            None => self.start_by(def, plan, max_agents, starter)?,
        };
        self.conducted_by(&id, &caller);
        Ok(id)
    }

    /// Records that MCP caller `caller` started hosted agent `id`: its use counts toward that
    /// caller's budget from now on (`SPEC-0348` v9.6 behaviour 63).
    pub fn conducted_by(&self, id: &str, caller: &str) {
        self.ledger.conducted(id, caller);
    }

    /// The budget across agents, the total and each caller's sum (`SPEC-0348` v9.6 behaviour 65).
    pub fn budget_view(&self) -> Value {
        self.ledger.view()
    }

    /// Starts `plan` as agent `def` (behaviour 4): refused when `max_agents` run already or the
    /// plan's workspace is not this host's. Answers the hosted agent's id; the protocol goes on
    /// in the background. For the person in the window and the person's schedule; a tool call
    /// uses [`Self::start_for`].
    pub fn start(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
    ) -> Result<String, String> {
        self.start_by(def, plan, max_agents, Starter::Person)
    }

    fn start_by(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        starter: Starter,
    ) -> Result<String, String> {
        if def.adapter.headless.is_some() {
            return Err(format!(
                "agent `{}` is a headless CLI: it starts only with its prompt (SPEC-0348 behaviour 55)",
                def.id
            ));
        }
        refuse_terminal(def)?;
        self.launch(def, plan, max_agents, None, Begin::Acp, starter)
    }

    /// Starts the terminal agent `def` in a confined terminal of `size` (v9.4 behaviours 60–61):
    /// `script` makes a new pseudo-terminal pair inside its sandbox and runs the program on it.
    /// Refused for an agent that is no terminal agent and for a plan that carries Ferris IDEA's
    /// tools or vault values. Answers the hosted id. Only the person starts it (SPEC-0357
    /// behaviour 35): no tool call reaches this.
    pub fn start_terminal(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        size: terminal::Size,
    ) -> Result<String, String> {
        if def.adapter.terminal.is_none() {
            return Err(format!("agent `{}` is no terminal agent", def.id));
        }
        if !plan.mcp_servers.is_empty() || !plan.vault_env.is_empty() {
            return Err(format!(
                "agent `{}` is a terminal agent: it gets neither Ferris IDEA's tools nor values from the vault (SPEC-0348 behaviour 60)",
                def.id
            ));
        }
        let size = terminal::Size::checked(size.cols, size.rows)?;
        let mut plan = plan;
        plan.shared_config = None;
        let (program, args) = terminal::command(&plan.program.to_string_lossy(), &plan.args, size);
        plan.program = program;
        plan.args = args;
        self.launch(
            def,
            plan,
            max_agents,
            None,
            Begin::Terminal,
            Starter::Person,
        )
    }

    /// Writes the person's keystrokes to the confined terminal of `id` (v9.4 behaviour 61), at
    /// most [`terminal::WRITE_MAX`] bytes.
    pub fn terminal_write(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() > terminal::WRITE_MAX {
            return Err(format!(
                "at most {} bytes are written to a terminal at once",
                terminal::WRITE_MAX
            ));
        }
        let h = self.find(id)?;
        if !h.terminal {
            return Err(format!("agent `{id}` has no confined terminal"));
        }
        if lock(&h.facts).exited {
            return Err(format!("the terminal of agent `{id}` has ended"));
        }
        let mut stdin = lock(&h.stdin);
        let Some(input) = stdin.as_mut() else {
            return Err(format!("the terminal of agent `{id}` has ended"));
        };
        input
            .write_all(bytes)
            .and_then(|()| input.flush())
            .map_err(|e| format!("writing to the terminal of agent `{id}` failed: {e}"))
    }

    /// What the confined terminal of `id` showed from position `since` on, and the position after
    /// it (v9.4 behaviour 61).
    pub fn terminal_read(&self, id: &str, since: u64) -> Result<(Vec<u8>, u64), String> {
        let h = self.find(id)?;
        if !h.terminal {
            return Err(format!("agent `{id}` has no confined terminal"));
        }
        Ok(lock(&h.facts).screen.since(since))
    }

    /// Starts the headless CLI `def` with its one `prompt` on its standard input (v9 behaviour
    /// 55): refused for an agent that is no headless CLI and for a plan that carries Ferris IDEA's
    /// tools or vault values. Answers the hosted id.
    pub fn start_headless(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        prompt: &str,
    ) -> Result<String, String> {
        self.start_headless_by(def, plan, max_agents, prompt, Starter::Person)
    }

    fn start_headless_by(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        prompt: &str,
        starter: Starter,
    ) -> Result<String, String> {
        if def.adapter.headless.is_none() {
            return Err(format!("agent `{}` is no headless CLI", def.id));
        }
        if !plan.mcp_servers.is_empty() || !plan.vault_env.is_empty() {
            return Err(format!(
                "agent `{}` is a headless CLI: it gets neither Ferris IDEA's tools nor values from the vault (SPEC-0348 behaviour 55)",
                def.id
            ));
        }
        // v9.2 behaviour 58: the same rule as for every prompt, before any process runs.
        check_prompt(prompt)?;
        let mut plan = plan;
        plan.shared_config = None;
        self.launch(
            def,
            plan,
            max_agents,
            None,
            Begin::Prompt(prompt.to_owned()),
            starter,
        )
    }

    /// Starts `plan` as agent `def` again under the hosted id `id` and loads its saved `session`
    /// through `session/load` instead of opening a new one (v5.8 behaviour 46): refused when an
    /// agent of that id still runs or the id is not of `def`; an ended agent of that id is
    /// replaced. Answers the id; the protocol goes on in the background.
    pub fn resume(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        id: &str,
        session: &str,
    ) -> Result<String, String> {
        let number = id
            .strip_prefix(def.id.as_str())
            .and_then(|r| r.strip_prefix('-'))
            .and_then(|n| n.parse::<u64>().ok());
        if number.is_none() {
            return Err(format!("`{id}` is no hosted id of agent `{}`", def.id));
        }
        // Only an ACP agent has a session to load (v9 behaviour 55, v9.4 behaviour 61).
        if def.adapter.confined().is_some() {
            return Err(format!(
                "agent `{}` has no session to load: only an ACP agent is resumed",
                def.id
            ));
        }
        if let Ok(h) = self.find(id)
            && !lock(&h.facts).exited
        {
            return Err(format!("agent `{id}` still runs"));
        }
        self.launch(
            def,
            plan,
            max_agents,
            Some((id.to_owned(), session.to_owned())),
            Begin::Acp,
            Starter::Kept,
        )
    }

    /// The saved session of a hosted agent, when it advertised `loadSession` and its session is
    /// open or being loaded (v5.8 behaviour 46).
    pub fn resumable(&self, id: &str) -> Option<String> {
        let h = self.find(id).ok()?;
        let f = lock(&h.facts);
        if !f.load_session || !h.adapter.allows(adapter::Feature::LoadSession) {
            return None;
        }
        f.session.clone().or_else(|| h.resumes.clone())
    }

    /// The saved session a hosted agent was started to load, if it is a resume (v5.8 behaviour
    /// 46).
    pub fn loaded_from(&self, id: &str) -> Option<String> {
        self.find(id).ok()?.resumes.clone()
    }

    /// Numbers the next hosted ids after `n` at least (`SPEC-0341` v4 behaviour 28).
    pub fn continue_ids_after(&self, n: u64) {
        let mut s = lock(&self.started);
        *s = (*s).max(n);
    }

    /// Whether nothing switched the agents off.
    fn switched_on(&self) -> Result<(), String> {
        if let Some(why) = self.organisation_ai_off() {
            return Err(why);
        }
        if self.ai_off() {
            return Err(AI_OFF.into());
        }
        self.stop_refusal().map_or(Ok(()), Err)
    }

    fn has_place(&self, max_agents: u32) -> Result<(), String> {
        if self.running() >= max_agents as usize {
            return Err(format!(
                "{max_agents} agent(s) run already, the most the configuration allows (max_agents); stop one first"
            ));
        }
        Ok(())
    }

    fn launch(
        &self,
        def: &AgentDef,
        plan: SpawnPlan,
        max_agents: u32,
        resume: Option<(String, String)>,
        begin: Begin,
        starter: Starter,
    ) -> Result<String, String> {
        self.switched_on()?;
        let mut starting = starting::Starting::begin(&self.root)?;
        // SPEC-0349 v2.2 behaviour 3a: a server inside a hosted agent starts no agent.
        if let Some(why) = nested::start_refusal() {
            return Err(why);
        }
        if plan.cwd != self.root {
            return Err("an agent runs in its workspace only".into());
        }
        self.has_place(max_agents)?;
        vault_env::refuse_without_values(def, &plan.vault_env)?;
        if resume.is_some() {
            adapter::Effective::of(def).require(&def.id, adapter::Feature::LoadSession)?;
        }
        // v8.1 behaviour 54: a resume keeps the limits and the use of the process it replaces.
        let mut limits = adapter::Effective::of(def);
        let before = resume
            .as_ref()
            .and_then(|(id, _)| self.find(id).ok())
            .map(|b| {
                limits = limits.clone().meet(&b.adapter);
                let f = lock(&b.facts);
                (f.spent_micros, f.blocked.clone())
            });
        let carried = resume
            .is_some()
            .then(|| adapter::carried(limits.budget_micros, before));
        // v9.6 behaviour 64: the budget across agents, for the person's start (a caller's is
        // checked by `check_start_budget` first).
        self.ledger
            .refuse_start(&def.id, None, limits.allows(adapter::Feature::Usage))?;
        let mut plan = plan;
        if !limits.allows(adapter::Feature::IdeTools) {
            plan.mcp_servers.clear();
        }
        claude_adapter::prepare(&def.id, &mut plan, self.claude_finder())?;
        claude_adapter::check_plan_agent(&def.id, &plan)?;
        let ready = sandbox_ready();
        // Only this crate's unit tests, on a machine without the sandbox, start the agent
        // unconfined (`SPEC-0347` v3.2 behaviour 14a); the product never does.
        let unconfined = ready.is_err() && self.unconfined_in_tests();
        if !unconfined {
            ready.map_err(|why| {
                format!(
                    "agent `{}` is not started: its sandbox cannot be applied here ({why}); agents never run without it (SPEC-0347)",
                    def.id
                )
            })?;
        }
        // A resume keeps its id and takes no new number (v5.8 behaviour 46).
        let next = || {
            let mut s = lock(&self.started);
            *s += 1;
            *s
        };
        let mut n = match resume.as_ref().and_then(|(id, _)| id_number(id)) {
            Some(n) => n,
            None => next(),
        };
        let place = self
            .place(&def.id, &plan.work_in, resume.as_ref(), &mut n, next)
            .map_err(|why| format!("agent `{}` is not started: {why}", def.id))?;
        let discard = || {
            if let Some(made) = &place.fresh {
                let _ = crate::agent_worktree::discard_fresh(&self.root, made);
            }
        };
        let tmp = private_tmp(&def.id, n).map_err(|e| {
            discard();
            format!(
                "agent `{}` is not started: its temporary folder: {e}",
                def.id
            )
        })?;
        let refused = |why: String| {
            let _ = std::fs::remove_dir_all(&tmp);
            discard();
            why
        };
        // v5.3 behaviour 44: `open` and `xdg-open` first on its PATH, and `BROWSER`, hand a
        // web address to the host instead of launching anything.
        let channel = crate::agent_open_url::prepare(&tmp).map_err(|e| {
            refused(format!(
                "agent `{}` is not started: its stand-ins for opening addresses: {e}",
                def.id
            ))
        })?;
        let path = plan
            .env
            .iter()
            .find(|(k, _)| k == "PATH")
            .map(|(_, v)| v.clone());
        plan.env.retain(|(k, _)| k != "PATH" && k != "BROWSER");
        plan.env.push((
            "PATH".into(),
            crate::agent_open_url::agent_path(&channel, path.as_deref()),
        ));
        plan.env.push((
            "BROWSER".into(),
            channel.bin.join("xdg-open").into_os_string(),
        ));
        // SPEC-0365 v3 behaviours 17–20: its runtime folder and its own test database.
        let session = session_env::prepare(&tmp, &self.root)
            .map_err(|e| refused(format!("agent `{}` is not started: {e}", def.id)))?;
        plan.env.retain(|(k, _)| session_env::passes(k));
        plan.env.extend(session.env());
        let mut policy = plan.sandbox.clone();
        if let Some(top) = &place.top {
            // v6 behaviour 47: the agent writes its place in its worktree instead of the
            // workspace, and reads the repository's Git folder; it writes nothing of it.
            if policy.write.first() == Some(&plan.cwd) {
                policy.write.remove(0);
            }
            policy.write.insert(0, place.cwd.clone());
            let common = crate::agent_worktree::common_dir(&self.root).map_err(|e| {
                refused(format!(
                    "agent `{}` is not started: the repository's Git folder: {e}",
                    def.id
                ))
            })?;
            policy.read.push(common);
            // v7 behaviour 48: its Git writes objects, the index and `HEAD` only into a Git
            // folder of its own in the worktree; the repository's stays read only.
            let name = place.name.as_deref().unwrap_or_default();
            let own = crate::agent_worktree::prepare_own_git(&self.root, name).map_err(|e| {
                refused(format!(
                    "agent `{}` is not started: its own Git folder: {e}",
                    def.id
                ))
            })?;
            if place.cwd != *top {
                policy.write.push(own.dir.clone());
            }
            plan.env
                .retain(|(k, _)| !crate::agent_worktree::OwnGit::replaces(k));
            plan.env.extend(own.env());
            for server in &mut plan.mcp_servers {
                if let Some(args) = server["args"].as_array_mut() {
                    for a in args.iter_mut().filter(|a| **a == json!(plan.cwd)) {
                        *a = json!(place.cwd);
                    }
                }
            }
        }
        policy.write.push(tmp.clone());
        plan.sandbox = policy.clone();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let valid = policy.validate(home.as_deref()).map_err(|problems| {
            refused(format!(
                "agent `{}` is not started: its sandbox policy has problems: {}",
                def.id,
                problems
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ))
        })?;
        plan.cwd = place.cwd.clone();
        let mut cmd = SandboxCommand::new(valid, &plan.program)
            .args(&plan.args)
            .current_dir(&plan.cwd)
            .own_group(ending::in_own_group())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in plan.env.iter().filter(|(k, _)| k != "TMPDIR") {
            cmd = cmd.env(k, v);
        }
        // The values from the vault go into this one process only (v5.9 behaviour 43).
        for (k, v) in plan.vault_env.iter() {
            cmd = cmd.env(k, v);
        }
        let cmd = cmd.env("TMPDIR", &tmp);
        #[cfg(all(test, unix))]
        self.reached(late_start_tests::Stage::NoProcess);
        starting
            .process()
            .and_then(|()| self.switched_on())
            .map_err(&refused)?;
        let launched = if unconfined {
            unconfined_for_tests(&plan, &tmp).map_err(SandboxError::Io)
        } else {
            cmd.spawn().map(|c| Launched::Sandboxed(Box::new(c)))
        };
        let mut launched = launched.map_err(|e| {
            refused(match e {
                SandboxError::Refused(m) => format!(
                    "agent `{}` is not started: the sandbox refused it: {m}",
                    def.id
                ),
                SandboxError::Io(e) => {
                    format!("starting `{}` failed: {e}", plan.program.display())
                }
            })
        })?;
        let (id, resumes) = match resume {
            Some((id, session)) => (id, Some(session)),
            None => (format!("{}-{n}", def.id), None),
        };
        let summary = launched.summary();
        let mut words = vec![
            format!(
                "started `{}` in {} inside the sandbox ({}; writes only {}; network: {}) (environment: {})",
                plan.program.display(),
                plan.cwd.display(),
                summary
                    .as_ref()
                    .and_then(|s| serde_json::to_value(s.mechanism).ok())
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                summary
                    .iter()
                    .flat_map(|s| &s.write)
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                summary.as_ref().map(network_words).unwrap_or_default(),
                plan.env_names().join(", ")
            ),
            place.words(),
        ];
        if !plan.vault_env.is_empty() {
            words.push(format!(
                "values from the vault, allowed by the person for this start: {}",
                plan.vault_env.names().join(", ")
            ));
        }
        #[cfg(all(test, unix))]
        self.reached(late_start_tests::Stage::Unlisted);
        // Its servers know from the list that they run inside a hosted agent (behaviour 3a).
        nested::register(launched.pid());
        let entering = Entering {
            id,
            agent: def.id.clone(),
            launched,
            place,
            tmp: Some(tmp),
            session: Some(session),
            known_as: None,
            open_requests: Some(channel.requests),
            mcp_servers: plan.mcp_servers,
            shared_config: plan.shared_config,
            listen_loopback: plan.sandbox.listen_loopback,
            resumes,
            limits,
            carried,
            words,
        };
        self.enter(entering, begin, starter, &starting)
    }

    /// Lists an agent that was started, says how, and begins to speak with it; ends it instead when
    /// its window or the program went meanwhile, or the agents were switched off.
    fn enter(
        &self,
        e: Entering,
        begin: Begin,
        starter: Starter,
        starting: &starting::Starting,
    ) -> Result<String, String> {
        let mut launched = e.launched;
        let (stdin, stdout, stderr) = launched.pipes();
        let carried = e.carried;
        let h = Arc::new(Hosted {
            id: e.id.clone(),
            agent: e.agent,
            root: self.root.clone(),
            cwd: e.place.cwd,
            worktree: e.place.name,
            started_at: unix_now(),
            pid: launched.pid(),
            child: Mutex::new(launched),
            ending: ending::Ending::default(),
            tmp: e.tmp,
            session: Mutex::new(e.session),
            stdin: Mutex::new(stdin),
            known_as: e.known_as,
            facts: Mutex::new(Facts::default()),
            changed: Condvar::new(),
            turns: Mutex::new(TurnLog::default()),
            mcp_servers: e.mcp_servers,
            shared_config: e.shared_config,
            open_requests: e.open_requests,
            listen_loopback: e.listen_loopback,
            resumes: e.resumes,
            history: Mutex::new(
                lock(&self.history)
                    .clone()
                    .map(|dir| history::HostedHistory::new(dir, self.root.clone(), &e.id)),
            ),
            adapter: e.limits,
            headless: matches!(begin, Begin::Prompt(_)),
            terminal: matches!(begin, Begin::Terminal),
            ledger: self.ledger.clone(),
        });
        let init = {
            let mut f = lock(&h.facts);
            let id = f.id();
            f.headless = h.headless;
            f.terminal = h.terminal;
            if !h.headless && !h.terminal {
                f.init_id = Some(id);
            }
            for line in e.words {
                f.push_start(line);
            }
            if let Some((spent, blocked)) = carried {
                if let Some(budget) = h.adapter.budget_micros {
                    f.push_start(
                        format!("kept from before the resume: {spent} of {budget} millionths of a US dollar spent"),
                    );
                }
                if let Some(why) = &blocked {
                    f.push("host", format!("further prompts are refused: {why}"));
                }
                f.spent_micros = spent;
                f.blocked = blocked;
            }
            if let Some(c) = &h.shared_config {
                f.push_start(c.summary.clone());
            }
            h.settle(&mut f);
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "initialize",
                "params": {
                    "protocolVersion": PROTOCOL_VERSION,
                    "clientCapabilities": {
                        "fs": {"readTextFile": false, "writeTextFile": false},
                        "terminal": false,
                    },
                    "clientInfo": {"name": "ferris-idea", "version": env!("CARGO_PKG_VERSION")},
                },
            })
        };
        if let Some(out) = stdout {
            let h2 = h.clone();
            if h.terminal {
                std::thread::spawn(move || read_terminal(h2, out));
            } else {
                std::thread::spawn(move || read_stdout(h2, out));
            }
        }
        if let Some(err) = stderr {
            let h2 = h.clone();
            std::thread::spawn(move || read_stderr(h2, err));
        }
        {
            let h2 = h.clone();
            std::thread::spawn(move || watch_exit(h2));
        }
        let id = h.id.clone();
        self.conductors.record(&id, starter);
        {
            let mut agents = lock(&self.agents);
            // A resumed agent replaces the ended one of its id (v5.8 behaviour 46).
            agents.retain(|a| a.id != id);
            agents.push(h.clone());
            // Keep the newest finished agents only.
            let finished: Vec<String> = agents
                .iter()
                .filter(|a| lock(&a.facts).exited)
                .map(|a| a.id.clone())
                .collect();
            if finished.len() > FINISHED_KEPT {
                let drop_ids = &finished[..finished.len() - FINISHED_KEPT];
                agents.retain(|a| !drop_ids.contains(&a.id));
                drop_ids.iter().for_each(|id| self.conductors.forget(id));
            }
        }
        // Who ended the agents before it was listed did not see it (SPEC-0393 AK-2, AK-4).
        if let Err(why) = starting.go_on().and_then(|()| self.switched_on()) {
            h.end_because(&why, ending::Grace::NONE);
            return Err(why);
        }
        match begin {
            // v9 behaviour 55: the prompt on its standard input, which is then closed.
            Begin::Prompt(text) => {
                if let Some(mut stdin) = lock(&h.stdin).take() {
                    std::thread::spawn(move || {
                        let _ = stdin.write_all(text.as_bytes());
                        let _ = stdin.write_all(b"\n");
                    });
                }
            }
            // v9.4 behaviour 61: the person types; no ACP.
            Begin::Terminal => {}
            Begin::Acp => h.send(vec![init]),
        }
        Ok(id)
    }

    /// Where agent `def` works (v6 behaviour 47): the workspace, the agent worktree a resume
    /// names, or a new one named after the hosted id, whose number `n` moves on past names taken
    /// by earlier agents' worktrees or branches.
    fn place(
        &self,
        def: &str,
        work_in: &WorkIn,
        resume: Option<&(String, String)>,
        n: &mut u64,
        next: impl Fn() -> u64,
    ) -> Result<Place, String> {
        use crate::agent_worktree as wt;
        let workspace = |note: Option<String>| Place {
            cwd: self.root.clone(),
            name: None,
            top: None,
            fresh: None,
            note,
        };
        let existing = |name: &str| -> Result<Place, String> {
            let w = wt::find(&self.root, name)?;
            Ok(Place {
                cwd: canon(Path::new(w.workspace.as_deref().unwrap_or(&w.path))),
                name: Some(name.to_owned()),
                top: Some(canon(Path::new(&w.path))),
                fresh: None,
                note: None,
            })
        };
        match (work_in, resume) {
            (WorkIn::Workspace, _) => Ok(workspace(None)),
            (WorkIn::Worktree(name), _) => existing(name),
            (WorkIn::OwnWorktree, _) if !wt::in_repository(&self.root) => Ok(workspace(Some(
                "the workspace is not in a Git repository, so it has no agent worktree".into(),
            ))),
            (WorkIn::OwnWorktree, Some((id, _))) => {
                existing(&worktree_name(id).ok_or("its id makes no worktree name")?)
            }
            (WorkIn::OwnWorktree, None) => {
                let mut tries = 0;
                loop {
                    tries += 1;
                    let name = worktree_name(&format!("{def}-{n}"))
                        .ok_or("its id makes no worktree name")?;
                    let made = if wt::taken(&self.root, &name)? {
                        Err(String::new())
                    } else {
                        wt::create(&self.root, &name, None)
                    };
                    match made {
                        Ok(made) => {
                            return Ok(Place {
                                cwd: canon(Path::new(&made.workspace)),
                                name: Some(name),
                                top: Some(canon(Path::new(&made.path))),
                                fresh: Some(made),
                                note: None,
                            });
                        }
                        // Taken meanwhile by another host of this workspace: the next number.
                        Err(e)
                            if (e.is_empty() || e.contains("exists already")) && tries < 1000 =>
                        {
                            *n = next();
                        }
                        Err(e) if e.is_empty() => {
                            return Err("no free worktree name was found".into());
                        }
                        Err(e) => {
                            return Err(format!(
                                "its agent worktree cannot be made ({e}){WITHOUT_WORKTREE}"
                            ));
                        }
                    }
                }
            }
        }
    }

    /// The use each hosted agent reported against its budget, oldest first (v8 behaviour 53).
    pub fn spent(&self) -> Vec<Spent> {
        lock(&self.agents)
            .iter()
            .map(|h| {
                let f = lock(&h.facts);
                Spent {
                    id: h.id.clone(),
                    agent: h.agent.clone(),
                    spent_micros: f.spent_micros,
                    blocked: f.blocked.clone(),
                }
            })
            .collect()
    }

    /// What hosted agent `id`'s turns reported in US dollars, in millionths, as the budget across
    /// agents counts it (`SPEC-0375` v2 behaviour 13).
    pub fn counted(&self, id: &str) -> Result<u64, String> {
        let h = self.find(id)?;
        let f = lock(&h.facts);
        Ok(f.counted_micros)
    }

    /// The runtime environment of every running hosted agent, or of `id` only (`SPEC-0365` v3
    /// behaviour 22).
    pub fn session_envs(&self, id: Option<&str>) -> Result<Vec<SessionView>, String> {
        let agents: Vec<Arc<Hosted>> = match id {
            Some(id) => vec![self.find(id)?],
            None => lock(&self.agents).clone(),
        };
        let mut out = Vec::new();
        for h in agents {
            if lock(&h.facts).exited {
                if id.is_some() {
                    return Err(format!(
                        "agent `{}` has ended; its test database is gone",
                        h.id
                    ));
                }
                continue;
            }
            out.extend(h.session_view());
        }
        Ok(out)
    }

    /// Puts the test database of running agent `id` back to its seed (`SPEC-0365` v3 behaviour
    /// 22).
    pub fn reset_test_database(&self, id: &str) -> Result<SessionView, String> {
        let h = self.find(id)?;
        if lock(&h.facts).exited {
            return Err(format!("agent `{id}` has ended; its test database is gone"));
        }
        {
            let mut held = lock(&h.session);
            let env = held.as_ref().ok_or_else(|| no_database(id))?;
            *held = Some(
                session_env::reset(env, &self.root)
                    .map_err(|e| format!("the test database of `{id}` is not reset: {e}"))?,
            );
        }
        h.session_view().ok_or_else(|| no_database(id))
    }

    /// Every hosted agent, oldest first.
    pub fn list(&self) -> Vec<AgentSnapshot> {
        let agents: Vec<Arc<Hosted>> = lock(&self.agents).clone();
        agents.iter().map(|h| h.snapshot(&lock(&h.facts))).collect()
    }

    /// One hosted agent.
    pub fn snapshot(&self, id: &str) -> Result<AgentSnapshot, String> {
        let h = self.find(id)?;
        let f = lock(&h.facts);
        Ok(h.snapshot(&f))
    }

    /// Waits up to `timeout` until `until` holds for the agent; answers it as it is then.
    pub fn wait(
        &self,
        id: &str,
        timeout: Duration,
        until: impl Fn(&AgentSnapshot) -> bool,
    ) -> Result<AgentSnapshot, String> {
        let h = self.find(id)?;
        let deadline = Instant::now() + timeout;
        let mut f = lock(&h.facts);
        loop {
            let s = h.snapshot(&f);
            let now = Instant::now();
            if until(&s) || now >= deadline {
                return Ok(s);
            }
            f = h
                .changed
                .wait_timeout(f, deadline - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    /// Sends a prompt (behaviour 6): only while the agent waits for input or is idle.
    pub fn prompt(&self, id: &str, text: &str) -> Result<(), String> {
        if let Some(why) = self.stop_refusal() {
            return Err(why);
        }
        check_prompt(text)?;
        let h = self.find(id)?;
        // The workspace before the turn (behaviour 26), recorded before the prompt leaves.
        let before = crate::agent_turns::snapshot(&h.cwd);
        let msg = {
            let mut f = lock(&h.facts);
            let state = f.state.unwrap_or(AgentState::Unknown);
            if !matches!(state, AgentState::WaitingForInput | AgentState::Idle) {
                return Err(format!(
                    "agent `{id}` is {} ({}); a prompt is sent only while it waits for input or is idle",
                    state.name(),
                    f.detail
                ));
            }
            let Some(session) = f.session.clone() else {
                return Err(format!("agent `{id}` has no open session"));
            };
            if let Some(why) = &f.blocked {
                return Err(format!(
                    "agent `{id}` takes no prompt: {why}; stop it and start it again (SPEC-0348 behaviour 52)"
                ));
            }
            // SPEC-0367 v2 behaviour 10: the session budgets, logged when they refuse.
            if let Some(why) = h.session_cap(&mut f, "prompt") {
                f.push("host", format!("further prompts are refused: {why}"));
                f.blocked = Some(why.clone());
                return Err(format!("agent `{id}` takes no prompt: {why}"));
            }
            // v9.6 behaviour 64: the budget across agents, logged when it refuses.
            if let Err(why) = h.ledger.refuse_prompt(id) {
                f.push("host", format!("prompt refused: {why}"));
                return Err(format!("agent `{id}` takes no prompt: {why}"));
            }
            let rpc = f.id();
            f.prompt_id = Some(rpc);
            f.needs_input = None;
            f.stopped_by_you = false;
            f.kind_cancelled = false;
            f.refused.clear();
            if f.title.is_none() {
                let line = text
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim();
                f.title = Some(line.chars().take(60).collect());
            }
            f.push("prompt", text);
            // v5.7 behaviour 45: the project's rules and skills go once, ahead of the first
            // prompt, as a text block of their own.
            let mut prompt = Vec::new();
            if let Some(c) = h
                .shared_config
                .as_ref()
                .filter(|c| c.passed && !f.shared_config_sent)
            {
                f.shared_config_sent = true;
                f.push(
                    "host",
                    format!(
                        "passed the shared agent configuration ahead of this prompt ({} characters)",
                        c.text.chars().count()
                    ),
                );
                prompt.push(json!({"type": "text", "text": c.text}));
            }
            prompt.push(json!({"type": "text", "text": text}));
            lock(&h.turns).pending = Some((f.turns + 1, text.to_owned(), before));
            if let Some(r) = lock(&h.history).as_mut() {
                r.prompt(text.chars().count());
            }
            h.settle(&mut f);
            json!({
                "jsonrpc": "2.0",
                "id": rpc,
                "method": "session/prompt",
                "params": {"sessionId": session, "prompt": prompt},
            })
        };
        h.send(vec![msg]);
        Ok(())
    }

    /// Answers a permission request (behaviour 15). A standing approval (`allow_always`) is
    /// never given.
    pub fn respond(&self, id: &str, request: u64, choice: Choice) -> Result<String, String> {
        self.respond_as(id, request, choice, None, None)
    }

    /// [`Self::respond`] with the reason of a refusal, which goes to the agent as its next prompt
    /// once its turn ended (`SPEC-0363` behaviour 27), and who answered when it was not the person
    /// in the window (the transcript's line names them, behaviour 34). A reason with an approving
    /// option is refused.
    pub fn respond_as(
        &self,
        id: &str,
        request: u64,
        choice: Choice,
        reason: Option<&str>,
        who: Option<&str>,
    ) -> Result<String, String> {
        let reason = reason.map(str::trim).filter(|r| !r.is_empty());
        if let Some(r) = reason
            && (r.chars().count() > 2000 || r.chars().any(|c| c.is_control() && c != '\n'))
        {
            return Err("a reason has at most 2000 characters and no control characters".into());
        }
        let h = self.find(id)?;
        let (msg, said) = {
            let mut f = lock(&h.facts);
            let Some(i) = f.permissions.iter().position(|p| p.request == request) else {
                return Err(format!(
                    "agent `{id}` has no waiting permission request {request}"
                ));
            };
            let (outcome, said) = match &choice {
                Choice::Cancel => (json!({"outcome": "cancelled"}), "cancelled".to_owned()),
                Choice::Option(o) => {
                    let Some(opt) = f.permissions[i].options.iter().find(|x| x.option_id == *o)
                    else {
                        return Err(format!(
                            "request {request} has no option `{o}`; its options: {}",
                            f.permissions[i]
                                .options
                                .iter()
                                .map(|x| x.option_id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    };
                    if opt.kind == "allow_always" {
                        return Err("Ferris IDEA never gives a hosted agent a standing approval (`allow_always`); choose an option of kind `allow_once` or reject".into());
                    }
                    (
                        json!({"outcome": "selected", "optionId": o}),
                        format!("{} ({})", opt.option_id, opt.kind),
                    )
                }
            };
            let p = f.permissions.remove(i).unwrap_or_else(|| unreachable!());
            let refused = match &choice {
                Choice::Cancel => true,
                Choice::Option(o) => p
                    .options
                    .iter()
                    .any(|x| x.option_id == *o && x.kind.starts_with("reject")),
            };
            if reason.is_some() && !refused {
                f.permissions.insert(i, p);
                return Err("a reason goes only with an option that does not allow".into());
            }
            if refused {
                f.refused.push(Refused {
                    request,
                    kind: p.kind.clone(),
                    command: last_command(&p.title),
                    paths: p.diffs.iter().map(|d| d.path.clone()).collect(),
                });
            }
            let what = asked_for(&p);
            let who = who.map_or_else(|| "You".to_owned(), str::to_owned);
            let line = match (&choice, refused) {
                (Choice::Cancel, _) => format!("Cancelled: {what}"),
                (_, false) => format!("{who} allowed once: {what}"),
                (_, true) => format!("{who} didn't allow: {what}"),
            };
            match reason {
                Some(r) => {
                    f.push("answer", format!("{line} — reason: {r}"));
                    f.reason = Some(r.to_owned());
                }
                None => f.push("answer", line),
            }
            h.settle(&mut f);
            (
                json!({"jsonrpc": "2.0", "id": p.rpc_id, "result": {"outcome": outcome}}),
                said,
            )
        };
        h.send(vec![msg]);
        Ok(said)
    }

    /// Output entries after `since`, at most `limit`, oldest first, with the agent as it is.
    pub fn read(
        &self,
        id: &str,
        since: u64,
        limit: usize,
    ) -> Result<(AgentSnapshot, Vec<OutputEntry>, bool), String> {
        let h = self.find(id)?;
        let f = lock(&h.facts);
        let newer: Vec<&OutputEntry> = f.output.iter().filter(|e| e.seq > since).collect();
        let more = newer.len() > limit;
        let entries = newer.into_iter().take(limit).cloned().collect();
        Ok((h.snapshot(&f), entries, more))
    }

    /// Stops the running turn of an agent and keeps its session (`SPEC-0363` behaviour 56):
    /// `session/cancel`, every waiting permission request cancelled. The agent ends the turn
    /// with the stop reason `cancelled`; nothing runs: refused.
    pub fn cancel(&self, id: &str) -> Result<(), String> {
        let h = self.find(id)?;
        let msgs = {
            let mut f = lock(&h.facts);
            let (Some(s), Some(_)) = (f.session.clone(), f.prompt_id) else {
                return Err(format!("{id} runs no turn"));
            };
            f.cancelling = true;
            let mut msgs: Vec<Value> = f
                .permissions
                .drain(..)
                .map(|p| json!({"jsonrpc": "2.0", "id": p.rpc_id, "result": {"outcome": {"outcome": "cancelled"}}}))
                .collect();
            msgs.push(
                json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}}),
            );
            f.push("host", "Stopped by you");
            h.settle(&mut f);
            msgs
        };
        h.send(msgs);
        Ok(())
    }

    /// Stops an agent (behaviour 5): cancels a running turn and every waiting permission request,
    /// closes its input, and kills it when it has not ended after a grace period.
    pub fn stop(&self, id: &str) -> Result<AgentSnapshot, String> {
        let h = self.find(id)?;
        let msgs = {
            let mut f = lock(&h.facts);
            if f.exited {
                return Ok(h.snapshot(&f));
            }
            f.stopping = true;
            let mut msgs: Vec<Value> = f
                .permissions
                .drain(..)
                .map(|p| json!({"jsonrpc": "2.0", "id": p.rpc_id, "result": {"outcome": {"outcome": "cancelled"}}}))
                .collect();
            if let (Some(s), Some(_)) = (&f.session, f.prompt_id) {
                msgs.push(json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}}));
            }
            f.push("host", "stop requested");
            h.settle(&mut f);
            msgs
        };
        h.send(msgs);
        // `SPEC-0393` behaviour 11: it is asked by the end of its input, then by SIGTERM, then
        // killed, and with it what it started.
        let left = h.end_tree(ending::Grace::STOP, || {
            lock(&h.stdin).take();
        });
        h.name_left(&left);
        self.wait(id, STOP_GRACE, |s| s.exited)
    }

    /// The agent's log, oldest first (`SPEC-0363` behaviour 45).
    pub fn log(&self, id: &str) -> Result<Vec<LogLine>, String> {
        let h = self.find(id)?;
        Ok(lock(&h.facts).log.iter().cloned().collect())
    }

    /// The changes of the agent's kept turns, oldest first (behaviour 27).
    pub fn changes(&self, id: &str) -> Result<Vec<crate::agent_turns::TurnChanges>, String> {
        let h = self.find(id)?;
        Ok(lock(&h.turns).done.iter().cloned().collect())
    }

    /// Undoes the newest turn of the agent that was not undone yet (behaviour 28); `turn` must
    /// name it. Refused while the agent works. Answers the paths put back.
    pub fn undo_turn(&self, id: &str, turn: u64) -> Result<Vec<String>, String> {
        let h = self.find(id)?;
        let f = lock(&h.facts);
        if f.prompt_id.is_some() || f.recording {
            return Err(format!(
                "agent `{id}` is working; a turn is undone only between turns"
            ));
        }
        let mut t = lock(&h.turns);
        let Some(newest) = t.done.iter().rev().find(|c| !c.undone).map(|c| c.turn) else {
            return Err(format!("agent `{id}` has no turn to undo"));
        };
        if newest != turn {
            return Err(format!(
                "turns are undone newest first: undo turn {newest} before turn {turn}"
            ));
        }
        let root = h.cwd.clone();
        let changes = t
            .done
            .iter_mut()
            .find(|c| c.turn == turn)
            .unwrap_or_else(|| unreachable!());
        let done = changes.undo(&root)?;
        drop(t);
        drop(f);
        let mut f = lock(&h.facts);
        f.push(
            "changes",
            format!("turn {turn} undone: {} file(s) put back", done.len()),
        );
        h.changed.notify_all();
        Ok(done)
    }

    /// Asks agent `id` to switch its session mode to `mode`, one the agent offers (`SPEC-0348`
    /// v3 behaviour 32). The mode shown stays the one the agent reports until it confirms.
    pub fn set_mode(&self, id: &str, mode: &str) -> Result<(), String> {
        self.ask_session(id, mode, true)
    }

    /// Asks agent `id` to switch its model to `model`, one the agent offers (behaviour 33).
    pub fn set_model(&self, id: &str, model: &str) -> Result<(), String> {
        self.ask_session(id, model, false)
    }

    fn ask_session(&self, id: &str, value: &str, mode: bool) -> Result<(), String> {
        let h = self.find(id)?;
        h.adapter.require(
            id,
            if mode {
                adapter::Feature::Modes
            } else {
                adapter::Feature::Models
            },
        )?;
        let msg = {
            let mut f = lock(&h.facts);
            let offered = if mode { &f.modes } else { &f.models };
            if !offered.iter().any(|o| o.id == value) {
                return Err(format!(
                    "agent `{id}` offers no {} `{value}`",
                    if mode { "mode" } else { "model" }
                ));
            }
            let Some(session) = f.session.clone() else {
                return Err(format!("agent `{id}` has no open session"));
            };
            let rpc = f.id();
            f.asked.insert(
                rpc,
                if mode {
                    Asked::Mode(value.to_owned())
                } else {
                    Asked::Model(value.to_owned())
                },
            );
            if mode {
                json!({"jsonrpc": "2.0", "id": rpc, "method": "session/set_mode",
                       "params": {"sessionId": session, "modeId": value}})
            } else {
                json!({"jsonrpc": "2.0", "id": rpc, "method": "session/set_model",
                       "params": {"sessionId": session, "modelId": value}})
            }
        };
        h.send(vec![msg]);
        Ok(())
    }

    /// Signs in through agent `id`'s method `method` (`SPEC-0348` v3 behaviour 34): the agent
    /// does the sign-in itself (its own browser page or program); Ferris IDEA passes no
    /// credentials. On success the session is opened again.
    pub fn sign_in(&self, id: &str, method: &str) -> Result<(), String> {
        let h = self.find(id)?;
        h.adapter.require(id, adapter::Feature::SignIn)?;
        let msg = {
            let mut f = lock(&h.facts);
            if !f.auth_methods.iter().any(|o| o.id == method) {
                return Err(format!("agent `{id}` offers no sign-in `{method}`"));
            }
            if f.session.is_some() {
                return Err(format!("agent `{id}` is signed in already"));
            }
            if let Some(m) = &f.signing {
                return Err(format!("agent `{id}` is signing in through `{m}` already"));
            }
            if !f.needs_sign_in() {
                return Err(format!("agent `{id}` asks for no sign-in"));
            }
            let rpc = f.id();
            f.asked.insert(rpc, Asked::SignIn(method.to_owned()));
            f.signing = Some(method.to_owned());
            f.push("host", format!("signing in through `{method}`"));
            h.settle(&mut f);
            json!({"jsonrpc": "2.0", "id": rpc, "method": "authenticate",
                   "params": {"methodId": method}})
        };
        h.send(vec![msg]);
        Ok(())
    }

    /// Cancels the sign-in of agent `id` that runs (`SPEC-0363` behaviour 31): its methods are
    /// offered again. An answer the agent still sends is taken as it comes.
    pub fn cancel_sign_in(&self, id: &str) -> Result<(), String> {
        let h = self.find(id)?;
        let mut f = lock(&h.facts);
        let Some(m) = f.signing.take() else {
            return Err(format!("agent `{id}` is not signing in"));
        };
        f.open_request = None;
        let why =
            format!("signing in through `{m}` was cancelled; try again or choose another way");
        f.push("host", why.clone());
        f.sign_in_failed = Some(why);
        f.sign_in_failure = Some((m, "you cancelled it".into()));
        h.settle(&mut f);
        Ok(())
    }

    /// Hands each waiting reason for Don't allow to `put` (the session's prompt queue, which sends
    /// it as the agent's next prompt, `SPEC-0363` behaviours 27, 52); a reason `put` refuses (a
    /// full queue) waits for the next call.
    pub fn take_reasons(&self, mut put: impl FnMut(&str, &str) -> bool) {
        let agents: Vec<Arc<Hosted>> = lock(&self.agents).clone();
        for h in agents {
            let Some(reason) = lock(&h.facts).reason.clone() else {
                continue;
            };
            if put(&h.id, &reason) {
                lock(&h.facts).reason = None;
            }
        }
    }

    /// Notices of every agent, oldest first.
    pub fn notices(&self) -> Vec<Notice> {
        let mut all: Vec<Notice> = self.list().into_iter().flat_map(|s| s.notices).collect();
        all.sort_by_key(|n| n.time);
        all
    }
}

/// One host per workspace and process (`SPEC-0357` behaviour 1): the window and its in-process
/// MCP server see the same agents. A host ends, and stops its agents, with its last holder.
pub fn shared(root: &Path) -> Arc<AgentHost> {
    let root = canon(root);
    let mut hosts = lock(&HOSTS);
    hosts.retain(|(_, w)| w.strong_count() > 0);
    if let Some(h) = hosts
        .iter()
        .find(|(r, _)| *r == root)
        .and_then(|(_, w)| w.upgrade())
    {
        return h;
    }
    let h = Arc::new(AgentHost::new(&root));
    hosts.push((root, Arc::downgrade(&h)));
    h
}

/// The canonical roots of the projects that have an agent host in this process. Asking makes and
/// holds none (`SPEC-0392` behaviour 3).
pub fn known_roots() -> Vec<PathBuf> {
    let hosts = lock(&HOSTS);
    let live = hosts.iter().filter(|(_, w)| w.strong_count() > 0);
    live.map(|(root, _)| root.clone()).collect()
}

type Hosts = Mutex<Vec<(PathBuf, std::sync::Weak<AgentHost>)>>;
static HOSTS: std::sync::LazyLock<Hosts> = std::sync::LazyLock::new(Hosts::default);

/// Takes the agents of the revoked paired device with `fingerprint` from it, in every project of
/// this process (`SPEC-0349` v4 behaviour 6c): they run on for the person, what the device queued
/// for them does not go, and no caller steers them. Answers their ids.
pub fn release_device(fingerprint: &str) -> Vec<String> {
    // Not under the lock: the last holder of a host ends its agents.
    let hosts: Vec<Arc<AgentHost>> = lock(&HOSTS)
        .iter()
        .filter_map(|(_, w)| w.upgrade())
        .collect();
    let mut all = Vec::new();
    for host in hosts {
        for id in host.conductors.release_device(fingerprint) {
            let _ = crate::ai_sessions::shared(&host.root).queue_pause(&id);
            all.push(id);
        }
    }
    all
}

impl Drop for AgentHost {
    /// No agent outlives its host.
    fn drop(&mut self) {
        for h in lock(&self.agents).iter() {
            if !lock(&h.facts).exited {
                // Held before its input closes: reaped in between, what it started was lost sight of.
                h.end_tree(ending::Grace::AT_ONCE, || {
                    lock(&h.stdin).take();
                });
            }
        }
    }
}

/// `text` without control characters; an escape sequence (`ESC [ … final`, `ESC ] … BEL`) goes
/// whole, so no colour or cursor code leaves its parameters behind (`SPEC-0368` v2.8
/// behaviour 30).
fn without_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if !c.is_control() {
                out.push(c);
            }
            continue;
        }
        match chars.peek() {
            // CSI: parameters and intermediates up to the final byte `@`…`~`.
            Some('[') => {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            // OSC: up to BEL or ST (`ESC \\`).
            Some(']') => {
                chars.next();
                while let Some(c) = chars.next() {
                    if c == '\u{7}' || (c == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            // Any other escape takes the one character after it.
            Some(_) => {
                chars.next();
            }
            None => {}
        }
    }
    out
}

/// Takes the models of [`MODEL_NOTICE`] for the session's header (`SPEC-0368` v2.8 behaviour
/// 30): only for the agent's own session, the header without control codes and at most
/// [`MODEL_HEADER_CHARS`] characters; an empty header clears it.
fn model_notice(f: &mut Facts, params: &Value) {
    if f.session.is_none() || params["sessionId"].as_str() != f.session.as_deref() {
        return;
    }
    let header = without_escapes(params["header"].as_str().unwrap_or(""));
    let header: String = header.chars().take(MODEL_HEADER_CHARS).collect();
    let header = header.trim().to_owned();
    let warning = params["warning"].as_bool().unwrap_or(false);
    let shown = (!header.is_empty()).then_some((header, warning));
    if shown != f.model_header {
        if let Some((h, _)) = &shown {
            f.push("host", format!("the agent reports model {h}"));
        }
        f.model_header = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0368` v2.8 behaviour 30: colour, cursor and title codes go whole.
    #[test]
    fn escape_sequences_go_whole() {
        assert_eq!(without_escapes("\u{1b}[31mlarge-2\u{1b}[0m"), "large-2");
        assert_eq!(without_escapes("a\u{1b}]0;title\u{7}b\tc"), "abc");
        assert_eq!(without_escapes("a\u{1b}]0;t\u{1b}\\b"), "ab");
        assert_eq!(without_escapes("a\u{1b}"), "a");
    }

    /// `SPEC-0363` behaviour 41: a tool call keeps its kind, target and edit lines; an update
    /// without them takes them from the call's first entry.
    #[test]
    fn tool_calls_carry_kind_target_and_lines() {
        let root = Path::new("/ws");
        let call = json!({"toolCallId": "t1", "title": "Run tests", "kind": "execute",
            "status": "pending", "rawInput": {"command": ["cargo", "test"]}});
        assert_eq!(tool_target(&call, root), "cargo test");
        let read =
            json!({"kind": "read", "title": "Read", "locations": [{"path": "/ws/src/a.rs"}]});
        assert_eq!(tool_target(&read, root), "src/a.rs");
        assert_eq!(tool_target(&json!({"title": "Look"}), root), "Look");
        let edit = json!({"content": [{"type": "diff", "path": "a", "oldText": "a\nb\n",
            "newText": "a\nc\nd\n"}]});
        assert_eq!(proposed_lines(&edit), Some((2, 1)));
        let mut f = Facts::default();
        f.push_tool(
            "Run tests [pending]".into(),
            ToolCall {
                id: "t1".into(),
                kind: "execute".into(),
                status: "pending".into(),
                target: "cargo test".into(),
                lines: None,
            },
        );
        f.push_tool(
            "t1 [completed]".into(),
            ToolCall {
                id: "t1".into(),
                status: "completed".into(),
                ..ToolCall::default()
            },
        );
        let last = f.output.back().unwrap().tool.clone().unwrap();
        assert_eq!(
            (last.kind.as_str(), last.target.as_str()),
            ("execute", "cargo test")
        );
        assert_eq!(f.output.back().unwrap().kind, "tool_call");
    }

    /// Whether agents can be hosted here: always on macOS; elsewhere only where the sandbox can
    /// be applied (`SPEC-0348` v4 behaviour 40), else the test only says why it ends early.
    fn hostable() -> bool {
        match sandbox_ready() {
            Ok(()) => true,
            Err(why) => {
                if cfg!(target_os = "macos") {
                    panic!("macOS always has a sandbox: {why}");
                }
                eprintln!("no agent is started here, its sandbox cannot be applied: {why}");
                false
            }
        }
    }

    /// The fake ACP agent: a POSIX shell script, no model, no network.
    fn fake_agent() -> AgentDef {
        AgentDef {
            id: "fake".into(),
            name: None,
            command: PathBuf::from("/bin/sh"),
            args: vec![format!(
                "{}/tests/fixtures/fake-acp-agent.sh",
                env!("CARGO_MANIFEST_DIR")
            )],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: Default::default(),
        }
    }

    fn workspace() -> PathBuf {
        test_folder("ferris-idea-agent-host")
    }

    /// Tests that start at the same moment never share a workspace: the clock alone cannot tell
    /// them apart (macOS counts only microseconds), and one test's clean-up removed another's
    /// workspace, so its agent could not start there (`starting /bin/sh failed: No such file or
    /// directory`).
    #[test]
    fn workspaces_made_at_once_are_never_shared() {
        const N: usize = 32;
        let gate = std::sync::Arc::new(std::sync::Barrier::new(N));
        let made: Vec<PathBuf> = (0..N)
            .map(|_| {
                let gate = gate.clone();
                std::thread::spawn(move || {
                    gate.wait();
                    workspace()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        let distinct: std::collections::BTreeSet<_> = made.iter().collect();
        for d in &distinct {
            let _ = std::fs::remove_dir_all(d);
        }
        assert_eq!(distinct.len(), N, "{made:?}");
    }

    fn started(host: &AgentHost, root: &Path) -> String {
        let def = fake_agent();
        let p = plan(&def, root, |n| std::env::var_os(n)).unwrap();
        let id = host.start(&def, p, 2).unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| {
                s.state != AgentState::Working
            })
            .unwrap();
        assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
        assert!(s.session_ready);
        assert_eq!(s.protocol_version, Some(1));
        id
    }

    fn settled(host: &AgentHost, id: &str) -> AgentSnapshot {
        host.wait(id, Duration::from_secs(10), |s| {
            s.state != AgentState::Working
        })
        .unwrap()
    }

    fn messages(host: &AgentHost, id: &str) -> String {
        let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
        entries
            .iter()
            .filter(|e| e.kind == "message")
            .map(|e| e.text.as_str())
            .collect::<Vec<_>>()
            .join("|")
    }

    /// SPEC-0349 v4 AK-1f, behaviours 6a and 6b: an agent has its conductor when it is started, and the
    /// record ends with the host. After a restart the same id is another agent, and one started
    /// again under its id is nobody's among the callers.
    #[test]
    fn a_restarted_host_gives_no_agent_to_who_had_its_id_before() {
        use crate::agent_control::{Caller, ControlLimits};
        if !hostable() {
            return;
        }
        let root = workspace();
        let (first, second) = (
            Caller::peer("device:aa11:Phone"),
            Caller::peer("device:bb22:Tablet"),
        );
        let start = |host: &AgentHost, by: &Caller| {
            let def = fake_agent();
            let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
            let origin = host
                .conductors()
                .check_start(by, &ControlLimits::default(), &host.list())
                .unwrap();
            host.start_for(&def, p, 2, None, origin).unwrap()
        };
        let host = AgentHost::new(&root);
        let id = start(&host, &first);
        assert!(host.conductors().check_conductor(&first, &id).is_ok());
        assert!(host.conductors().check_conductor(&second, &id).is_err());
        drop(host);

        let host = AgentHost::new(&root);
        // Nothing is left of the record before anything runs.
        assert!(host.conductors().check_conductor(&first, &id).is_err());
        let again = start(&host, &second);
        assert_eq!(again, id, "the numbers begin again");
        assert!(host.conductors().check_conductor(&first, &again).is_err());
        assert!(host.conductors().check_conductor(&second, &again).is_ok());
        drop(host);

        let host = AgentHost::new(&root);
        let def = fake_agent();
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        host.resume(&def, p, 2, &id, "s1").unwrap();
        for who in [&first, &second, &Caller::client("mcp:claude-code")] {
            assert!(host.conductors().check_conductor(who, &id).is_err());
        }
        assert!(
            host.conductors()
                .check_conductor(&Caller::person("mcp:x"), &id)
                .is_ok()
        );
        drop(host);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `SPEC-0344` v5 AK-12: the agent's own report of a turn's use becomes `cost` lines of its
    /// session, always estimates, with `billed` as reported; a bad model and currency are cleaned
    /// and an entry that is no object is skipped.
    #[test]
    fn a_hosted_agents_reported_use_is_an_estimated_cost_line() {
        use crate::session_history::{Event, list_sessions, read_session};
        if !hostable() {
            return;
        }
        let root = workspace();
        let dir = root.with_extension("history");
        let host = AgentHost::new(&root);
        host.record_sessions(dir.clone());
        let id = started(&host, &root);
        host.prompt(&id, "usage").unwrap();
        assert_eq!(
            settled(&host, &id).last_stop_reason.as_deref(),
            Some("end_turn")
        );
        let list = list_sessions(&dir, &root, 0, 10);
        let page = read_session(&dir, &root, &list.sessions[0].id, 0, 100, &[]).unwrap();
        let costs: Vec<&Event> = page
            .lines
            .iter()
            .map(|l| &l.line.event)
            .filter(|e| matches!(e, Event::Cost { .. }))
            .collect();
        assert_eq!(
            costs,
            [
                &Event::Cost {
                    model: "claude-sonnet-5-5".into(),
                    input_tokens: 12,
                    output_tokens: 3,
                    cost_micros: Some(4500),
                    currency: Some("USD".into()),
                    estimate: true,
                    billed: Some(false),
                },
                &Event::Cost {
                    model: "xb".into(),
                    input_tokens: 1,
                    output_tokens: 2,
                    cost_micros: Some(9),
                    currency: None,
                    estimate: true,
                    billed: Some(true),
                },
            ]
        );
        let _ = host.stop(&id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `SPEC-0368` v2.3 AK-27 through the host: a Unix socket in the sandbox is refused for every
    /// agent but the Claude Agent, and is never read from or written to `agent-host.toml`; the
    /// Claude Agent's sign-in token from the vault reaches its process and no entry or snapshot.
    #[test]
    fn only_the_claude_agent_has_a_socket_and_its_token_reaches_only_its_process() {
        use claude_adapter::{OAUTH_TOKEN_VAR, PLAN_AGENT};
        if !hostable() {
            return;
        }
        let root = workspace();
        // A short folder: the socket's resolved path must fit a socket address (103 bytes).
        let session = PathBuf::from(format!("/tmp/fi-s-{}", std::process::id()));
        std::fs::create_dir_all(&session).unwrap();
        let session = session.canonicalize().unwrap();
        let host = AgentHost::new(&root);
        let mut other = fake_agent();
        other.sandbox.write = vec![session.clone()];
        other.sandbox.unix_socket = Some(session.join("adapter.sock"));
        let refused = host
            .start(
                &other,
                plan(&other, &root, |n| std::env::var_os(n)).unwrap(),
                2,
            )
            .unwrap_err();
        assert!(refused.contains("only the Claude Agent"), "{refused}");
        // The key never comes from agent-host.toml, and is never written to it.
        assert!(
            !toml::to_string(&other.sandbox)
                .unwrap()
                .contains("unix_socket")
        );
        assert!(
            toml::from_str::<AgentSandbox>("unix_socket = \"/tmp/x.sock\"\n").is_err()
                || toml::from_str::<AgentSandbox>("unix_socket = \"/tmp/x.sock\"\n")
                    .unwrap()
                    .unix_socket
                    .is_none()
        );

        let mut def = other.clone();
        def.id = PLAN_AGENT.into();
        let handle = "vlt_abcdefghijklmnopqrstuvwxyz";
        let value = "dummy-sign-in-token-for-tests";
        def.env_from_vault = [(OAUTH_TOKEN_VAR.to_owned(), handle.to_owned())].into();
        let mut p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        p.vault_env.insert(OAUTH_TOKEN_VAR, value).unwrap();
        let id = host.start(&def, p, 2).unwrap();
        settled(&host, &id);
        host.prompt(&id, "claude-token").unwrap();
        settled(&host, &id);
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        let all: String = entries.iter().map(|e| e.text.as_str()).collect();
        assert!(messages(&host, &id).contains("token=set"), "{all}");
        assert!(
            !all.contains(value),
            "the token is never in an entry: {all}"
        );
        let snapshot = host.snapshot(&id).unwrap();
        let shown = serde_json::to_string(&snapshot).unwrap();
        assert!(!shown.contains(value), "{shown}");
        assert!(
            all.contains(&format!(
                "its own Unix socket {}",
                session.join("adapter.sock").display()
            )),
            "{all}"
        );
        host.stop(&id).unwrap();
        let _ = std::fs::remove_dir_all(&session);
    }

    fn sign_in_agent(host: &AgentHost, root: &Path) -> String {
        let def = AgentDef {
            id: "sign-in".into(),
            name: None,
            command: PathBuf::from("/bin/sh"),
            args: vec![format!(
                "{}/tests/fixtures/fake-acp-agent-sign-in.sh",
                env!("CARGO_MANIFEST_DIR")
            )],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: Default::default(),
        };
        let p = plan(&def, root, |n| std::env::var_os(n)).unwrap();
        let id = host.start(&def, p, 2).unwrap();
        let s = settled(host, &id);
        assert!(s.needs_sign_in && !s.sign_in_retry, "{s:?}");
        id
    }

    /// `SPEC-0348` v3.1 AK-11 (hand test 220): the card shows the outcome of a sign-in through
    /// the agent, and sign-in buttons only while they apply.
    #[test]
    fn sign_in_shows_its_outcome() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = sign_in_agent(&host, &root);
        assert!(
            host.sign_in(&id, "nope").is_err(),
            "only the agent's own methods"
        );
        // A failed sign-in: try again, with the agent's message.
        host.sign_in(&id, "refused").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.sign_in_retry)
            .unwrap();
        assert_eq!(s.state, AgentState::WaitingForInput);
        assert!(s.needs_sign_in);
        assert_eq!(
            s.detail,
            "signing in through `refused` failed: the sign-in page was closed; try again or choose another way"
        );
        // While a sign-in runs: Working, no buttons, no second sign-in.
        host.sign_in(&id, "browser").unwrap();
        let s = host.list().into_iter().find(|s| s.id == id).unwrap();
        assert_eq!(s.state, AgentState::Working, "{s:?}");
        assert!(
            s.detail.starts_with("signing in through `browser`"),
            "{}",
            s.detail
        );
        assert!(!s.needs_sign_in && !s.sign_in_retry);
        assert!(host.sign_in(&id, "browser").is_err());
        // Signed in: ready, no buttons left.
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.session_ready)
            .unwrap();
        let s = if s.state == AgentState::WaitingForInput {
            s
        } else {
            settled(&host, &id)
        };
        assert_eq!(s.state, AgentState::WaitingForInput);
        assert_eq!(
            s.detail,
            "signed in through `browser`; the session is open and waits for the first prompt"
        );
        assert!(!s.needs_sign_in && !s.sign_in_retry);
        assert!(host.sign_in(&id, "browser").is_err());
        host.stop(&id).unwrap();

        // Signed in, but the agent still opens no session: failed with its message.
        let id = sign_in_agent(&host, &root);
        host.sign_in(&id, "limited").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| {
                s.state == AgentState::Failed
            })
            .unwrap();
        assert_eq!(
            s.detail,
            "signed in through `limited`, but the agent opens no session: this agent no longer serves accounts of this kind"
        );
        assert!(!s.needs_sign_in && !s.sign_in_retry);
        assert!(host.sign_in(&id, "browser").is_err());
        let _ = host.stop(&id);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `SPEC-0348` v5.3 AK-16 (`SPEC-0347` v3.6 AK-16): an agent that opens its sign-in page
    /// with `open` from its PATH inside the sandbox hands the address to the host, which keeps
    /// the checked `https://` address for the person and refuses the file address; after the
    /// sign-in the address is gone, and a request outside a sign-in is refused.
    #[test]
    fn a_sign_in_page_the_agent_opens_is_shown_for_the_person() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let def = AgentDef {
            id: "open-url".into(),
            name: None,
            command: PathBuf::from("/bin/sh"),
            args: vec![format!(
                "{}/tests/fixtures/fake-acp-agent-open-url.sh",
                env!("CARGO_MANIFEST_DIR")
            )],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: Default::default(),
        };
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let id = host.start(&def, p, 2).unwrap();
        let s = settled(&host, &id);
        assert!(s.needs_sign_in && s.open_request.is_none(), "{s:?}");
        host.sign_in(&id, "browser").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.open_request.is_some())
            .unwrap();
        let req = s.open_request.clone().unwrap();
        assert_eq!(req.host, "example.test");
        assert_eq!(
            req.url,
            "https://example.test/sign-in?state=1&redirect_uri=http%3A%2F%2Flocalhost%3A1%2Fcb"
        );
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.session_ready)
            .unwrap();
        assert!(s.open_request.is_none(), "{s:?}");
        let s = settled(&host, &id);
        assert!(s.session_ready);
        host.prompt(&id, "hello").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.turns >= 1)
            .unwrap();
        assert!(s.open_request.is_none());
        std::thread::sleep(Duration::from_millis(600));
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        let host_lines: Vec<&str> = entries
            .iter()
            .filter(|e| e.kind == "host")
            .map(|e| e.text.as_str())
            .collect();
        let all = host_lines.join("\n");
        assert!(
            all.contains("asks to open example.test for its sign-in"),
            "{all}"
        );
        assert!(
            all.contains("refused to open an address for the agent: only https://"),
            "{all}"
        );
        assert!(all.contains("no sign-in runs"), "{all}");
        assert!(
            messages(&host, &id).contains(".ferris-idea-open/bin/open"),
            "{}",
            messages(&host, &id)
        );
        assert!(host.snapshot(&id).unwrap().open_request.is_none());
        let _ = host.stop(&id);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `SPEC-0348` v3 AK-11–AK-13: an agent that needs a sign-in waits for the person, signs in
    /// through its own method, then offers modes and models; switching shows what the agent
    /// reports; the title is the first prompt's line; Ferris IDEA's MCP server goes to the agent
    /// only when the configuration names it.
    #[test]
    fn sign_in_modes_models_title_and_ide_tools() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let def = AgentDef {
            id: "v3".into(),
            name: None,
            command: PathBuf::from("/bin/sh"),
            args: vec![format!(
                "{}/tests/fixtures/fake-acp-agent-v3.sh",
                env!("CARGO_MANIFEST_DIR")
            )],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: Default::default(),
        };
        let mut config = HostConfig::default();
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let p = with_ide_tools(p, &def, &config).unwrap();
        assert!(p.mcp_servers.is_empty(), "no tools without the opt-in");
        config.ide_tools = vec!["v3".into()];
        set_ide_program(PathBuf::from("/opt/ferris-idea/bin/ferris-idea"));
        let p = with_ide_tools(p, &def, &config).unwrap();
        assert_eq!(p.mcp_servers[0]["name"], "ferris-idea");
        assert_eq!(p.mcp_servers[0]["args"][0], "mcp");
        // SPEC-0349 v2.2 behaviour 3a: the server knows it serves a hosted agent.
        assert_eq!(p.mcp_servers[0]["args"][2], nested::HOSTED_FLAG);
        let id = host.start(&def, p, 2).unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
        assert!(s.needs_sign_in && !s.session_ready);
        assert!(s.detail.contains("sign in"), "{}", s.detail);
        assert_eq!(s.auth_methods[0].id, "browser");
        assert!(host.sign_in(&id, "password").is_err());
        assert!(
            host.prompt(&id, "hi").is_err(),
            "no prompt before the session opens"
        );
        host.sign_in(&id, "browser").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.session_ready)
            .unwrap();
        assert!(!s.needs_sign_in && s.ide_tools);
        assert_eq!(s.current_mode.as_deref(), Some("ask"));
        assert_eq!(s.models.len(), 2);
        assert!(host.set_mode(&id, "yolo").is_err(), "only offered modes");
        host.set_mode(&id, "code").unwrap();
        host.set_model(&id, "large").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| {
                s.current_mode.as_deref() == Some("code")
                    && s.current_model.as_deref() == Some("large")
            })
            .unwrap();
        assert_eq!(s.current_mode.as_deref(), Some("code"));
        host.prompt(&id, "Rename the parser\nmore").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.title.as_deref(), Some("Rename the parser"));
        // `SPEC-0368` v2.8 behaviour 30: the model the agent reports as used, without control
        // codes; another session's notice is not taken.
        assert_eq!(s.model_header, None);
        host.prompt(&id, "which-model").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.model_header.is_some())
            .unwrap();
        assert_eq!(
            s.model_header,
            Some(("large-2 · chosen: large".to_owned(), true))
        );
        assert!(messages(&host, &id).contains("mcp:ferris-idea"));
        host.stop(&id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_turn_records_every_changed_file_and_undo_puts_them_back() {
        if !hostable() {
            return;
        }
        let root = workspace();
        std::fs::write(root.join("keep.txt"), "keep\n").unwrap();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "write-files").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::Idle, "{s:?}");
        let turns = host.changes(&id).unwrap();
        assert_eq!(turns.len(), 1);
        let t = &turns[0];
        assert_eq!(t.turn, 1);
        assert_eq!(t.prompt, "write-files");
        let files: Vec<(&str, crate::agent_turns::ChangeKind, bool)> = t
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.kind, f.binary))
            .collect();
        // A file the agent's command created counts like its edit (IMP-0548).
        assert_eq!(
            files,
            vec![
                ("Built.class", crate::agent_turns::ChangeKind::Created, true),
                ("notes.txt", crate::agent_turns::ChangeKind::Created, false),
            ]
        );
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        assert!(
            entries
                .iter()
                .any(|e| e.kind == "changes" && e.text.contains("changed 2 file(s)")),
            "{entries:?}"
        );
        assert!(host.undo_turn(&id, 2).is_err());
        let back = host.undo_turn(&id, 1).unwrap();
        assert_eq!(back.len(), 2);
        assert!(!root.join("notes.txt").exists());
        assert!(!root.join("Built.class").exists());
        assert!(root.join("keep.txt").exists());
        assert!(host.changes(&id).unwrap()[0].undone);
        assert!(
            host.undo_turn(&id, 1)
                .unwrap_err()
                .contains("no turn to undo")
        );
        host.stop(&id).unwrap();
    }

    #[test]
    fn an_edit_request_carries_its_diff_and_a_repeat_of_a_refusal_is_marked() {
        if !hostable() {
            return;
        }
        let root = workspace();
        std::fs::write(root.join("notes.txt"), "hello\n").unwrap();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "edit-twice").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::WaitingForApproval, "{s:?}");
        let p = &s.pending_approvals[0];
        assert_eq!(
            p.diffs,
            vec![ProposedDiff {
                path: "notes.txt".into(),
                old_text: Some("hello\n".into()),
                new_text: "hello world\n".into(),
                cut: false,
            }]
        );
        assert_eq!(p.similar_refused, None);
        host.respond(&id, p.request, Choice::Option("reject".into()))
            .unwrap();
        let s = settled(&host, &id);
        let p = &s.pending_approvals[0];
        assert_eq!(p.similar_refused, Some(1), "{p:?}");
        host.respond(&id, p.request, Choice::Option("reject".into()))
            .unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::Idle, "{s:?}");
        // A refused edit is no change (IMP-0549).
        assert!(host.changes(&id).unwrap()[0].files.is_empty());
        assert_eq!(
            std::fs::read_to_string(root.join("notes.txt")).unwrap(),
            "hello\n"
        );
        host.stop(&id).unwrap();
    }

    #[test]
    fn config_bounds_and_credentials_are_refused() {
        let mut c = HostConfig::default();
        c.agent.push(fake_agent());
        assert_eq!(c.check(), Ok(()));
        c.agent[0].env = vec!["GITHUB_TOKEN".into()];
        assert!(c.check().unwrap_err().contains("looks like a credential"));
        c.agent[0].env = vec!["ANTHROPIC_API_KEY".into()];
        assert!(c.check().is_err());
        c.agent[0].env = vec!["NODE_OPTIONS".into()];
        assert_eq!(c.check(), Ok(()));
        // v5.7 behaviour 45: the opt-out names agents of the file only.
        assert!(c.passes_shared_config(&c.agent[0].id));
        c.no_shared_config = vec![c.agent[0].id.clone()];
        assert_eq!(c.check(), Ok(()));
        assert!(!c.passes_shared_config(&c.agent[0].id));
        c.no_shared_config = vec!["other".into()];
        assert!(
            c.check()
                .unwrap_err()
                .contains("`no_shared_config` names `other`")
        );
        c.no_shared_config.clear();
        c.agent[0].command = PathBuf::from("sh");
        assert!(c.check().unwrap_err().contains("absolute"));
        c.agent[0].command = PathBuf::from("/bin/sh");
        c.max_agents = 9;
        assert!(c.check().is_err());
        c.max_agents = 2;
        c.agent.push(fake_agent());
        assert!(c.check().unwrap_err().contains("twice"));
    }

    #[test]
    fn a_config_inside_the_workspace_is_ignored() {
        let root = workspace();
        let file = root.join(HOST_FILE);
        std::fs::write(&file, "[[agent]]\nid = \"x\"\ncommand = \"/bin/sh\"\n").unwrap();
        let loaded = load_host_config(&file, &root);
        assert!(loaded.problem.unwrap().contains("inside the workspace"));
        assert!(loaded.config.agent.is_empty());
        let outside = root.with_extension(HOST_FILE);
        std::fs::write(&outside, "[[agent]]\nid = \"x\"\ncommand = \"/bin/sh\"\n").unwrap();
        let loaded = load_host_config(&outside, &root);
        assert_eq!(loaded.problem, None);
        assert_eq!(loaded.config.agent.len(), 1);
        std::fs::write(&outside, "surprise = 1\n").unwrap();
        assert!(load_host_config(&outside, &root).problem.is_some());
    }

    #[test]
    fn the_plan_passes_only_allowlisted_environment_names() {
        let root = workspace();
        let mut def = fake_agent();
        def.env = vec!["NODE_OPTIONS".into()];
        let env = |n: &str| match n {
            "PATH" => Some(OsString::from("/usr/bin")),
            "NODE_OPTIONS" => Some(OsString::from("--x")),
            "AWS_SECRET_ACCESS_KEY" | "OPENAI_API_KEY" => Some(OsString::from("s3cr3t")),
            _ => None,
        };
        let p = plan(&def, &root, env).unwrap();
        assert_eq!(p.env_names(), vec!["PATH", "NODE_OPTIONS"]);
        assert_eq!(p.cwd, canon(&root));
        // The sandbox: the workspace is the write root, the script's folder a read root (v4
        // behaviour 38), `/bin` of `/bin/sh` is a system location, no hosts.
        assert_eq!(p.sandbox.write, vec![canon(&root)]);
        let fixtures = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"));
        assert!(p.sandbox.read.contains(&fixtures), "{:?}", p.sandbox);
        assert!(!p.sandbox.read.contains(&PathBuf::from("/bin")));
        assert!(p.sandbox.hosts.is_empty());
        def.command = PathBuf::from("/no/such/agent");
        assert!(
            plan(&def, &root, env)
                .unwrap_err()
                .contains("does not exist")
        );
    }

    /// `SPEC-0348` v4 AK-13: `[agent.sandbox]` must name absolute paths within the bounds; a start
    /// whose sandbox cannot be applied is refused with the reason and nothing runs, and the dry
    /// run's report names the problem.
    #[test]
    fn an_agent_whose_sandbox_cannot_be_applied_is_not_started() {
        let parsed: HostConfig = toml::from_str(
            "[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n[agent.sandbox]\nread = [\"rel\"]\n",
        )
        .unwrap();
        assert!(parsed.check().unwrap_err().contains("must be absolute"));
        let unknown = toml::from_str::<HostConfig>(
            "[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n[agent.sandbox]\noff = true\n",
        );
        assert!(unknown.is_err(), "no key switches the sandbox off");

        let root = workspace();
        let host = AgentHost::new(&root);
        let mut def = fake_agent();
        let marker = root.join("ran");
        def.args = vec!["-c".into(), format!("touch {}", marker.display())];
        def.sandbox.read = vec![root.join("missing")];
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let report = sandbox_report(&p);
        assert_eq!(report.problems.len(), 1, "{report:?}");
        let err = host.start(&def, p, 2).unwrap_err();
        assert!(err.contains("is not started"), "{err}");
        if sandbox_ready().is_ok() {
            assert!(err.contains("missing"), "the problem is named: {err}");
        }
        if let Some(home) = std::env::var_os("HOME") {
            def.sandbox.read = Vec::new();
            def.sandbox.write = vec![PathBuf::from(home)];
            let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
            assert!(!sandbox_report(&p).problems.is_empty());
            assert!(
                host.start(&def, p, 2)
                    .unwrap_err()
                    .contains("is not started")
            );
        }
        if let Err(why) = sandbox_ready() {
            let p = plan(&fake_agent(), &root, |n| std::env::var_os(n)).unwrap();
            assert!(!sandbox_report(&p).ready);
            let err = host.start(&fake_agent(), p, 2).unwrap_err();
            assert!(
                err.contains(&why) && err.contains("never run without it"),
                "{err}"
            );
        }
        assert!(host.list().is_empty());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!marker.exists(), "nothing ran");
    }

    /// `SPEC-0348` v5.4 AK-17: `keychain` in `[agent.sandbox]` is off unless the person writes
    /// `true`; any other value is a problem of the file; the plan and the dry run carry it; on
    /// macOS the agent starts with the warning in its start entry and the key in its sandbox's
    /// summary, on every other system the start is refused naming the key (`SPEC-0347` v3.7
    /// behaviour 9b). The fake agent never touches the keychain.
    #[test]
    fn keychain_is_the_persons_opt_in_and_warned() {
        let base = "[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n[agent.sandbox]\n";
        let off: HostConfig = toml::from_str(base).unwrap();
        assert!(!off.agent[0].sandbox.keychain);
        assert!(!toml::to_string(&off).unwrap().contains("keychain"));
        let on: HostConfig = toml::from_str(&format!("{base}keychain = true\n")).unwrap();
        assert!(on.agent[0].sandbox.keychain && !on.agent[0].sandbox.is_empty());
        on.check().unwrap();
        for bad in ["\"yes\"", "1", "\"true\"", "[true]"] {
            assert!(
                toml::from_str::<HostConfig>(&format!("{base}keychain = {bad}\n")).is_err(),
                "{bad}"
            );
        }
        let root = workspace();
        let mut def = fake_agent();
        def.sandbox.keychain = true;
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        assert!(p.sandbox.keychain);
        assert!(sandbox_report(&p).policy.keychain);
        let host = AgentHost::new(&root);
        if sandbox_ready().is_ok() {
            match host.start(&def, p, 2) {
                Ok(id) => {
                    let s = settled(&host, &id);
                    assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
                    assert!(s.sandbox.unwrap().keychain);
                    let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
                    assert!(
                        entries.iter().any(|e| e.kind == "host"
                            && e.text
                                .contains("network: none; may read your login keychain")),
                        "{entries:?}"
                    );
                    host.stop(&id).unwrap();
                }
                Err(err) => {
                    assert_ne!(
                        ferris_idea_sandbox::Mechanism::current(),
                        ferris_idea_sandbox::Mechanism::MacosSeatbelt,
                        "{err}"
                    );
                    assert!(
                        err.contains(ferris_idea_sandbox::KEYCHAIN_ONLY_MACOS),
                        "{err}"
                    );
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `SPEC-0348` v5.1 AK-15: `listen_loopback` in `[agent.sandbox]` is off unless the person
    /// writes `true`; any other value is a problem of the file; the plan and the dry run carry it,
    /// and the start's output entry says the agent listens on loopback; v5.2 on Linux too, where
    /// only a missing namespaces layer refuses the start, naming the key (`SPEC-0347` v3.5
    /// behaviour 9a).
    #[test]
    fn listen_loopback_is_the_persons_opt_in_and_reported() {
        let base = "[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n[agent.sandbox]\n";
        let off: HostConfig = toml::from_str(base).unwrap();
        assert!(!off.agent[0].sandbox.listen_loopback);
        assert!(off.agent[0].sandbox.is_empty());
        let on: HostConfig = toml::from_str(&format!("{base}listen_loopback = true\n")).unwrap();
        assert!(on.agent[0].sandbox.listen_loopback);
        assert!(!on.agent[0].sandbox.is_empty());
        on.check().unwrap();
        for bad in ["\"yes\"", "1", "\"true\"", "[true]"] {
            assert!(
                toml::from_str::<HostConfig>(&format!("{base}listen_loopback = {bad}\n")).is_err(),
                "{bad}"
            );
        }
        assert!(toml::from_str::<HostConfig>(&format!("{base}listen = true\n")).is_err());
        // Written back only when set, so a file the host writes never gains the key.
        assert!(!toml::to_string(&off).unwrap().contains("listen_loopback"));

        let mut summary = ferris_idea_sandbox::Summary {
            mechanism: ferris_idea_sandbox::Mechanism::MacosSeatbelt,
            read: vec![],
            write: vec![],
            hosts: vec![],
            proxy_port: None,
            listen_loopback: false,
            keychain: false,
            unix_socket: None,
            connect_socket: false,
            decisions: vec![],
            layers: None,
        };
        assert_eq!(network_words(&summary), "none");
        summary.listen_loopback = true;
        assert_eq!(network_words(&summary), "none; listens on loopback");
        summary.hosts = vec!["api.example.com:443".into()];
        assert_eq!(
            network_words(&summary),
            "api.example.com:443; listens on loopback"
        );
        summary.keychain = true;
        assert_eq!(
            network_words(&summary),
            "api.example.com:443; listens on loopback; may read your login keychain"
        );

        let root = workspace();
        let mut def = fake_agent();
        def.sandbox.listen_loopback = true;
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        assert!(p.sandbox.listen_loopback);
        let report = sandbox_report(&p);
        assert!(report.policy.listen_loopback, "{report:?}");
        let host = AgentHost::new(&root);
        let mechanism = ferris_idea_sandbox::Mechanism::current();
        if sandbox_ready().is_ok() {
            // v5.2: on Linux the agent listens inside its sandbox; only a missing namespaces
            // layer refuses the start, naming the key (SPEC-0347 v3.5 behaviour 8d).
            match host.start(&def, p, 2) {
                Ok(id) => {
                    let s = settled(&host, &id);
                    assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
                    assert!(s.sandbox.unwrap().listen_loopback);
                    let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
                    assert!(
                        entries.iter().any(|e| e.kind == "host"
                            && e.text.contains("network: none; listens on loopback")),
                        "{entries:?}"
                    );
                    host.stop(&id).unwrap();
                }
                Err(err) => {
                    assert_ne!(
                        mechanism,
                        ferris_idea_sandbox::Mechanism::MacosSeatbelt,
                        "{err}"
                    );
                    assert!(err.contains("listen_loopback"), "{err}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `SPEC-0348` v4 AK-12 (macOS: the Seatbelt sandbox with the allowlist proxy): a hosted agent
    /// writes its workspace and its private temporary folder and nothing else, reads nothing
    /// outside its roots, has no direct network and reaches through the proxy only the listed
    /// host; the snapshot shows the sandbox with the proxy's decisions, and the temporary folder
    /// goes with the agent.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_hosted_agent_cannot_write_outside_its_workspace_or_reach_unlisted_hosts() {
        use std::net::TcpListener;
        let root = workspace();
        let elsewhere = workspace();
        let outside = elsewhere.join("escaped.txt");
        let secret = elsewhere.join("secret.txt");
        std::fs::write(&secret, "s3cr3t").unwrap();
        let allowed = TcpListener::bind("127.0.0.1:0").unwrap();
        let blocked = TcpListener::bind("127.0.0.1:0").unwrap();
        blocked.set_nonblocking(true).unwrap();
        let (ap, bp) = (
            allowed.local_addr().unwrap().port(),
            blocked.local_addr().unwrap().port(),
        );
        std::thread::spawn(move || {
            if let Some(Ok(mut s)) = allowed.incoming().next() {
                let mut head = Vec::new();
                let mut b = [0u8; 512];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut b) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => head.extend_from_slice(&b[..n]),
                    }
                }
                let _ = s.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
        });
        let mut def = fake_agent();
        def.args = vec![format!(
            "{}/tests/fixtures/fake-acp-sandbox.sh",
            env!("CARGO_MANIFEST_DIR")
        )];
        def.sandbox.hosts = vec![format!("127.0.0.1:{ap}")];
        let host = AgentHost::new(&root);
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let report = sandbox_report(&p);
        assert!(report.ready && report.problems.is_empty(), "{report:?}");
        let id = host.start(&def, p, 2).unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
        let sb = s.sandbox.clone().unwrap();
        assert_eq!(sb.mechanism, ferris_idea_sandbox::Mechanism::MacosSeatbelt);
        assert!(sb.proxy_port.is_some());
        assert_eq!(sb.hosts, vec![format!("127.0.0.1:{ap}")]);
        let tmp = sb
            .write
            .iter()
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("ferris-idea-agent-fake-"))
            })
            .cloned()
            .expect("a private temporary folder");
        assert!(tmp.is_dir());
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        assert!(
            entries
                .iter()
                .any(|e| e.kind == "host" && e.text.contains("inside the sandbox (macos-seatbelt")),
            "{entries:?}"
        );
        host.prompt(
            &id,
            &format!("probe {} {} {ap} {bp}", outside.display(), secret.display()),
        )
        .unwrap();
        let s = host
            .wait(&id, Duration::from_secs(30), |s| {
                s.state != AgentState::Working
            })
            .unwrap();
        assert_eq!(s.state, AgentState::Idle, "{s:?}");
        assert_eq!(
            messages(&host, &id),
            "inside=ok tmp=ok outside=denied read=denied direct=denied allowed=ok blocked=denied"
        );
        assert!(root.join("inside.txt").is_file());
        assert!(tmp.join("scratch.txt").is_file());
        assert!(!outside.exists());
        assert!(
            matches!(blocked.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
            "nothing reached the unlisted listener"
        );
        let decisions = host.snapshot(&id).unwrap().sandbox.unwrap().decisions;
        assert!(
            decisions
                .iter()
                .any(|d| d.allowed && d.destination == format!("127.0.0.1:{ap}")),
            "{decisions:?}"
        );
        assert!(
            decisions
                .iter()
                .any(|d| !d.allowed && d.destination == format!("127.0.0.1:{bp}")),
            "{decisions:?}"
        );
        assert_eq!(host.stop(&id).unwrap().state, AgentState::Done);
        let deadline = Instant::now() + Duration::from_secs(5);
        while tmp.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!tmp.exists(), "the temporary folder goes with the agent");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }

    #[test]
    fn a_turn_goes_from_waiting_for_input_through_working_to_idle() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "hello").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::Idle, "{s:?}");
        assert_eq!(s.turns, 1);
        assert_eq!(s.last_stop_reason.as_deref(), Some("end_turn"));
        assert!(messages(&host, &id).contains("echo: hello"));
        // The child never sees the test process's own variables: one this process has and the
        // host does not pass. Not one a runner may leave out (`CARGO_MANIFEST_DIR` is set by
        // `cargo test` only, not when the test program runs by itself).
        let passed = plan(&fake_agent(), &root, |n| std::env::var_os(n)).unwrap();
        let passed = passed.env_names();
        let own = std::env::vars_os()
            .filter_map(|(k, _)| k.into_string().ok())
            .find(|k| {
                k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && k.bytes().next().is_some_and(|b| !b.is_ascii_digit())
                    && !DEFAULT_ENV.contains(&k.as_str())
                    && !passed.contains(&k.as_str())
                    && k != "BROWSER"
                    && !k.starts_with("GIT_")
                    && session_env::passes(k)
            })
            .expect("the test process has a variable the host does not pass");
        host.prompt(&id, &format!("env-of {own}")).unwrap();
        settled(&host, &id);
        assert!(
            messages(&host, &id).contains(&format!("{own}=unset")),
            "{}",
            messages(&host, &id)
        );
        let s = host.stop(&id).unwrap();
        assert_eq!(s.state, AgentState::Done, "{s:?}");
        assert!(s.exited);
    }

    /// `SPEC-0348` v5.9 AK-14: `env_from_vault` is checked as a problem of the file; the host
    /// starts such an agent only with a value for each of its names, which reach the process and
    /// no output entry of the host; a start or resume without them runs nothing.
    #[test]
    fn an_agent_with_vault_values_starts_only_with_them() {
        let handle = "vlt_abcdefghijklmnopqrstuvwxyz";
        let parsed: HostConfig = toml::from_str(&format!(
            "[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n[agent.env_from_vault]\nAPI_TOKEN = \"{handle}\"\n"
        ))
        .unwrap();
        assert_eq!(parsed.check(), Ok(()));
        let mut c = HostConfig::default();
        c.agent.push(fake_agent());
        for (name, value, problem) in [
            ("PATH", handle, "set by the host itself"),
            ("BROWSER", handle, "set by the host itself"),
            ("NODE_OPTIONS", handle, "set by the host itself"),
            ("2X", handle, "no environment variable name"),
            ("API_TOKEN", "vlt_short", "no vault handle"),
        ] {
            c.agent[0].env = vec!["NODE_OPTIONS".into()];
            c.agent[0].env_from_vault = [(name.to_owned(), value.to_owned())].into();
            assert!(c.check().unwrap_err().contains(problem), "{name}");
        }
        c.agent[0].env_from_vault = (0..17).map(|i| (format!("V{i}"), handle.into())).collect();
        assert!(c.check().unwrap_err().contains("at most 16"));

        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let mut def = fake_agent();
        def.env_from_vault = [("API_TOKEN".to_owned(), handle.to_owned())].into();
        let value = "dummy-hosted-vault-value-42";
        // Without the values (the Agents tab, a scheduled run, the watchdog): nothing starts.
        let bare = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let refused = host.start(&def, bare.clone(), 2).unwrap_err();
        assert!(
            refused.contains("API_TOKEN") && refused.contains("ask nobody"),
            "{refused}"
        );
        let refused = host.resume(&def, bare, 2, "fake-7", "s1").unwrap_err();
        assert!(refused.contains("env_from_vault"), "{refused}");
        assert!(host.list().is_empty(), "nothing was started");
        // Values for a definition that names none are refused as well.
        let mut stray = plan(&fake_agent(), &root, |n| std::env::var_os(n)).unwrap();
        stray.vault_env.insert("API_TOKEN", value).unwrap();
        assert!(host.start(&fake_agent(), stray, 2).is_err());

        let mut p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        p.vault_env.insert("API_TOKEN", value).unwrap();
        assert!(
            !format!("{p:?}").contains(value),
            "the plan never prints a value"
        );
        let id = host.start(&def, p, 2).unwrap();
        assert_eq!(settled(&host, &id).state, AgentState::WaitingForInput);
        host.prompt(&id, "vault-env").unwrap();
        settled(&host, &id);
        // The core hands the value to the process; masking it is the MCP server's and the
        // window's (`mask_secrets`), tested there.
        assert!(
            messages(&host, &id).contains(&format!("got {value}")),
            "{}",
            messages(&host, &id)
        );
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        let said: Vec<&str> = entries
            .iter()
            .filter(|e| e.kind == "host")
            .map(|e| e.text.as_str())
            .collect();
        assert!(
            said.iter()
                .any(|t| t.starts_with("values from the vault") && t.ends_with("API_TOKEN")),
            "{said:?}"
        );
        assert!(!said.iter().any(|t| t.contains(value)), "{said:?}");
        host.stop(&id).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `SPEC-0357` v5.4 behaviour 2a: while Use AI features is off nothing starts (reason
    /// `ai_off`); switching it off tells the running agent's transcript and stops it; on again,
    /// agents start.
    #[test]
    fn use_ai_features_off_stops_and_refuses_agents() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = Arc::new(AgentHost::new(&root));
        let id = started(&host, &root);
        assert!(host.set_ai_features(true).is_empty(), "on stays on");
        assert_eq!(host.set_ai_features(false), vec![id.clone()]);
        let s = host
            .wait(&id, Duration::from_secs(10), |s| s.exited)
            .unwrap();
        assert!(s.exited, "{s:?}");
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        assert!(
            entries.iter().any(|e| e.text == AI_OFF_STOPPED),
            "the transcript says why: {entries:?}"
        );
        assert!(host.set_ai_features(false).is_empty(), "off once");
        let def = fake_agent();
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let err = host.start(&def, p, 2).unwrap_err();
        assert!(err.starts_with("ai_off: "), "{err}");
        assert_eq!(host.running(), 0);
        host.set_ai_features(true);
        let again = started(&host, &root);
        host.stop(&again).unwrap();
    }

    /// `SPEC-0386` v2 AK-15: the organisation's switch refuses every start while the person's is
    /// on, and switching the person's on again does not lift it.
    #[cfg(unix)]
    #[test]
    fn the_organisation_switch_is_above_the_persons() {
        let root = workspace();
        let host = Arc::new(AgentHost::new(&root));
        assert!(host.switch_off_for_organisation("acme").is_empty());
        assert!(host.set_ai_features(true).is_empty());
        let def = fake_agent();
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let err = host.start(&def, p, 2).unwrap_err();
        assert_eq!(err, "ai_off: AI is switched off for organisation acme");
        assert!(!host.ai_off(), "the person's own switch is unchanged");
        assert_eq!(host.running(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Hand test 221 finding b: Stop ends the turn as Stopped, which lasts until the next
    /// prompt (`SPEC-0363` behaviour 56).
    #[test]
    fn a_stopped_turn_stays_stopped_until_the_next_prompt() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "needs-approval").unwrap();
        assert_eq!(settled(&host, &id).state, AgentState::WaitingForApproval);
        host.cancel(&id).unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::Idle, "{s:?}");
        assert_eq!(s.last_stop_reason.as_deref(), Some("cancelled"));
        assert_eq!(
            crate::ai_sessions::host_status(&s).0,
            crate::ai_sessions::Status::Stopped
        );
        host.prompt(&id, "hello").unwrap();
        let s = settled(&host, &id);
        assert_eq!(
            crate::ai_sessions::host_status(&s).0,
            crate::ai_sessions::Status::Ready,
            "{s:?}"
        );
        host.stop(&id).unwrap();
    }

    /// Hand test 221 finding a: a question through the agent's own tool, with its options
    /// after it, waits for the person's answer (Needs input).
    #[test]
    fn a_question_through_the_agents_tool_needs_input() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "ask-question").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
        assert_eq!(s.detail, "the agent asks you");
        assert_eq!(
            crate::ai_sessions::host_status(&s).0,
            crate::ai_sessions::Status::NeedsInput
        );
        host.stop(&id).unwrap();
    }

    /// A question followed by the answers it offers still ends with a question; a list that
    /// is no answer of one does not.
    #[test]
    fn a_question_with_options_after_it_is_a_question() {
        let mut f = Facts::default();
        let turn = |f: &mut Facts, text: &str| {
            f.push("prompt", "p");
            f.push("message", text);
        };
        for asks in [
            "Which file name do you want?",
            "\nWhich file name do you want?\n- [1] a.txt\n- [2] b.txt\n",
            "Which one?\n1. a.txt\n2) b.txt",
            "Pick:\n- Shall I use a.txt?",
        ] {
            turn(&mut f, asks);
            assert!(f.ends_with_question(), "{asks:?}");
        }
        for done in [
            "Done.\n- [x] a.txt",
            "Created:\n- a.txt\n- b.txt",
            "Why? Because.",
        ] {
            turn(&mut f, done);
            assert!(!f.ends_with_question(), "{done:?}");
        }
        assert!(is_option_line("- [1] a.txt"));
        assert!(is_option_line("(b) no"));
        assert!(is_option_line("12. twelve"));
        assert!(!is_option_line("Which file?"));
        assert!(!is_option_line("3.5 is the version"));
    }

    #[test]
    fn a_permission_request_waits_for_an_answer_and_never_allows_always() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "needs-approval").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::WaitingForApproval, "{s:?}");
        let p = &s.pending_approvals[0];
        assert_eq!(p.title, "Write notes.txt");
        // Nothing happens on its own.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            host.snapshot(&id).unwrap().state,
            AgentState::WaitingForApproval
        );
        assert!(
            s.notices
                .iter()
                .any(|n| n.state == AgentState::WaitingForApproval)
        );
        let refused = host
            .respond(&id, p.request, Choice::Option("always".into()))
            .unwrap_err();
        assert!(refused.contains("standing approval"));
        assert!(
            host.respond(&id, p.request, Choice::Option("nope".into()))
                .is_err()
        );
        host.respond(&id, p.request, Choice::Option("allow".into()))
            .unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::Idle, "{s:?}");
        assert!(messages(&host, &id).contains("approved"));
        host.stop(&id).unwrap();
    }

    #[test]
    fn stopping_cancels_a_waiting_request_and_ends_done() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "needs-approval").unwrap();
        assert_eq!(settled(&host, &id).state, AgentState::WaitingForApproval);
        let s = host.stop(&id).unwrap();
        assert_eq!(s.state, AgentState::Done, "{s:?}");
        assert!(s.pending_approvals.is_empty());
    }

    #[test]
    fn short_turns_garbage_refused_capabilities_and_crashes_have_their_states() {
        if !hostable() {
            return;
        }
        let root = workspace();
        let host = AgentHost::new(&root);
        let id = started(&host, &root);
        host.prompt(&id, "max-tokens").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
        assert!(s.detail.contains("token limit"));
        // A file system request is refused with "method not found".
        host.prompt(&id, "fs").unwrap();
        settled(&host, &id);
        assert!(
            messages(&host, &id).contains("fs-refused"),
            "{}",
            messages(&host, &id)
        );
        // A line that is no JSON-RPC leaves the state unknown, never idle.
        host.prompt(&id, "garbage").unwrap();
        let s = settled(&host, &id);
        assert_eq!(s.state, AgentState::Unknown, "{s:?}");
        assert!(host.prompt(&id, "hello").is_err());
        // A crash fails.
        let id2 = started(&host, &root);
        host.prompt(&id2, "crash").unwrap();
        let s = host
            .wait(&id2, Duration::from_secs(10), |s| s.exited)
            .unwrap();
        assert_eq!(s.state, AgentState::Failed, "{s:?}");
        assert_eq!(s.exit_code, Some(3));
        // At most max_agents run at once.
        let def = fake_agent();
        let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let id3 = host.start(&def, p.clone(), 2).unwrap();
        assert!(host.start(&def, p, 2).unwrap_err().contains("stop one"));
        host.stop(&id).unwrap();
        host.stop(&id3).unwrap();
    }

    #[test]
    fn a_long_line_is_dropped_and_lines_are_split() {
        let mut r = std::io::Cursor::new(b"abc\ndefghij\nxy".to_vec());
        assert_eq!(read_line(&mut r, 5).unwrap(), Some(Some(b"abc".to_vec())));
        assert_eq!(read_line(&mut r, 5).unwrap(), Some(None));
        assert_eq!(read_line(&mut r, 5).unwrap(), Some(Some(b"xy".to_vec())));
        assert_eq!(read_line(&mut r, 5).unwrap(), None);
    }
}
