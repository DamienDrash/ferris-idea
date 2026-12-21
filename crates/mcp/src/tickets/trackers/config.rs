//! The connections to external trackers of a workspace (`SPEC-0380` behaviours 3–5): kept in
//! `trackers.toml` beside the user's grant file, one `[[workspace]]` per project path; a file of
//! that name inside the workspace is ignored (ADR-0031). A connection names its token only by the
//! keychain entry; the token itself is never in this file.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file's name, beside the grant file (behaviour 4).
pub const FILE: &str = "trackers.toml";
/// The keychain service of tracker tokens; the account is the connection's `keychain_entry`
/// (behaviour 6).
pub const KEY_SERVICE: &str = "ferris-idea-trackers";
/// GitHub's API address (behaviour 3).
pub const GITHUB_API: &str = "https://api.github.com";
/// GitLab's API address (behaviour 28).
pub const GITLAB_API: &str = "https://gitlab.com/api/v4";
/// Linear's API address (behaviour 29).
pub const LINEAR_API: &str = "https://api.linear.app/graphql";
/// The keychain account of a connection's token (behaviour 6): the entry's name bound to the kind
/// and the API's host, `<entry> (<kind> <host>)`. A token is only ever read for the address the
/// person stored it for; a connection moved to another kind or host needs a token stored anew.
pub fn token_account(c: &Connection) -> String {
    format!("{} ({} {})", c.keychain_entry, c.kind, api_host(&c.api))
}

/// The host of an API address, with its port, in lower case.
pub fn api_host(api: &str) -> String {
    let rest = api.split_once("://").map_or(api, |(_, r)| r);
    rest.split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Connections per workspace at most (behaviour 3).
pub const MAX: usize = 10;
/// The kinds this version connects (behaviour 3; the others follow, behaviour 26).
pub const KINDS: &[&str] = &["github", "gitlab", "linear", "jira"];

/// The API address of `kind` when none is given (behaviours 3, 28); empty for Jira, whose every
/// site has its own (behaviour 30).
pub fn api_of(kind: &str) -> &'static str {
    match kind {
        "gitlab" => GITLAB_API,
        "linear" => LINEAR_API,
        "jira" => "",
        _ => GITHUB_API,
    }
}

fn default_kind() -> String {
    "github".into()
}

fn default_api() -> String {
    GITHUB_API.into()
}

/// One connection (behaviour 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    /// Unique in the workspace: 1 to 40 of `a`–`z`, `0`–`9`, `-`.
    pub name: String,
    /// `github`, `gitlab`, `linear` or `jira`.
    #[serde(default = "default_kind")]
    pub kind: String,
    /// `owner/name`; for GitLab the project's path `group/project` or `group/subgroup/project`;
    /// for Linear the team's key (`ENG`); for Jira the project's key.
    pub repository: String,
    /// The API's address, `https://` only (behaviour 5).
    #[serde(default = "default_api")]
    pub api: String,
    /// The account of the token's keychain entry; never the token.
    pub keychain_entry: String,
    /// Whether local changes may be sent back (behaviour 8).
    #[serde(default)]
    pub write_back: bool,
    /// Whether the first sync imports closed issues too.
    #[serde(default)]
    pub import_closed: bool,
    /// Only issues with one of these labels are imported; empty: all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
}

