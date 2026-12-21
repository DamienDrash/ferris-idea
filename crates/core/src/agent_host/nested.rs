//! A Ferris IDEA MCP server started inside a hosted agent never starts agents (`SPEC-0349` v2.2
//! behaviour 3a, a fix). Such a server is a process of its own with an agent host of its own, so a
//! start through it would begin again at depth 0 with a budget of its own, past `max_depth`,
//! `max_per_conductor` and the conductor's share. The process decides once, at its start, whether
//! it runs inside a hosted agent; when it does, or cannot tell, every start is refused.
//!
//! What it looks at, none of it set by the agent: the `--hosted` argument the host gives the
//! server it offers; on Linux the kernel's `NoNewPrivs` flag, which every agent sandbox sets
//! (Landlock and seccomp need it) and no process can clear; and the host's list of hosted agent
//! processes in a folder found from the user database, not from the environment, against the
//! server's own parent chain as the system's `ps` lists it. A folder that cannot be read (a
//! sandboxed agent reads nothing outside its roots) or a chain that cannot be followed refuses.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// The argument the host gives the MCP server it offers a hosted agent.
pub const HOSTED_FLAG: &str = "--hosted";

/// Most parents followed from the server up.
const MAX_ANCESTORS: usize = 32;

/// The system's `ps`.
const PS: &str = "/bin/ps";

static REFUSAL: OnceLock<String> = OnceLock::new();
static REGISTRY: OnceLock<PathBuf> = OnceLock::new();

/// Refuses every start of this process from now on with `reason` (the first reason stays).
pub fn refuse_starts(reason: String) {
    let _ = REFUSAL.set(reason);
}

/// Why this process starts no agent, if it starts none.
pub fn start_refusal() -> Option<String> {
    REFUSAL.get().cloned()
}

