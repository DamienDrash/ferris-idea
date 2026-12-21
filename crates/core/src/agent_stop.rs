//! The emergency stop of every agent (`SPEC-0367` behaviours 1–6, ROADMAP M12.6): one file in the
//! settings folder says that the person stopped all agents. While it is there, hosted agents stop
//! and none starts or takes a prompt, and the MCP server refuses every call that would change
//! something. It holds across a restart until the person lifts it; only the window sets or lifts
//! it, and each set and lift is a line of the stop log. A file that cannot be read counts as a
//! stop (rule 12).

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::GRANT_FILE;

/// The stop's file beside the grant file.
pub const STOP_FILE: &str = "agents-stopped.json";
/// The log of every set and lift beside the grant file.
pub const STOP_LOG: &str = "agents-stop-log.jsonl";
/// The reason code that starts every refusal while the stop is on.
pub const CODE: &str = "emergency_stop";

/// Who set the stop, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stopped {
    /// Seconds since 1970.
    pub since: u64,
    /// Where the person set it (`window`).
    pub by: String,
}

/// The stop's file and log beside `grant_file`, with its prefix, as tests name them.
pub fn files(grant_file: &Path) -> (PathBuf, PathBuf) {
    let name = grant_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name.strip_suffix(GRANT_FILE).unwrap_or("");
    (
        grant_file.with_file_name(format!("{prefix}{STOP_FILE}")),
        grant_file.with_file_name(format!("{prefix}{STOP_LOG}")),
    )
}

/// Why everything an agent would change is refused now, or `None` while no stop is set
/// (behaviour 2): a missing file is no stop; a file that cannot be read or parsed is one.
pub fn refusal(stop_file: &Path) -> Option<String> {
    let text = match std::fs::read_to_string(stop_file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            return Some(format!(
                "{CODE}: the emergency stop file {} cannot be read ({e}), so all agents count as stopped",
                stop_file.display()
            ));
        }
    };
    Some(match serde_json::from_str::<Stopped>(&text) {
        Ok(s) => format!(
            "{CODE}: the person stopped all agents at {}; nothing an agent would change is done until the person resumes them in Ferris IDEA (Tools › Resume Agents)",
            crate::tickets::rfc3339(s.since)
        ),
        Err(e) => format!(
            "{CODE}: the emergency stop file {} is broken ({e}), so all agents count as stopped",
            stop_file.display()
        ),
    })
}

/// Sets the stop as the person did in the window at `now` and logs it (behaviour 4). Only the
/// window calls this; no MCP tool does.
pub fn set(grant_file: &Path, by: &str, now: u64) -> Result<(), String> {
    let (file, log) = files(grant_file);
    let text = serde_json::to_string(&Stopped {
        since: now,
        by: by.to_owned(),
    })
    .map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.new");
    let _ = std::fs::remove_file(&tmp);
    let io = |e: std::io::Error| format!("{}: {e}", file.display());
    crate::private_fs::create_new(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, &file))
        .map_err(io)?;
    append(&log, json!({"time": now, "action": "stop", "by": by}))
}

/// Lifts the stop as the person did in the window at `now` and logs it (behaviour 4).
pub fn lift(grant_file: &Path, by: &str, now: u64) -> Result<(), String> {
    let (file, log) = files(grant_file);
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    }
    append(&log, json!({"time": now, "action": "resume", "by": by}))
}

fn append(log: &Path, line: serde_json::Value) -> Result<(), String> {
    let io = |e: std::io::Error| format!("{}: {e}", log.display());
    let mut f = crate::private_fs::open(log, std::fs::OpenOptions::new().append(true).create(true))
        .map_err(io)?;
    f.write_all(format!("{line}\n").as_bytes()).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AK-1: set and lift are kept and logged, the file is owner-only, and a broken file counts
    /// as a stop.
    #[test]
    fn the_stop_is_kept_logged_and_fails_closed() {
        let dir = crate::agent_host::test_folder("ferris-idea-agent-stop");
        let grant = dir.join(format!("x.{GRANT_FILE}"));
        let (file, log) = files(&grant);
        assert_eq!(file, dir.join(format!("x.{STOP_FILE}")));
        assert_eq!(refusal(&file), None);
        set(&grant, "window", 1_795_000_000).unwrap();
        let r = refusal(&file).unwrap();
        assert!(
            r.starts_with("emergency_stop: the person stopped all agents at 2026-"),
            "{r}"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for f in [&file, &log] {
                let mode = std::fs::metadata(f).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600, "{}", f.display());
            }
        }
        lift(&grant, "window", 1_795_000_060).unwrap();
        assert_eq!(refusal(&file), None);
        lift(&grant, "window", 1_795_000_061).unwrap();
        let lines: Vec<serde_json::Value> = std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(
            lines,
            [
                json!({"time": 1_795_000_000u64, "action": "stop", "by": "window"}),
                json!({"time": 1_795_000_060u64, "action": "resume", "by": "window"}),
            ]
        );
        std::fs::write(&file, "{").unwrap();
        assert!(refusal(&file).unwrap().contains("is broken"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