impl Connection {
    /// Checks the forms of behaviours 3, 5 and 6.
    pub fn check(&self) -> Result<(), String> {
        let n = self.name.len();
        if n == 0
            || n > 40
            || !self
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(format!(
                "`name` has 1 to 40 of a-z, 0-9 and -, not `{}`",
                self.name
            ));
        }
        if !KINDS.contains(&self.kind.as_str()) {
            return Err(format!(
                "`kind` `{}` is not supported yet; this version connects: {}",
                self.kind,
                KINDS.join(", ")
            ));
        }
        if self.kind != "github" && self.api.starts_with(GITHUB_API) {
            // The file's default address; another tracker's token never goes to GitHub.
            return Err(format!("a `{}` connection needs its own `api`", self.kind));
        }
        if self.kind == "jira" {
            let key = &self.repository;
            if !(2..=10).contains(&key.len())
                || !key.starts_with(|c: char| c.is_ascii_uppercase())
                || !key
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                return Err(format!(
                    "`repository` is the Jira project's key such as `ENG`, not `{key}`"
                ));
            }
            if self.api.is_empty() {
                return Err("`api` is needed for Jira: https://api.atlassian.com/ex/jira/<cloud id> for a token with scopes, or https://<site>.atlassian.net".into());
            }
            return self.check_rest();
        }
        let part = |s: &str| {
            !s.is_empty()
                && s.len() <= 100
                && s != "."
                && s != ".."
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if self.kind == "linear" {
            let key = &self.repository;
            if key.is_empty()
                || key.len() > 10
                || !key.starts_with(|c: char| c.is_ascii_uppercase())
                || !key
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                return Err(format!(
                    "`repository` is the Linear team's key such as `ENG`, not `{key}`"
                ));
            }
            return self.check_rest();
        }
        let parts: Vec<&str> = self.repository.split('/').collect();
        let (most, form) = match self.kind.as_str() {
            "gitlab" => (
                20,
                "the project's path, `group/project` or `group/subgroup/project`",
            ),
            _ => (2, "`owner/name`"),
        };
        if parts.len() < 2 || parts.len() > most || !parts.iter().all(|p| part(p)) {
            return Err(format!("`repository` is {form}, not `{}`", self.repository));
        }
        self.check_rest()
    }

    /// The checks every kind shares: the address, the keychain entry and the labels.
    fn check_rest(&self) -> Result<(), String> {
        check_api(&self.api)?;
        let k = self.keychain_entry.chars().count();
        if k == 0 || k > 200 || self.keychain_entry.chars().any(char::is_control) {
            return Err(
                "`keychain_entry` is the name of a keychain entry, 1 to 200 characters".into(),
            );
        }
        if self.labels.len() > 20
            || self
                .labels
                .iter()
                .any(|l| l.is_empty() || l.chars().count() > 100 || l.chars().any(char::is_control))
        {
            return Err("`labels` are at most 20 names of 1 to 100 characters".into());
        }
        Ok(())
    }
}

