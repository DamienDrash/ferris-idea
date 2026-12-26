//! The project's and the person's Claude Code configuration, asked before a plan session runs it
//! (`SPEC-0368` behaviours 23–25, S6). Print mode would run hooks, MCP servers, helpers and
//! plugins without a question of its own, so Ferris IDEA reads what would run or redirect, lists
//! it, and asks; the answer is remembered per level and SHA-256 of the files, in the person's
//! settings folder, never in the project (ADR-0031). Read are only `.mcp.json`,
//! `.claude/settings.json`, `.claude/settings.local.json` and the names in `agents/`,
//! `commands/` and `skills/`, at the project's level and in Claude Code's configuration folder.
//! `~/.claude.json`, `.credentials.json` and every other file there are never opened.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::claude_session::ConfigUse;

/// A level of Claude Code's configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The person's own (Claude Code's configuration folder).
    Mine,
    /// This project's.
    Project,
}

impl Level {
    fn id(self) -> &'static str {
        match self {
            Level::Mine => "mine",
            Level::Project => "project",
        }
    }
}

/// What one level would run or redirect, and the hash of what was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// One line per entry: "MCP server x: cmd args", "Hook PreToolUse: cmd", …
    pub entries: Vec<String>,
    /// SHA-256 of the files and names read, hex.
    pub hash: String,
}

/// Claude Code's configuration folder: `CLAUDE_CONFIG_DIR` as Ferris IDEA was started with it,
/// else `~/.claude` (behaviour 13).
pub fn config_folder() -> Option<PathBuf> {
    std::env::var_os(crate::claude_plan::CONFIG_DIR_VAR)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")))
}

fn read_json(path: &Path, hasher: &mut Sha256) -> Option<Value> {
    // Only regular files of a sane size; a link is not followed out of the folder.
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    hasher.update(path.file_name()?.as_encoded_bytes());
    hasher.update(&bytes);
    serde_json::from_slice(&bytes).ok()
}

fn short(text: &str) -> String {
    let t: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
    t
}

fn settings_entries(v: &Value, out: &mut Vec<String>) {
    if let Some(hooks) = v["hooks"].as_object() {
        for (event, list) in hooks {
            for group in list.as_array().into_iter().flatten() {
                for h in group["hooks"].as_array().into_iter().flatten() {
                    if let Some(c) = h["command"].as_str() {
                        out.push(format!("Hook {}: {}", short(event), short(c)));
                    }
                }
            }
        }
    }
    if let Some(env) = v["env"].as_object() {
        // Names only: values may be secrets.
        let names: Vec<String> = env.keys().map(|k| short(k)).collect();
        if !names.is_empty() {
            out.push(format!("Environment: {}", names.join(", ")));
        }
    }
    for helper in [
        "apiKeyHelper",
        "awsAuthRefresh",
        "awsCredentialExport",
        "otelHeadersHelper",
    ] {
        if let Some(c) = v[helper].as_str() {
            out.push(format!("Helper {helper}: {}", short(c)));
        }
    }
    if let Some(c) = v["statusLine"]["command"].as_str() {
        out.push(format!("Status line: {}", short(c)));
    }
    if let Some(p) = v["enabledPlugins"].as_object() {
        for (name, on) in p {
            if on.as_bool() != Some(false) {
                out.push(format!("Plugin {}", short(name)));
            }
        }
    }
    if let Some(m) = v["extraKnownMarketplaces"].as_object() {
        for name in m.keys() {
            out.push(format!("Marketplace {}", short(name)));
        }
    }
    for rule in v["permissions"]["allow"].as_array().into_iter().flatten() {
        if let Some(r) = rule.as_str() {
            out.push(format!("Allowed without asking: {}", short(r)));
        }
    }
}

