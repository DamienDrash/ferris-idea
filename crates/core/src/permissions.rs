//! What AI agents may do in a workspace beyond reading (`SPEC-0053`).
//!
//! Grants live in the user's own settings folder, never in the workspace, so a cloned project cannot
//! grant itself the right to run code (IMP-0028).

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Name of the grant file inside the user's Ferris IDEA settings folder.
pub const GRANT_FILE: &str = "agent-permissions.toml";
/// Log of everything agents ran, relative to the workspace root.
pub const AGENT_LOG: &str = ".ferris-idea/agent-log.jsonl";

/// A right an agent can be given (behaviour 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grant {
    /// Start programs: run configurations and commands.
    Run,
    /// Send HTTP requests.
    Http,
    /// Start debug sessions.
    Debug,
    /// Fetch, pull and push Git remotes.
    Remote,
    /// Reach SSH hosts: browse, read and write files there (`SPEC-0121`); running commands there
    /// also needs `run`.
    Ssh,
    /// Trust the project, so its code may run (`SPEC-0278` behaviour 13).
    Trust,
    /// Create, change, move or delete files of the workspace (`SPEC-0053` v4 behaviour 6).
    Write,
    /// Change the repository or the working tree through version control: commit, branch, switch,
    /// merge, stash, cherry-pick, rebase, resolve, pull, push (`SPEC-0053` v4 behaviour 6).
    #[serde(rename = "vcs-write")]
    VcsWrite,
    /// Rewrite Git history: rebase, reset, change or drop commits, delete a branch, undo more
    /// than one's own newest unpushed work (`SPEC-0053` v16 behaviour 6). Off by default, asked
    /// in addition to `vcs-write`, which does not include it.
    #[serde(rename = "vcs-history")]
    VcsHistory,
    /// Quit the window while work is unsaved or running (`SPEC-0261` v2 behaviour 8).
    Quit,
    /// Read the window's terminal tabs, masked (`SPEC-0313` behaviour 9).
    #[serde(rename = "terminal-read")]
    TerminalRead,
    /// Forward a port of a remote project's host to this computer's loopback (`SPEC-0318`
    /// behaviour 30).
    Ports,
    /// Operate the Ferris IDEA window through the UI driver (`SPEC-0319` behaviour 34); each action
    /// also needs the rights of its effects.
    Ui,
    /// Read the text of files whose names commonly hold secrets (`.env`, keys, credential files,
    /// `http-client.private.env.json`) and see the private values of the HTTP client unmasked
    /// (`SPEC-0053` v6 behaviour 10).
    #[serde(rename = "secret-read")]
    SecretRead,
    /// Change the user's own Ferris IDEA settings, which hold for every project: IDE settings,
    /// keymap, theme, plugin grants (`SPEC-0053` v8 behaviour 12).
    Settings,
    /// Read the folders of the other projects the user opened recently, which lie outside the
    /// workspace (`SPEC-0094` v9 behaviour 23).
    #[serde(rename = "recent-projects")]
    RecentProjects,
    /// Start, prompt and stop the agents the user configured for the agent host, read their
    /// output and answer their permission requests (`SPEC-0348` behaviour 18).
    Agents,
    /// Store, generate, list and remove entries of the internal vault (`SPEC-0353` behaviour 22);
    /// never read a value. Each use of an entry still needs the person's approval in the window.
    Vault,
    /// Create tickets, comment on them, edit and move them along (`SPEC-0352` behaviour 18);
    /// closing, cancelling, priority and other people's text also need a person's confirmation
    /// for each call (behaviour 19).
    #[serde(rename = "ticket-write")]
    TicketWrite,
    /// Read the main cockpit values of the other projects of the person's portfolio, each named
    /// by its folder (`SPEC-0351` v7 behaviour 40, `SPEC-0053` v14). Off by default.
    Portfolio,
    /// Read the records of a server's audit log, which name people and source addresses
    /// (`SPEC-0385` behaviour 49). Off by default.
    #[serde(rename = "audit-read")]
    AuditRead,
}