/// Checks an API address (behaviour 5): `https://` with a host name, no user info, query or
/// fragment; in debug builds also the test loopback `http://127.0.0.1:<port>`.
pub fn check_api(api: &str) -> Result<(), String> {
    if test_loopback(api) {
        return Ok(());
    }
    let refused = || {
        // The address is not repeated: it might hold a password (behaviour 23).
        Err("`api` must be an https:// address with a host name and no user name, password, query or fragment".to_owned())
    };
    let Some(rest) = api.strip_prefix("https://") else {
        return refused();
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
        && !host.starts_with(['.', '-', ':']);
    if !host_ok || !path_ok(path) {
        return refused();
    }
    Ok(())
}

/// Whether the path of an API address is plain: letters, digits, `/ . - _`, no `..`.
fn path_ok(path: &str) -> bool {
    path.len() <= 200
        && !path.contains("..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'))
}

/// The local fake server of the tests: only in debug builds (behaviour 5).
#[cfg(debug_assertions)]
fn test_loopback(api: &str) -> bool {
    api.strip_prefix("http://127.0.0.1:").is_some_and(|rest| {
        let (port, path) = rest.split_once('/').unwrap_or((rest, ""));
        !port.is_empty()
            && port.len() <= 5
            && port.chars().all(|c| c.is_ascii_digit())
            && path_ok(path)
    })
}

#[cfg(not(debug_assertions))]
fn test_loopback(_: &str) -> bool {
    false
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    workspace: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: PathBuf,
    #[serde(default)]
    tracker: Vec<Connection>,
}

/// `trackers.toml` beside `grant_file` (behaviour 4).
pub fn file(grant_file: &Path) -> PathBuf {
    grant_file
        .parent()
        .map_or_else(|| PathBuf::from(FILE), |d| d.join(FILE))
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Whether `file` lies inside the workspace `root`, resolving links as far as they exist.
fn inside(file: &Path, root: &Path) -> bool {
    let root = canonical(root);
    let placed = file
        .ancestors()
        .find_map(|a| {
            let resolved = std::fs::canonicalize(a).ok()?;
            Some(resolved.join(file.strip_prefix(a).ok()?))
        })
        .unwrap_or_else(|| file.to_path_buf());
    placed.starts_with(&root)
}

/// The connections of `root` in `file`, with the problem met reading it; a file inside the
/// workspace is ignored (behaviour 4).
pub fn load(file: &Path, root: &Path) -> (Vec<Connection>, Option<String>) {
    if inside(file, root) {
        return (
            Vec::new(),
            Some(format!(
                "{} lies inside the workspace and is ignored",
                file.display()
            )),
        );
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return (Vec::new(), None);
    };
    let parsed: File = match toml::from_str(&text) {
        Ok(p) => p,
        Err(e) => {
            return (
                Vec::new(),
                Some(format!("{}: {}", file.display(), e.message())),
            );
        }
    };
    let root = canonical(root);
    let Some(entry) = parsed
        .workspace
        .into_iter()
        .find(|w| canonical(&w.path) == root)
    else {
        return (Vec::new(), None);
    };
    for c in &entry.tracker {
        if let Err(why) = c.check() {
            return (Vec::new(), Some(format!("{}: {why}", file.display())));
        }
    }
    (entry.tracker, None)
}

/// Saves of this process, one at a time.
static SAVING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Writes `connections` of `root` to `file` as one step under a lock, keeping the other projects'
/// entries (behaviour 4).
pub fn save(file: &Path, root: &Path, connections: &[Connection]) -> Result<(), String> {
    if connections.len() > MAX {
        return Err(format!("at most {MAX} connections per workspace"));
    }
    for c in connections {
        c.check()?;
    }
    if inside(file, root) {
        return Err(format!(
            "{} lies inside the workspace; tracker connections are never written there",
            file.display()
        ));
    }
    let _in_process = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let _across = lock_beside(file)?;
    let mut parsed: File = match std::fs::read_to_string(file) {
        Ok(text) => toml::from_str(&text).map_err(|e| {
            format!(
                "{}: {}; nothing was changed, fix the file first",
                file.display(),
                e.message()
            )
        })?,
        Err(_) => File::default(),
    };
    let root = canonical(root);
    parsed.workspace.retain(|w| canonical(&w.path) != root);
    if !connections.is_empty() {
        parsed.workspace.push(Entry {
            path: root,
            tracker: connections.to_vec(),
        });
    }
    parsed.workspace.sort_by(|a, b| a.path.cmp(&b.path));
    let text = toml::to_string(&parsed).map_err(|e| e.to_string())?;
    ferris_idea_core::write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The exclusive lock of `<file>.lock`, held until the returned file is dropped.
fn lock_beside(file: &Path) -> Result<std::fs::File, String> {
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".lock");
    let path = file.with_file_name(name);
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    let lock = ferris_idea_core::private_fs::open(&path, &mut options)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    lock.lock()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(lock)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn github(name: &str) -> Connection {
        Connection {
            name: name.into(),
            kind: "github".into(),
            repository: "octo/demo".into(),
            api: GITHUB_API.into(),
            keychain_entry: "demo token".into(),
            write_back: false,
            import_closed: false,
            labels: Vec::new(),
        }
    }

    /// SPEC-0380 AK-1: the forms of a connection.
    #[test]
    fn connections_are_checked() {
        assert!(github("gh").check().is_ok());
        let lab = |repository: &str| Connection {
            kind: "gitlab".into(),
            repository: repository.into(),
            api: GITLAB_API.into(),
            ..github("gl")
        };
        assert!(lab("group/sub/demo").check().is_ok());
        let team = |key: &str| Connection {
            kind: "linear".into(),
            repository: key.into(),
            api: LINEAR_API.into(),
            ..github("lin")
        };
        assert!(team("ENG").check().is_ok() && team("A1").check().is_ok());
        assert!(team("eng").check().is_err() && team("1A").check().is_err());
        assert!(
            Connection {
                api: GITHUB_API.into(),
                ..lab("group/demo")
            }
            .check()
            .unwrap_err()
            .contains("its own `api`")
        );
        let jira = |key: &str, api: &str| Connection {
            kind: "jira".into(),
            repository: key.into(),
            api: api.into(),
            ..github("jira")
        };
        assert!(
            jira("ENG", "https://acme.atlassian.net").check().is_ok()
                && jira("A_1", "https://api.atlassian.com/ex/jira/1a-2b")
                    .check()
                    .is_ok()
        );
        assert!(jira("ENG\" OR", "https://a.b").check().is_err());
        assert!(jira("ENG", "").check().unwrap_err().contains("cloud id"));
        assert!(lab("demo").check().is_err() && lab("group//demo").check().is_err());
        assert!(
            github("gh").check().is_ok()
                && Connection {
                    repository: "a/b/c".into(),
                    ..github("gh")
                }
                .check()
                .is_err()
        );
        for api in [
            "http://api.github.com",
            // Joined at compile time so the literal is no credential-shaped URL in the source.
            concat!("https://user:pw", "@", "api.github.com"),
            "https://api.github.com/?x=1",
            "https://api.github.com/#f",
            "https://",
            "ftp://api.github.com",
            "https://ghe.example/../x",
        ] {
            let c = Connection {
                api: api.into(),
                ..github("gh")
            };
            assert!(c.check().is_err(), "{api}");
        }
        assert!(check_api("https://ghe.example.com/api/v3").is_ok());
        assert_eq!(
            check_api("http://127.0.0.1:8080").is_ok(),
            cfg!(debug_assertions)
        );
        assert_eq!(
            check_api("http://127.0.0.1:80/api/v4").is_ok(),
            cfg!(debug_assertions)
        );
        assert!(check_api("http://127.0.0.1:80/x/../y").is_err());
        assert!(check_api("http://127.0.0.1:80/x?y").is_err());
        assert!(github("Bad Name").check().is_err());
        assert!(
            Connection {
                repository: "octo".into(),
                ..github("gh")
            }
            .check()
            .is_err()
        );
        assert!(
            Connection {
                kind: "bugzilla".into(),
                ..github("gh")
            }
            .check()
            .unwrap_err()
            .contains("not supported yet")
        );
        assert!(
            Connection {
                keychain_entry: String::new(),
                ..github("gh")
            }
            .check()
            .is_err()
        );
    }

    /// SPEC-0380 AK-7 (v5): the token's account binds the kind and the host.
    #[test]
    fn the_token_is_bound_to_kind_and_host() {
        assert_eq!(
            token_account(&github("gh")),
            "demo token (github api.github.com)"
        );
        let moved = Connection {
            api: "https://API.github.com.evil.example/api/v3".into(),
            ..github("gh")
        };
        assert_eq!(
            token_account(&moved),
            "demo token (github api.github.com.evil.example)"
        );
        let other = Connection {
            kind: "gitlab".into(),
            ..github("gh")
        };
        assert_ne!(token_account(&other), token_account(&github("gh")));
        assert_eq!(api_host("http://127.0.0.1:8080/api/v4"), "127.0.0.1:8080");
    }

    /// SPEC-0380 AK-1: beside the grant file, never inside the workspace, other projects kept.
    #[test]
    fn the_file_lives_beside_the_grant_file() {
        let dir = std::env::temp_dir().join(format!(
            "ferris-trackers-config-{}-{}",
            std::process::id(),
            crate::unix_time()
        ));
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let f = file(&dir.join("agent-permissions.toml"));
        save(&f, &a, &[github("gh")]).unwrap();
        save(&f, &b, &[github("other")]).unwrap();
        assert_eq!(load(&f, &a).0, vec![github("gh")]);
        assert_eq!(load(&f, &b).0[0].name, "other");
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.contains("keychain_entry = \"demo token\""), "{text}");
        save(&f, &a, &[]).unwrap();
        assert!(load(&f, &a).0.is_empty());
        assert_eq!(load(&f, &b).0.len(), 1);
        let inner = file(&a.join("agent-permissions.toml"));
        std::fs::write(&inner, std::fs::read_to_string(&f).unwrap()).unwrap();
        let (none, why) = load(&inner, &a);
        assert!(none.is_empty());
        assert!(why.unwrap().contains("inside the workspace"));
        assert!(save(&inner, &a, &[github("gh")]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