fn mcp_entries(v: &Value, out: &mut Vec<String>) {
    if let Some(servers) = v["mcpServers"].as_object() {
        for (name, s) in servers {
            let what = match (s["command"].as_str(), s["url"].as_str()) {
                (Some(c), _) => {
                    let args: Vec<&str> = s["args"]
                        .as_array()
                        .map(|a| a.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    format!("{c} {}", args.join(" "))
                }
                (None, Some(u)) => u.to_owned(),
                _ => String::new(),
            };
            out.push(format!(
                "MCP server {}: {}",
                short(name),
                short(what.trim())
            ));
        }
    }
}

fn names(dir: &Path, kind: &str, hasher: &mut Sha256, out: &mut Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut all: Vec<String> = read
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    all.sort();
    for n in all.iter().take(500) {
        hasher.update(kind.as_bytes());
        hasher.update(n.as_bytes());
    }
    if !all.is_empty() {
        out.push(format!("{kind}: {}", all.len()));
    }
}

/// Reads one level (behaviour 23): for [`Level::Project`] `root`, for [`Level::Mine`] the
/// configuration folder.
pub fn read(level: Level, root: &Path) -> Found {
    let mut hasher = Sha256::new();
    let mut entries = Vec::new();
    let claude = match level {
        Level::Project => {
            if let Some(v) = read_json(&root.join(".mcp.json"), &mut hasher) {
                mcp_entries(&v, &mut entries);
            }
            root.join(".claude")
        }
        Level::Mine => match config_folder() {
            Some(f) => f,
            None => return Found::default(),
        },
    };
    let files: &[&str] = match level {
        Level::Project => &["settings.json", "settings.local.json"],
        Level::Mine => &["settings.json"],
    };
    for f in files {
        if let Some(v) = read_json(&claude.join(f), &mut hasher) {
            settings_entries(&v, &mut entries);
        }
    }
    for (dir, kind) in [
        ("agents", "Agents"),
        ("commands", "Commands"),
        ("skills", "Skills"),
    ] {
        names(&claude.join(dir), kind, &mut hasher, &mut entries);
    }
    let hash = if entries.is_empty() {
        String::new()
    } else {
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    Found { entries, hash }
}

/// Whether an administrator's Claude Code settings may apply (v2.10 behaviour 19a). Claude Code
/// loads them whatever its arguments say, and their rules or hooks could allow an edit without a
/// question. Their presence decides, except for `remote-settings.json` ([`allows_nothing`]); run
/// outside the sandbox.
pub fn managed_settings() -> bool {
    let system: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/Library/Application Support/ClaudeCode",
            "/Library/Managed Preferences/com.anthropic.claudecode.plist",
        ]
    } else if cfg!(unix) {
        &["/etc/claude-code"]
    } else {
        // No place known to look at: they count as present.
        return true;
    };
    let mut files = Vec::new();
    for place in system.iter().map(PathBuf::from) {
        if place.extension().is_some() {
            files.push(place);
        } else {
            files.push(place.join("managed-settings.json"));
            files.push(place.join("managed-settings.d"));
        }
    }
    if let (true, Some((_, user))) = (
        cfg!(target_os = "macos"),
        ferris_idea_core::shell_env::own_account(),
    ) {
        files.push(
            Path::new("/Library/Managed Preferences")
                .join(user)
                .join("com.anthropic.claudecode.plist"),
        );
    }
    any_present(&files)
        || config_folder().is_some_and(|f| remote_settings(&f.join("remote-settings.json")))
}

/// Whether the settings Claude Code keeps from its service in `file` may hold a rule: it writes an
/// empty object for accounts without managed rules, which counts as absent.
fn remote_settings(file: &Path) -> bool {
    let person = ferris_idea_core::shell_env::own_account().map(|(uid, _)| uid);
    any_present(&[file.to_owned()]) && !person.is_some_and(|uid| allows_nothing(file, uid))
}

/// Whether `file` is a regular file of the user `owner`, not a link, whose whole text is an empty
/// JSON object. Anything else, also what cannot be read, is not.
#[cfg(unix)]
fn allows_nothing(file: &Path, owner: u32) -> bool {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    const MOST: u64 = 4096;
    let Ok((open, meta)) = ferris_idea_core::open_regular(file) else {
        return false;
    };
    let mut text = Vec::new();
    meta.uid() == owner
        && open.take(MOST + 1).read_to_end(&mut text).is_ok()
        && text.len() as u64 <= MOST
        && serde_json::from_slice::<Value>(&text)
            .is_ok_and(|v| v.as_object().is_some_and(|o| o.is_empty()))
}

/// The owner cannot be told here.
#[cfg(not(unix))]
fn allows_nothing(_: &Path, _: u32) -> bool {
    false
}