impl Grant {
    /// Every right, as the table of the rights lists them (`SPEC-0388` behaviours 54 and 56).
    pub const ALL: [Grant; 21] = [
        Grant::Write,
        Grant::VcsWrite,
        Grant::VcsHistory,
        Grant::Trust,
        Grant::SecretRead,
        Grant::Run,
        Grant::Debug,
        Grant::TerminalRead,
        Grant::Http,
        Grant::Remote,
        Grant::Ssh,
        Grant::Ports,
        Grant::Ui,
        Grant::Settings,
        Grant::Quit,
        Grant::Agents,
        Grant::RecentProjects,
        Grant::Vault,
        Grant::TicketWrite,
        Grant::Portfolio,
        Grant::AuditRead,
    ];

    /// Name as written in the grant file.
    pub fn name(self) -> &'static str {
        match self {
            Grant::Run => "run",
            Grant::Http => "http",
            Grant::Debug => "debug",
            Grant::Remote => "remote",
            Grant::Ssh => "ssh",
            Grant::Trust => "trust",
            Grant::Write => "write",
            Grant::VcsWrite => "vcs-write",
            Grant::VcsHistory => "vcs-history",
            Grant::Quit => "quit",
            Grant::TerminalRead => "terminal-read",
            Grant::Ports => "ports",
            Grant::Ui => "ui",
            Grant::SecretRead => "secret-read",
            Grant::Settings => "settings",
            Grant::RecentProjects => "recent-projects",
            Grant::Agents => "agents",
            Grant::Vault => "vault",
            Grant::TicketWrite => "ticket-write",
            Grant::Portfolio => "portfolio",
            Grant::AuditRead => "audit-read",
        }
    }

    /// Its plain English name (`SPEC-0388` behaviour 55). The window shows the message
    /// `rights-name-…`, which says the same; a right without a name does not build.
    pub const fn plain_name(self) -> &'static str {
        match self {
            Grant::Write => "Change files",
            Grant::VcsWrite => "Change the repository",
            Grant::VcsHistory => "Rewrite Git history",
            Grant::Trust => "Trust the project",
            Grant::SecretRead => "Read secret files",
            Grant::Run => "Start programs",
            Grant::Debug => "Debug",
            Grant::TerminalRead => "Read the terminal",
            Grant::Http => "Send HTTP requests",
            Grant::Remote => "Use Git remotes",
            Grant::Ssh => "Reach SSH hosts",
            Grant::Ports => "Forward ports",
            Grant::Ui => "Operate the window",
            Grant::Settings => "Change your settings",
            Grant::Quit => "Quit",
            Grant::Agents => "Drive other agents",
            Grant::RecentProjects => "Read recent projects",
            Grant::Vault => "Store credentials",
            Grant::TicketWrite => "Change tickets",
            Grant::Portfolio => "Read the portfolio",
            Grant::AuditRead => "Read the audit log",
        }
    }

    /// Whether the right lets an agent reach what matters beyond files and reading (`SPEC-0388`
    /// behaviour 59).
    pub fn lowers_security(self) -> bool {
        use Grant::*;
        matches!(
            self,
            Trust
                | SecretRead
                | Ui
                | Settings
                | Agents
                | Run
                | VcsWrite
                | VcsHistory
                | Remote
                | Ssh
                | AuditRead
        )
    }

    /// What the right allows, in words for the question in the window and refusals.
    pub fn meaning(self) -> &'static str {
        match self {
            Grant::Run => "start programs: run configurations and commands",
            Grant::Http => "send HTTP requests",
            Grant::Debug => "start debug sessions",
            Grant::Remote => "fetch, pull and push Git remotes",
            Grant::Ssh => "reach SSH hosts and their files",
            Grant::Trust => "trust the project, so its code may run",
            Grant::Write => "create, change, move or delete files of the workspace",
            Grant::VcsWrite => {
                "change the repository: commit, branch, switch, merge, stash, rebase, pull, push"
            }
            Grant::VcsHistory => {
                "rewrite Git history: rebase, reset, change or drop commits, delete branches, undo pushed or older work"
            }
            Grant::Quit => "quit Ferris IDEA or close a project's window",
            Grant::TerminalRead => "read the output of the terminal tabs, with secrets masked",
            Grant::Ports => "forward ports of a remote project's host to this computer's loopback",
            Grant::Ui => {
                "operate the Ferris IDEA window: read its interface, click, type and press keys in it"
            }
            Grant::SecretRead => {
                "read files that commonly hold secrets (.env, keys, credentials) and the private values of the HTTP client"
            }
            Grant::Settings => {
                "change your own Ferris IDEA settings, which hold for every project: IDE settings, keymap, theme, plugin grants"
            }
            Grant::RecentProjects => {
                "read the folders of the other projects you opened recently in Ferris IDEA"
            }
            Grant::Agents => {
                "start the agents you configured for Ferris IDEA's agent host, send them prompts, read their output, answer their permission requests and stop them"
            }
            Grant::Vault => {
                "store and generate credentials in Ferris IDEA's vault and list or remove its entries, never read a value; each use is approved by you"
            }
            Grant::TicketWrite => {
                "create tickets, comment on them and move them along; closing, cancelling, priority and other people's text still need your confirmation each time"
            }
            Grant::AuditRead => {
                "read the records of this server's audit log, which name people and the addresses they came from"
            }
            Grant::Portfolio => {
                "read the main cockpit values of every project of your portfolio, named by folder, never by path"
            }
        }
    }
}

