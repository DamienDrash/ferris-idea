//! Hybrid mode (`SPEC-0340` v6 behaviour 49, ROADMAP M11.5): the person's switch that nothing an
//! agent writes reaches the disk before the person accepted it. One file beside the grant file;
//! a missing file is off, a file that cannot be read or parsed counts as on without runs (rule 12).
//! Every turn on and off is a line of the switch's log.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::GRANT_FILE;

/// The switch's file beside the grant file.
pub const HYBRID_FILE: &str = "hybrid-mode.json";
/// The log of every turn on and off beside the grant file.
pub const HYBRID_LOG: &str = "hybrid-mode-log.jsonl";

/// The switch when it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hybrid {
    /// Seconds since 1970; 0 when the file could not be read.
    pub since: u64,
    /// Who turned it on (`window`, `mcp:<client>`); the reason when the file is broken.
    pub by: String,
    /// Whether tools that run processes still run (set by the person in the window only).
    #[serde(default)]
    pub allow_runs: bool,
}

/// The switch's file and log beside `grant_file`, with its prefix, as tests name them.
pub fn files(grant_file: &Path) -> (PathBuf, PathBuf) {
    let name = grant_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name.strip_suffix(GRANT_FILE).unwrap_or("");
    (
        grant_file.with_file_name(format!("{prefix}{HYBRID_FILE}")),
        grant_file.with_file_name(format!("{prefix}{HYBRID_LOG}")),
    )
}

/// The switch of the settings folder of `grant_file`: `None` while off.
pub fn state(grant_file: &Path) -> Option<Hybrid> {
    let (file, _) = files(grant_file);
    let broken = |why: String| {
        Some(Hybrid {
            since: 0,
            by: why,
            allow_runs: false,
        })
    };
    match std::fs::read_to_string(&file) {
        Ok(text) => match serde_json::from_str::<Hybrid>(&text) {
            Ok(h) => Some(h),
            Err(e) => broken(format!("{} is broken ({e})", file.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => broken(format!("{} cannot be read ({e})", file.display())),
    }
}

/// Turns hybrid mode on as `by` did at `now` and logs it; a switch that is on keeps its
/// `allow_runs` unless `allow_runs` is given (only the window gives it).
pub fn turn_on(
    grant_file: &Path,
    by: &str,
    now: u64,
    allow_runs: Option<bool>,
) -> Result<Hybrid, String> {
    let (file, log) = files(grant_file);
    let kept = state(grant_file).filter(|h| h.since != 0);
    let hybrid = Hybrid {
        since: kept.as_ref().map_or(now, |h| h.since),
        by: kept
            .as_ref()
            .map_or_else(|| by.to_owned(), |h| h.by.clone()),
        allow_runs: allow_runs.unwrap_or(kept.is_some_and(|h| h.allow_runs)),
    };
    let text = serde_json::to_string(&hybrid).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.new");
    let _ = std::fs::remove_file(&tmp);
    let io = |e: std::io::Error| format!("{}: {e}", file.display());
    crate::private_fs::create_new(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, &file))
        .map_err(io)?;
    append(
        &log,
        json!({"time": now, "action": "on", "by": by, "allow_runs": hybrid.allow_runs}),
    )?;
    Ok(hybrid)
}

/// Turns hybrid mode off as `by` did at `now` and logs it. Only the window, or an MCP call the
/// person allowed in the window, calls this.
pub fn turn_off(grant_file: &Path, by: &str, now: u64) -> Result<(), String> {
    let (file, log) = files(grant_file);
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    }
    append(&log, json!({"time": now, "action": "off", "by": by}))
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

    /// AK-12: off without the file, on with it, on without runs when it is broken; each turn is
    /// logged and the files are owner-only.
    #[test]
    fn the_switch_is_kept_logged_and_fails_closed() {
        let dir = crate::agent_host::test_folder("ferris-idea-hybrid-mode");
        let grant = dir.join(format!("x.{GRANT_FILE}"));
        let (file, log) = files(&grant);
        assert_eq!(file, dir.join(format!("x.{HYBRID_FILE}")));
        assert_eq!(state(&grant), None);
        let on = turn_on(&grant, "mcp:agent", 1_795_000_000, None).unwrap();
        assert_eq!(
            on,
            Hybrid {
                since: 1_795_000_000,
                by: "mcp:agent".into(),
                allow_runs: false
            }
        );
        // The window allows runs; a later turn on by an agent keeps that and the first time.
        turn_on(&grant, "window", 1_795_000_010, Some(true)).unwrap();
        let again = turn_on(&grant, "mcp:other", 1_795_000_020, None).unwrap();
        assert!(again.allow_runs && again.since == 1_795_000_000);
        assert_eq!(state(&grant), Some(again));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for f in [&file, &log] {
                let mode = std::fs::metadata(f).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600, "{}", f.display());
            }
        }
        turn_off(&grant, "window", 1_795_000_060).unwrap();
        assert_eq!(state(&grant), None);
        turn_off(&grant, "window", 1_795_000_061).unwrap();
        std::fs::write(&file, "{not json").unwrap();
        let broken = state(&grant).unwrap();
        assert!(
            !broken.allow_runs && broken.by.contains("is broken"),
            "{broken:?}"
        );
        let lines: Vec<serde_json::Value> = std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let actions: Vec<&str> = lines
            .iter()
            .map(|l| l["action"].as_str().unwrap())
            .collect();
        assert_eq!(actions, ["on", "on", "on", "off"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
