//! Changing the size of a running confined terminal (`SPEC-0348` v9.8 behaviour 61a). `script`
//! takes no size from a pipe, so the host sets it on the agent's own pseudo-terminal from
//! outside: it finds that terminal as the controlling terminal of the processes `script` started
//! and runs the system's `stty` on it, which makes the kernel tell the program (`SIGWINCH`).
//! Nothing is written to the terminal; the person's terminals are never touched.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{AgentHost, lock, terminal::Size};

/// The system's `ps`, which names each process's controlling terminal.
const PS: &str = "/bin/ps";
/// The system's `stty`, which sets a terminal's size.
const STTY: &str = "/bin/stty";

impl AgentHost {
    /// Sets the size of the running confined terminal of `id` to `size` (behaviour 61a), within
    /// the limits of behaviour 61. Refused for an agent without one and once it has ended.
    pub fn terminal_resize(&self, id: &str, size: Size) -> Result<(), String> {
        let size = Size::checked(size.cols, size.rows)?;
        let h = self.find(id)?;
        if !h.terminal {
            return Err(format!("agent `{id}` has no confined terminal"));
        }
        if lock(&h.facts).exited {
            return Err(format!("the terminal of agent `{id}` has ended"));
        }
        let listed = Command::new(PS)
            .args(["-A", "-o", "pid=,ppid=,tty="])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("listing processes failed: {e}"))?;
        let listed = String::from_utf8_lossy(&listed.stdout);
        let own = own_terminal(&listed, std::process::id());
        let device = terminal_of(&listed, h.pid, own.as_deref())
            .ok_or_else(|| format!("the terminal of agent `{id}` was not found"))?;
        let flag = if cfg!(target_os = "macos") {
            "-f"
        } else {
            "-F"
        };
        let set = Command::new(STTY)
            .arg(flag)
            .arg(&device)
            .args([
                "cols",
                &size.cols.to_string(),
                "rows",
                &size.rows.to_string(),
            ])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("setting the size failed: {e}"))?;
        if set.status.success() {
            Ok(())
        } else {
            Err(format!(
                "setting the size of the terminal of agent `{id}` failed: {}",
                String::from_utf8_lossy(&set.stderr).trim()
            ))
        }
    }
}

/// Whether `tty` as `ps` names it is a pseudo-terminal: `ttys003` on macOS, `pts/3` on Linux.
fn pseudo(tty: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    tty.strip_prefix("ttys").is_some_and(digits) || tty.strip_prefix("pts/").is_some_and(digits)
}

/// The pseudo-terminal device of process `pid` itself in the listing of `ps`, if it has one.
fn own_terminal(listed: &str, pid: u32) -> Option<PathBuf> {
    listed.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let (q, _, tty) = (w.next()?.parse::<u32>().ok()?, w.next()?, w.next()?);
        (q == pid && pseudo(tty)).then(|| PathBuf::from("/dev").join(tty))
    })
}

/// The pseudo-terminal device of the nearest process at or below `pid` in the listing of `ps`
/// (`pid ppid tty` per line) that has one, unless it is `except` (the host's own).
fn terminal_of(listed: &str, pid: u32, except: Option<&std::path::Path>) -> Option<PathBuf> {
    let rows: Vec<(u32, u32, &str)> = listed
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.parse().ok()?, w.next()?.parse().ok()?, w.next()?))
        })
        .collect();
    let mut level = vec![pid];
    // The process tree is shallow (sandbox, `script`, its shell); a bound keeps a cycle out.
    for _ in 0..8 {
        let found = level.iter().find_map(|p| {
            rows.iter()
                .find(|(q, _, tty)| q == p && pseudo(tty))
                .map(|(_, _, tty)| PathBuf::from("/dev").join(tty))
        });
        if let Some(device) = found.filter(|d| Some(d.as_path()) != except) {
            return Some(device);
        }
        level = rows
            .iter()
            .filter(|(_, parent, _)| level.contains(parent))
            .map(|(q, _, _)| *q)
            .collect();
        if level.is_empty() {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terminal_is_that_of_the_processes_script_started() {
        // The host (70) runs in the person's terminal and `script` (90) inherits it; the child of
        // `script` has the new one.
        let listed = "  1     0 ??\n 50     1 ttys001\n 70    50 ttys001\n 90    70 ttys001\n 91    90 ttys004\n 92    91 ttys004\n";
        let own = own_terminal(listed, 70);
        assert_eq!(own, Some(PathBuf::from("/dev/ttys001")));
        // A host without a terminal has none, though the agent below it has one.
        assert_eq!(own_terminal(listed, 1), None);
        assert_eq!(
            terminal_of(listed, 90, own.as_deref()),
            Some(PathBuf::from("/dev/ttys004"))
        );
        // Never the person's terminal, nothing for an unknown process.
        let only_own = " 5 1 ttys001\n 6 5 ttys001\n";
        assert_eq!(terminal_of(only_own, 5, own.as_deref()), None);
        assert_eq!(terminal_of(listed, 404, None), None);
        assert_eq!(
            terminal_of(" 5 1 pts/7\n 6 5 pts/7\n", 5, None),
            Some(PathBuf::from("/dev/pts/7"))
        );
        assert!(!pseudo("ttys") && !pseudo("console") && !pseudo("pts/x") && !pseudo("??"));
    }
}