/// The rights in effect in several projects (`SPEC-0388` behaviour 54).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RightsByProject {
    /// Each project once, with what agents hold there.
    pub projects: Vec<(PathBuf, BTreeSet<Grant>)>,
    /// Why the grant file cannot be read.
    pub problem: Option<String>,
}

/// The rights agents hold in the projects `first`, then in the others of `file` that hold one, then
/// in the `recent` ones, then in the rest of the file. A grant file inside a project counts for
/// nothing there.
pub fn rights_by_project(file: &Path, first: &[PathBuf], recent: &[PathBuf]) -> RightsByProject {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (named, problem) = match all_agent_permissions(file) {
        Ok(all) => (all, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let (with, without): (Vec<_>, Vec<_>) = named.into_iter().partition(|(_, r)| !r.is_empty());
    let mut paths: Vec<PathBuf> = Vec::new();
    for p in (first.iter().map(|p| canon(p)))
        .chain(with.into_iter().map(|(p, _)| p))
        .chain(recent.iter().map(|p| canon(p)))
        .chain(without.into_iter().map(|(p, _)| p))
    {
        if !paths.contains(&p) {
            paths.push(p);
        }
    }
    let projects = (paths.into_iter())
        .map(|p| (load_agent_permissions(file, &p).allow, p))
        .map(|(held, p)| (p, held))
        .collect();
    RightsByProject { projects, problem }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantFile {
    #[serde(default)]
    workspace: Vec<WorkspaceGrant>,
    /// Database permissions per connection (`SPEC-0012` v3 behaviour 1).
    #[serde(default)]
    connection: Vec<ConnectionEntry>,
}

/// One `[[connection]]` table of the grant file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionEntry {
    workspace: PathBuf,
    connection: String,
    target: String,
    #[serde(default)]
    allow: Vec<String>,
}

/// The names of the four database permissions of a connection (`SPEC-0012` behaviour 1), as
/// written in the grant file.
pub const CONNECTION_PERMISSIONS: [&str; 4] =
    ["read-schema", "read-data", "modify-data", "modify-schema"];

/// What the user granted agents on one database connection of a workspace (`SPEC-0012` v3
/// behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectionGrant {
    /// Id of the connection in the project's connection or store file.
    pub connection: String,
    /// The target the grant was given for; it applies only while the connection still has it.
    pub target: String,
    /// Granted permissions, each one of [`CONNECTION_PERMISSIONS`].
    pub allow: BTreeSet<String>,
}

/// The database grants of one workspace and where they came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ConnectionGrants {
    /// One entry per `[[connection]]` table of this workspace.
    pub grants: Vec<ConnectionGrant>,
    /// The grant file consulted (`None`: no settings folder known).
    pub file: Option<PathBuf>,
    /// Problem reading the file, if any; nothing is granted then.
    pub problem: Option<String>,
}