/// The folder of the hosted agents' processes: below the user's home as the user database names
/// it, never from an environment variable an agent could set for its children.
pub fn default_registry() -> Option<PathBuf> {
    #[cfg(unix)]
    {
        let user = nix::unistd::User::from_uid(nix::unistd::getuid()).ok()??;
        Some(user.dir.join(".config/ferris-idea/hosted-agents"))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Makes this process's agent host list its hosted agents' processes in `dir` (the window does
/// this at its start; tests name a folder of their own).
/// Entries of processes that ended (a window that ended without taking its agents off) go first,
/// so a reused process number does not refuse a server outside every hosted agent.
pub fn set_registry(dir: PathBuf) {
    #[cfg(unix)]
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let pid = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok());
        let ended = pid.is_none_or(|pid| {
            pid <= 1
                || nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None)
                    == Err(nix::errno::Errno::ESRCH)
        });
        if ended {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = REGISTRY.set(dir);
}

/// Lists hosted agent process `pid`; a failure only leaves it out (its own servers then fall
/// back on the other signs).
pub(crate) fn register(pid: u32) {
    let Some(dir) = REGISTRY.get() else {
        return;
    };
    if private(dir).is_ok() {
        let _ = crate::write_atomic(&dir.join(pid.to_string()), "");
    }
}

/// Takes ended hosted agent process `pid` off the list.
pub(crate) fn unregister(pid: u32) {
    if let Some(dir) = REGISTRY.get() {
        let _ = std::fs::remove_file(dir.join(pid.to_string()));
    }
}

fn private(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Why an MCP server started with `hosted` (the `--hosted` argument) and the list in `registry`
/// must start no agent: `None` only when it is sure it runs outside every hosted agent.
pub fn nested_reason(hosted: bool, registry: Option<&Path>) -> Option<String> {
    let refused = |why: &str| {
        Some(format!(
            "refused: {why}; an MCP server started for a hosted agent may not start agents, its conductor's host decides delegation (SPEC-0349 behaviour 3a)"
        ))
    };
    if hosted {
        return refused("this server was started for a hosted agent");
    }
    #[cfg(target_os = "linux")]
    match std::fs::read_to_string("/proc/self/status") {
        Ok(s) if no_new_privs(&s) => return refused("this server runs confined (NoNewPrivs)"),
        Ok(_) => {}
        Err(_) => return refused("this server cannot read its own process status"),
    }
    let dir = registry?;
    match inside_hosted(dir) {
        Ok(false) => None,
        Ok(true) => refused("this server runs inside a hosted agent"),
        Err(why) => refused(&format!(
            "whether it runs inside a hosted agent is unknown ({why})"
        )),
    }
}

/// Whether the status text of `/proc/self/status` says `NoNewPrivs: 1`.
pub fn no_new_privs(status: &str) -> bool {
    status.lines().any(|l| {
        l.split_once(':')
            .is_some_and(|(k, v)| k == "NoNewPrivs" && v.trim() == "1")
    })
}

fn inside_hosted(dir: &Path) -> Result<bool, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(format!(
                "the list of hosted agents cannot be read: {}",
                e.kind()
            ));
        }
    };
    let hosted: HashSet<u32> = entries
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    if hosted.is_empty() {
        return Ok(false);
    }
    let listed = Command::new(PS)
        .args(["-A", "-o", "pid=,ppid="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("processes cannot be listed: {}", e.kind()))?;
    if !listed.status.success() {
        return Err("processes cannot be listed".into());
    }
    ancestor_in(
        &String::from_utf8_lossy(&listed.stdout),
        std::process::id(),
        &hosted,
    )
}

/// Whether a parent of `pid` (not `pid` itself) is in `hosted`, in the `pid ppid` lines of `ps`;
/// a process missing from the listing before the chain ends is an error.
pub fn ancestor_in(listed: &str, pid: u32, hosted: &HashSet<u32>) -> Result<bool, String> {
    let parents: HashMap<u32, u32> = listed
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.parse().ok()?, w.next()?.parse().ok()?))
        })
        .collect();
    let mut at = pid;
    for _ in 0..MAX_ANCESTORS {
        let parent = *parents
            .get(&at)
            .ok_or("a process of the chain is not listed")?;
        if hosted.contains(&parent) {
            return Ok(true);
        }
        if parent <= 1 {
            return Ok(false);
        }
        at = parent;
    }
    Err("the chain of parents is longer than it may be".into())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// SPEC-0349 AK-1b (v2.2): the signs of a server inside a hosted agent, each refusing alone,
    /// and failing closed.
    #[test]
    fn a_server_inside_a_hosted_agent_starts_no_agent() {
        let listed = "1 0\n10 1\n20 10\n30 20\n40 30\n";
        let hosted: HashSet<u32> = [20].into();
        // The chain 40 → 30 → 20 meets the hosted agent; 20 itself and its parents do not.
        assert_eq!(ancestor_in(listed, 40, &hosted), Ok(true));
        assert_eq!(ancestor_in(listed, 20, &hosted), Ok(false));
        assert_eq!(ancestor_in(listed, 10, &hosted), Ok(false));
        // A process missing from the listing, or a loop, fails closed.
        assert!(ancestor_in("40 30\n", 40, &hosted).is_err());
        assert!(ancestor_in("5 6\n6 5\n", 5, &hosted).is_err());
        assert!(no_new_privs("Name:\tx\nNoNewPrivs:\t1\nSeccomp:\t2\n"));
        assert!(!no_new_privs("NoNewPrivs:\t0\n"));

        // The argument alone refuses.
        let why = nested_reason(true, None).unwrap();
        assert!(
            why.starts_with("refused:") && why.contains("behaviour 3a"),
            "{why}"
        );

        let dir = std::env::temp_dir().join(format!("idc-nested-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // On Linux a test process may run confined itself; the rest is checked where it is not.
        if cfg!(target_os = "linux")
            && std::fs::read_to_string("/proc/self/status").is_ok_and(|s| no_new_privs(&s))
        {
            return;
        }
        // No list: outside every hosted agent.
        assert_eq!(nested_reason(false, Some(&dir)), None);
        // This test's own parent on the list: inside.
        let parent = std::os::unix::process::parent_id();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(parent.to_string()), "").unwrap();
        let why = nested_reason(false, Some(&dir)).unwrap();
        assert!(why.contains("inside a hosted agent"), "{why}");
        // A list that cannot be read fails closed.
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "not a folder").unwrap();
        let why = nested_reason(false, Some(&dir)).unwrap();
        assert!(why.contains("unknown"), "{why}");
        let _ = std::fs::remove_file(&dir);
    }
}