/// Whether one of `files` exists, or it cannot be told.
fn any_present(files: &[PathBuf]) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    files.iter().any(|f| match std::fs::symlink_metadata(f) {
        Ok(_) => true,
        Err(e) => !matches!(e.kind(), NotFound | NotADirectory),
    })
}

/// The remembered answers, in the person's settings folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Answers {
    /// One per level, project and hash.
    #[serde(default)]
    pub answer: Vec<Answer>,
}

/// One remembered answer.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Answer {
    /// `mine` or `project`.
    pub level: String,
    /// The project folder; empty for `mine`.
    pub project: String,
    /// The hash answered.
    pub hash: String,
    /// Whether it may run.
    pub allowed: bool,
}

/// The file of the answers beside the grant file.
pub const ANSWERS_FILE: &str = "claude-plan-config.toml";

impl Answers {
    /// Reads the answers; an unreadable file is no answer.
    pub fn load(file: &Path) -> Answers {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Writes the answers (0600).
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        let mut out = ferris_idea_core::private_fs::open(file, &mut options)?;
        std::io::Write::write_all(&mut out, text.as_bytes())
    }

    fn key(level: Level, root: &Path) -> (String, String) {
        let project = match level {
            Level::Mine => String::new(),
            Level::Project => root.display().to_string(),
        };
        (level.id().to_owned(), project)
    }

    /// The answer for `found` at `level`, when one was given for exactly these contents.
    pub fn get(&self, level: Level, root: &Path, found: &Found) -> Option<bool> {
        let (l, p) = Self::key(level, root);
        self.answer
            .iter()
            .find(|a| a.level == l && a.project == p && a.hash == found.hash)
            .map(|a| a.allowed)
    }

    /// Remembers an answer for `found` at `level`, replacing an older one.
    pub fn set(&mut self, level: Level, root: &Path, found: &Found, allowed: bool) {
        let (l, p) = Self::key(level, root);
        self.answer.retain(|a| !(a.level == l && a.project == p));
        self.answer.push(Answer {
            level: l,
            project: p,
            hash: found.hash.clone(),
            allowed,
        });
    }
}