impl ConnectionGrants {
    /// The permissions granted on `connection` while it has `target`.
    pub fn allowed(&self, connection: &str, target: &str) -> BTreeSet<String> {
        self.grants
            .iter()
            .filter(|g| g.connection == connection && g.target == target)
            .flat_map(|g| g.allow.iter().cloned())
            .collect()
    }
}

/// Whether the grant `file` lies inside the workspace `root` after resolving links (such a file
/// is ignored and never written).
pub(crate) fn inside_workspace(file: &Path, root: &Path) -> bool {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    // A file that does not exist yet is placed by its folder, resolved as far as it exists.
    let placed = file
        .ancestors()
        .find_map(|a| {
            let resolved = std::fs::canonicalize(a).ok()?;
            Some(resolved.join(file.strip_prefix(a).ok()?))
        })
        .unwrap_or_else(|| file.to_path_buf());
    placed.starts_with(&root)
}

/// Reads the database grants of `root` from the grant `file` (`SPEC-0012` v3 behaviour 1):
/// `[[connection]]` tables whose `workspace` is `root` after resolving links. A file inside the
/// workspace is ignored; a malformed file or an unknown permission name grants nothing and the
/// problem is reported.
pub fn connection_grants(file: &Path, root: &Path) -> ConnectionGrants {
    let mut out = ConnectionGrants {
        file: Some(file.to_path_buf()),
        ..ConnectionGrants::default()
    };
    if inside_workspace(file, root) {
        out.problem = Some("the grant file lies inside the workspace and is ignored".into());
        return out;
    }
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return out,
        Err(e) => {
            out.problem = Some(e.to_string());
            return out;
        }
    };
    let parsed = match toml::from_str::<GrantFile>(&text) {
        Ok(f) => f,
        Err(e) => {
            out.problem = Some(e.to_string());
            return out;
        }
    };
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let root = canon(root);
    for entry in &parsed.connection {
        if let Some(unknown) = entry
            .allow
            .iter()
            .find(|a| !CONNECTION_PERMISSIONS.contains(&a.as_str()))
        {
            out.grants.clear();
            out.problem = Some(format!(
                "unknown database permission `{unknown}` for connection `{}` (known: {})",
                entry.connection,
                CONNECTION_PERMISSIONS.join(", ")
            ));
            return out;
        }
        if canon(&entry.workspace) == root {
            out.grants.push(ConnectionGrant {
                connection: entry.connection.clone(),
                target: entry.target.clone(),
                allow: entry.allow.iter().cloned().collect(),
            });
        }
    }
    out
}

/// The database grants of every workspace the grant `file` names, in the order of the file
/// (`SPEC-0388` behaviour 62). A file that cannot be read as a whole lists nothing.
pub fn all_connection_grants(file: &Path) -> Vec<(PathBuf, ConnectionGrant)> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let Ok(read) = toml::from_str::<GrantFile>(&text) else {
        return Vec::new();
    };
    let canon = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
    let mut roots: Vec<PathBuf> = Vec::new();
    for entry in read.connection {
        let root = canon(entry.workspace);
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    let of = |root: PathBuf| {
        let grants = connection_grants(file, &root).grants;
        grants.into_iter().map(move |g| (root.clone(), g))
    };
    roots.into_iter().flat_map(of).collect()
}

/// Takes the database rights on `connection` with `target` from the workspace `root` in the grant
/// `file`, as the person does in Settings (`SPEC-0388` behaviour 62); answers the ones it held.
/// Everything else in the file stays as it is.
pub fn withdraw_connection_grant(
    file: &Path,
    root: &Path,
    connection: &str,
    target: &str,
) -> Result<BTreeSet<String>, String> {
    let said = |e: String| format!("{}: {e}", file.display());
    let current = connection_grants(file, root);
    if let Some(p) = current.problem {
        return Err(said(p));
    }
    let mut taken = BTreeSet::new();
    for g in current.grants {
        if g.connection == connection && g.target == target {
            taken.extend(g.allow);
        }
    }
    if taken.is_empty() {
        return Ok(taken);
    }
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let root = canon(root);
    let text = std::fs::read_to_string(file).map_err(|e| said(e.to_string()))?;
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| said(e.to_string()))?;
    let goes = |t: &dyn toml_edit::TableLike| {
        let text = |key: &str| t.get(key).and_then(|v| v.as_str());
        text("workspace").is_some_and(|w| canon(Path::new(w)) == root)
            && text("connection") == Some(connection)
            && text("target") == Some(target)
    };
    match doc.get_mut("connection") {
        Some(toml_edit::Item::ArrayOfTables(all)) => all.retain(|t| !goes(t)),
        Some(toml_edit::Item::Value(toml_edit::Value::Array(all))) => {
            all.retain(|v| !v.as_inline_table().is_some_and(|t| goes(t)));
        }
        _ => {}
    }
    crate::write_atomic(file, doc.to_string()).map_err(|e| said(e.to_string()))?;
    // What the file says now counts, not what was meant to be written.
    let left = connection_grants(file, &root).grants;
    match (left.iter()).any(|g| g.connection == connection && g.target == target) {
        true => Err(said(format!(
            "the rights on `{connection}` are still granted"
        ))),
        false => Ok(taken),
    }
}

/// The `[[connection]]` table that grants `allow` on `connection` with `target` in the workspace
/// `root`, as text for the grant file (and for the refusal that names it).
pub fn connection_grant_entry(
    root: &Path,
    connection: &str,
    target: &str,
    allow: &[&str],
) -> String {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let text = |s: &str| toml::Value::String(s.to_owned()).to_string();
    let allow = allow.iter().map(|a| text(a)).collect::<Vec<_>>().join(", ");
    format!(
        "[[connection]]\nworkspace = {}\nconnection = {}\ntarget = {}\nallow = [{allow}]\n",
        text(&root.to_string_lossy()),
        text(connection),
        text(target),
    )
}

/// Adds `allow` on `connection` with `target` for the workspace `root` to the grant `file`, as
/// the user's answer "Always for This Connection" in the window does (`SPEC-0012` v3 behaviour
/// 9): a new `[[connection]]` entry is appended, the rest of the file stays as it was. Nothing is
/// written when everything is granted already; a file inside the workspace and an unknown
/// permission are refused.
pub fn add_connection_grant(
    file: &Path,
    root: &Path,
    connection: &str,
    target: &str,
    allow: &[&str],
) -> Result<(), String> {
    if let Some(unknown) = allow.iter().find(|a| !CONNECTION_PERMISSIONS.contains(a)) {
        return Err(format!("unknown database permission `{unknown}`"));
    }
    let current = connection_grants(file, root);
    if let Some(p) = &current.problem {
        return Err(format!("{}: {p}", file.display()));
    }
    let have = current.allowed(connection, target);
    let missing: Vec<&str> = allow
        .iter()
        .copied()
        .filter(|a| !have.contains(*a))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(&connection_grant_entry(root, connection, target, &missing));
    crate::write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The line that names what a database connection reaches (`SPEC-0012` v3, "Target"): `shown`
/// (its URL without password), `#` and 16 hexadecimal digits of a SHA-256 over `parts` —
/// everything that decides where the connection leads and what runs on connecting. Two
/// connections have the same target only when every part is the same.
pub fn connection_target(shown: &str, parts: &[String]) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part.as_bytes());
    }
    let digest = hash.finalize();
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{shown}#{hex}")
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceGrant {
    path: PathBuf,
    #[serde(default)]
    allow: Vec<Grant>,
}

/// The grants for one workspace and where they came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AgentPermissions {
    /// Granted rights.
    pub allow: BTreeSet<Grant>,
    /// The grant file consulted (`None`: no settings folder known).
    pub file: Option<PathBuf>,
    /// Problem reading the file, if any; nothing is granted then.
    pub problem: Option<String>,
}