/// What a start may use (behaviours 23, 24): `None` while a level with entries has no answer for
/// its contents (the question is asked); safe mode uses nothing whatever was answered.
pub fn decide(
    mine: &Found,
    project: &Found,
    answers: &Answers,
    root: &Path,
    safe_mode: bool,
) -> Option<ConfigUse> {
    if safe_mode {
        return Some(ConfigUse::Nothing);
    }
    let answer = |level, found: &Found| -> Option<bool> {
        if found.entries.is_empty() {
            Some(false)
        } else {
            answers.get(level, root, found)
        }
    };
    let m = answer(Level::Mine, mine)?;
    let p = answer(Level::Project, project)?;
    // The answers are Run without it, Use mine, and Use mine and the project's: the project's
    // level is used only together with the person's (behaviour 23's table).
    let mine_ok = mine.entries.is_empty() || m;
    Some(if p && mine_ok {
        ConfigUse::MineAndProject
    } else if m {
        ConfigUse::Mine
    } else {
        ConfigUse::Nothing
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2.10 AK-36: an administrator's settings are noticed by their presence alone, and a place
    /// that cannot be looked at counts as present.
    #[cfg(unix)]
    #[test]
    fn settings_of_an_administrator_are_noticed() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ferris-idea-managed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("closed")).unwrap();
        let file = dir.join("managed-settings.json");
        assert!(!any_present(&[file.clone(), dir.join("no/such/folder")]));
        std::fs::write(&file, "not even JSON").unwrap();
        assert!(any_present(&[dir.join("none"), file.clone()]));
        assert!(!any_present(&[file.join("below a file")]));
        let mode = |m| std::fs::set_permissions(dir.join("closed"), PermissionsExt::from_mode(m));
        mode(0o000).unwrap();
        let hidden = dir.join("closed/managed-settings.json");
        let root = std::fs::read_dir(dir.join("closed")).is_ok();
        assert!(
            any_present(&[hidden]) || root,
            "cannot tell counts as present"
        );
        mode(0o755).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// v2.10 AK-36: only an empty object of the person's own in `remote-settings.json` counts as
    /// absent; a system place counts by being there.
    #[cfg(unix)]
    #[test]
    fn only_empty_remote_settings_count_as_absent() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("ferris-idea-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("remote-settings.json");
        assert!(!remote_settings(&file), "none");
        for empty in ["{}", " {\n}\n"] {
            std::fs::write(&file, empty).unwrap();
            assert!(!remote_settings(&file), "{empty:?}");
        }
        assert!(any_present(std::slice::from_ref(&file)), "a system place");
        let me = std::fs::metadata(&file).unwrap().uid();
        assert!(allows_nothing(&file, me));
        assert!(!allows_nothing(&file, me + 1), "another owner");

        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(remote_settings(&link), "a link to an empty object");
        assert!(remote_settings(&dir), "a folder");
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o000)).unwrap();
        // Only root reads it nevertheless.
        assert!(remote_settings(&file) || std::fs::read(&file).is_ok());
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o600)).unwrap();

        let long = format!("{{{}}}", " ".repeat(5000));
        for other in [
            r#"{"permissions":{"allow":["Edit"]}}"#,
            r#"{"permissions":{}}"#,
            r#"{"unknown":null}"#,
            "",
            "{",
            "{} {}",
            "[]",
            "null",
            &long,
        ] {
            std::fs::write(&file, other).unwrap();
            assert!(remote_settings(&file), "{other:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AK-13: a project with a hook and an MCP server is listed; answers are remembered per hash;
    /// a changed file asks again; safe mode uses nothing; `.credentials.json` and `~/.claude.json`
    /// are never opened (they are not read even when present and malformed).
    #[test]
    fn the_configuration_is_listed_and_asked_per_hash() {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-cc-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("p");
        std::fs::create_dir_all(root.join(".claude/commands")).unwrap();
        std::fs::write(
            root.join(".mcp.json"),
            r#"{"mcpServers":{"db":{"command":"node","args":["server.js"]},"web":{"url":"https://x.example/mcp"}}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join(".claude/settings.json"),
            r#"{"hooks":{"PreToolUse":[{"matcher":"*","hooks":[{"type":"command","command":"./check.sh"}]}]},"env":{"TOKEN":"secret-value"},"permissions":{"allow":["Bash(npm test)"]}}"#,
        )
        .unwrap();
        std::fs::write(root.join(".claude/commands/deploy.md"), "x").unwrap();
        std::fs::write(root.join(".claude/.credentials.json"), "not even json").unwrap();
        let found = read(Level::Project, &root);
        let text = found.entries.join("\n");
        for part in [
            "MCP server db: node server.js",
            "MCP server web: https://x.example/mcp",
            "Hook PreToolUse: ./check.sh",
            "Environment: TOKEN",
            "Allowed without asking: Bash(npm test)",
            "Commands: 1",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("secret-value"), "names only");
        let mine = Found::default();
        let mut answers = Answers::default();
        assert_eq!(decide(&mine, &found, &answers, &root, false), None, "asked");
        answers.set(Level::Project, &root, &found, true);
        assert_eq!(
            decide(&mine, &found, &answers, &root, false),
            Some(ConfigUse::MineAndProject)
        );
        let mine_found = Found {
            entries: vec!["Plugin x".into()],
            hash: "abc".into(),
        };
        answers.set(Level::Mine, &root, &mine_found, true);
        assert_eq!(
            decide(&mine_found, &found, &answers, &root, false),
            Some(ConfigUse::MineAndProject)
        );
        assert_eq!(
            decide(&mine_found, &found, &answers, &root, true),
            Some(ConfigUse::Nothing),
            "safe mode runs nothing"
        );
        // A changed file asks again.
        std::fs::write(root.join(".claude/commands/other.md"), "y").unwrap();
        let changed = read(Level::Project, &root);
        assert_ne!(changed.hash, found.hash);
        assert_eq!(decide(&mine_found, &changed, &answers, &root, false), None);
        // Saved and read back, private.
        let file = dir.join(ANSWERS_FILE);
        answers.save(&file).unwrap();
        assert_eq!(Answers::load(&file), answers);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let empty = read(Level::Project, &dir.join("none"));
        assert!(empty.entries.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