impl AgentPermissions {
    /// Whether `grant` is given.
    pub fn allows(&self, grant: Grant) -> bool {
        self.allow.contains(&grant)
    }

    /// Explanation for a refused action, naming the exact entry to add (behaviour 3). It says
    /// "not granted" and that nobody was asked, never that the user rejected it (IMP-0007).
    pub fn refusal(&self, grant: Grant, root: &Path) -> String {
        let file = self
            .file
            .as_ref()
            .map(|f| f.display().to_string())
            .unwrap_or_else(|| format!("<settings folder>/{GRANT_FILE}"));
        let mut text = format!(
            "not granted: this workspace does not grant agents the `{}` right ({}); nobody was asked. Only the user can grant it: answer \"Always for This Workspace\" when the Ferris IDEA window asks a client of its MCP server over HTTP, or add to {file}:\n\n[[workspace]]\npath = \"{}\"\nallow = [\"{}\"]\n\nUse dry_run to see what would happen.",
            grant.name(),
            grant.meaning(),
            root.display(),
            grant.name()
        );
        if let Some(p) = &self.problem {
            text.push_str(&format!("\n(The grant file could not be read: {p})"));
        }
        text
    }
}

/// The right an [`AgentPermissions::refusal`] in `text` names, for a caller that cannot use its
/// advice about the grant file (`SPEC-0368` v2.10 behaviour 20).
pub fn refused_right(text: &str) -> Option<&str> {
    text.strip_prefix("not granted: this workspace does not grant agents the `")?
        .split_once('`')
        .map(|(right, _)| right)
}

/// The user's Ferris IDEA settings folder: `$FERRIS_IDEA_CONFIG_DIR`, else `$XDG_CONFIG_HOME/ferris-idea`,
/// else `~/.config/ferris-idea`.
/// The variable's former name is read while it is not set (`SPEC-0356` behaviour 6).
pub fn user_config_dir() -> Option<PathBuf> {
    if let Some(d) = crate::product_var_os("FERRIS_IDEA_CONFIG_DIR") {
        return Some(PathBuf::from(d));
    }
    crate::takeover::config_home().map(|h| h.join(crate::takeover::CONFIG_DIR_NAME))
}

/// Reads the grants of `root` from `file` (behaviour 2). Paths are compared after resolving links; a
/// grant file inside the workspace is ignored.
pub fn load_agent_permissions(file: &Path, root: &Path) -> AgentPermissions {
    let mut out = AgentPermissions {
        file: Some(file.to_path_buf()),
        ..AgentPermissions::default()
    };
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let inside = inside_workspace(file, root);
    let root = canon(root);
    if inside {
        out.problem = Some("the grant file lies inside the workspace and is ignored".into());
        return out;
    }
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return out,
        Err(e) => {
            out.problem = Some(e.to_string());
            return out;
        }
    };
    match toml::from_str::<GrantFile>(&text) {
        Ok(f) => {
            for w in f.workspace {
                if canon(&w.path) == root {
                    out.allow.extend(w.allow);
                }
            }
        }
        Err(e) => out.problem = Some(e.to_string()),
    }
    out
}

/// Adds `grant` for the workspace `root` to the grant `file`, as the user's answer "Always for This
/// Workspace" in the window does (`SPEC-0053` v4 behaviour 8): a new `[[workspace]]` entry is appended,
/// so the rest of the file (comments included) stays as it was. Nothing is written when the right is
/// granted already; a file inside the workspace is refused.
pub fn add_grant(file: &Path, root: &Path, grant: Grant) -> Result<(), String> {
    let current = load_agent_permissions(file, root);
    if let Some(p) = &current.problem {
        return Err(format!("{}: {p}", file.display()));
    }
    if current.allows(grant) {
        return Ok(());
    }
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if !text.is_empty() {
        text.push('\n');
    }
    let path = toml::Value::String(root.to_string_lossy().into_owned());
    text.push_str(&format!(
        "[[workspace]]\npath = {path}\nallow = [\"{}\"]\n",
        grant.name()
    ));
    crate::write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The rights of every workspace the grant `file` names, each once, in the order of the file
/// (`SPEC-0388` behaviour 54). A workspace without a right left is still listed.
pub fn all_agent_permissions(file: &Path) -> Result<Vec<(PathBuf, BTreeSet<Grant>)>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let read: GrantFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut all: Vec<(PathBuf, BTreeSet<Grant>)> = Vec::new();
    for w in read.workspace {
        let path = std::fs::canonicalize(&w.path).unwrap_or(w.path);
        match all.iter_mut().find(|(p, _)| *p == path) {
            Some((_, rights)) => rights.extend(w.allow),
            None => all.push((path, w.allow.into_iter().collect())),
        }
    }
    Ok(all)
}

/// Takes `grants` from the workspace `root` in the grant `file`, in every entry that names it, as
/// the person does in Settings (`SPEC-0388` behaviours 58 and 60); answers those it held. Other
/// entries, database rights and comments stay as they are. A file that cannot be read as a whole
/// is not written.
pub fn withdraw_grants(
    file: &Path,
    root: &Path,
    grants: &[Grant],
) -> Result<BTreeSet<Grant>, String> {
    let said = |e: String| format!("{}: {e}", file.display());
    let current = load_agent_permissions(file, root);
    if let Some(p) = current.problem {
        return Err(said(p));
    }
    let taken: BTreeSet<Grant> = (grants.iter().copied())
        .filter(|g| current.allow.contains(g))
        .collect();
    if taken.is_empty() {
        return Ok(taken);
    }
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let root = canon(root);
    let text = std::fs::read_to_string(file).map_err(|e| said(e.to_string()))?;
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| said(e.to_string()))?;
    let goes = |v: Option<&str>| v.is_some_and(|v| taken.iter().any(|g| g.name() == v));
    // `[[workspace]]` tables, or the same written as an array of inline tables.
    let mut entries: Vec<&mut dyn toml_edit::TableLike> = Vec::new();
    match doc.get_mut("workspace") {
        Some(toml_edit::Item::ArrayOfTables(all)) => {
            entries.extend(all.iter_mut().map(|t| t as &mut dyn toml_edit::TableLike));
        }
        Some(toml_edit::Item::Value(toml_edit::Value::Array(all))) => {
            entries.extend(
                all.iter_mut()
                    .filter_map(|v| v.as_inline_table_mut())
                    .map(|t| t as &mut dyn toml_edit::TableLike),
            );
        }
        _ => {}
    }
    for entry in entries {
        let named = entry.get("path").and_then(|p| p.as_str()).map(Path::new);
        if named.is_none_or(|p| canon(p) != root) {
            continue;
        }
        if let Some(allow) = entry.get_mut("allow").and_then(|a| a.as_array_mut()) {
            allow.retain(|v| !goes(v.as_str()));
        }
    }
    crate::write_atomic(file, doc.to_string()).map_err(|e| said(e.to_string()))?;
    // What the file says now counts, not what was meant to be written.
    let left = load_agent_permissions(file, &root);
    match taken.iter().find(|g| left.allows(**g)) {
        Some(g) => Err(said(format!("`{}` is still granted", g.name()))),
        None => Ok(taken),
    }
}

/// Grants of `root` from the user's settings folder.
pub fn agent_permissions(root: &Path) -> AgentPermissions {
    match user_config_dir() {
        Some(dir) => load_agent_permissions(&dir.join(GRANT_FILE), root),
        None => AgentPermissions::default(),
    }
}

/// Appends one JSON line describing an action an agent took to `.ferris-idea/agent-log.jsonl`
/// (behaviour 5). Failures to log are returned, not hidden.
pub fn log_agent_action(root: &Path, entry: &serde_json::Value) -> std::io::Result<()> {
    // The log is machine-local: it stays out of version control (`SPEC-0069` behaviour 3).
    crate::local_state::refresh_local_state_ignore(root);
    let path = root.join(AGENT_LOG);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(entry).map_err(std::io::Error::other)?;
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}
