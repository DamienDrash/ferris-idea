//! The audit log `remote/audit.jsonl`: its newest lines, for all devices or one (`SPEC-0324`
//! behaviour 10), and the one line of a revocation and of a change of rights (`SPEC-0321` v14 and v15
//! behaviour 19). The log holds no content, so a line can be shown as it is.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use serde_json::Value;

/// How many lines a reader gets at most.
pub const MOST: usize = 2000;

/// A device was revoked.
pub(crate) const REVOKED: &str = "device.revoked";
/// The revocation whose line stands before this one did not happen.
const REVOKE_FAILED: &str = "device.revoke_failed";
/// The rights of a device were changed.
const RIGHTS: &str = "device.rights";
/// The change whose line stands before this one did not happen as it says.
const RIGHTS_FAILED: &str = "device.rights_failed";

/// Writes one line; `rights`: those before and after.
fn append(
    log: &Path,
    method: &str,
    fp: &str,
    by: &str,
    outcome: &str,
    rights: Option<(&[String], &[String])>,
) -> std::io::Result<()> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut line = serde_json::json!({
        "time": time, "peer": by, "method": method, "path": fp, "outcome": outcome,
    });
    if let Some((before, after)) = rights {
        line["before"] = before.into();
        line["after"] = after.into();
    }
    let mut options = std::fs::OpenOptions::new();
    ferris_idea_core::private_fs::open(log, options.append(true).create(true))?
        .write_all(format!("{line}\n").as_bytes())
}

/// The last line about a revocation of `fp`.
fn last_revocation(log: &Path, fp: &str) -> Option<Value> {
    let text = std::fs::read(log).ok()?;
    String::from_utf8_lossy(&text)
        .lines()
        .rev()
        .filter(|l| l.contains(fp))
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["path"] == fp && (v["method"] == REVOKED || v["method"] == REVOKE_FAILED))
}

/// Writes that `by` revoked `fp` into the log in `remote`, unless it says so already.
pub(crate) fn record_revoked(remote: &Path, fp: &str, by: &str) -> std::io::Result<()> {
    let log = remote.join("audit.jsonl");
    // Without the lock (a program hangs with it) a second line is better than none.
    let _held = ferris_idea_core::file_lock::beside(&log);
    if last_revocation(&log, fp).is_some_and(|l| l["method"] == REVOKED) {
        return Ok(());
    }
    append(&log, REVOKED, fp, by, "revoked", None)
}

/// Writes that the revocation recorded before did not happen.
pub(crate) fn record_revoke_failed(remote: &Path, fp: &str, by: &str) -> std::io::Result<()> {
    append(
        &remote.join("audit.jsonl"),
        REVOKE_FAILED,
        fp,
        by,
        "failed",
        None,
    )
}

/// A change of a device's rights, as its line tells it.
#[derive(Clone)]
pub(crate) struct RightsChange {
    pub fp: String,
    pub by: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// The rights that hold when the change goes on without its line: `after` without those the
    /// device did not have.
    pub without_line: Vec<String>,
}

const WRITING: u8 = 0;
const WRITTEN: u8 = 1;
const GIVEN_UP: u8 = 2;

/// The line of a change of rights while a thread writes it, so that a log that hangs holds nobody up.
pub(crate) struct RightsLine {
    state: Arc<AtomicU8>,
    done: Receiver<Result<(), String>>,
}

impl RightsLine {
    pub(crate) fn write(remote: &Path, change: &RightsChange) -> Self {
        let state = Arc::new(AtomicU8::new(WRITING));
        let (tx, done) = std::sync::mpsc::channel();
        let (remote, change, seen) = (remote.to_owned(), change.clone(), Arc::clone(&state));
        // Without a thread the channel closes, which counts as a log that cannot be written.
        let _ = std::thread::Builder::new().spawn(move || {
            let c = &change;
            let log = remote.join("audit.jsonl");
            let written = append(
                &log,
                RIGHTS,
                &c.fp,
                &c.by,
                "changed",
                Some((&c.before, &c.after)),
            );
            let in_time = seen
                .compare_exchange(WRITING, WRITTEN, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok();
            if !in_time && written.is_ok() && c.after != c.without_line {
                let _ = record_rights_failed(&remote, c, &c.without_line);
            }
            let _ = tx.send(written.map_err(|e| e.to_string()));
        });
        Self { state, done }
    }

    /// Whether the line is written within `wait`; `None` when the log does not answer. The change
    /// then goes on without it, and a line that comes later is corrected.
    pub(crate) fn within(&self, wait: Duration) -> Option<Result<(), String>> {
        match self.done.recv_timeout(wait) {
            Ok(written) => Some(written),
            Err(RecvTimeoutError::Timeout)
                if self
                    .state
                    .compare_exchange(WRITING, GIVEN_UP, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok() =>
            {
                None
            }
            // Written at this very moment, or its thread is gone.
            Err(_) => Some(self.done.recv().unwrap_or_else(|e| Err(e.to_string()))),
        }
    }

    /// The line after all, for a change that went on without it.
    pub(crate) fn later(&self, wait: Duration) -> Result<(), String> {
        self.done
            .recv_timeout(wait)
            .unwrap_or_else(|_| Err("the log does not answer".into()))
    }
}

/// Writes that the change recorded before did not happen as its line says: `hold` are the rights.
pub(crate) fn record_rights_failed(
    remote: &Path,
    c: &RightsChange,
    hold: &[String],
) -> std::io::Result<()> {
    let log = remote.join("audit.jsonl");
    let rights = Some((c.before.as_slice(), hold));
    append(&log, RIGHTS_FAILED, &c.fp, &c.by, "failed", rights)
}

/// A line about a change of rights in words, `when` it was told by the reader (`SPEC-0376`
/// behaviour 11); `None` for every other line.
pub fn rights_in_words(line: &Value, when: &str) -> Option<String> {
    let list = |key: &str| {
        let names = line[key].as_array()?.iter().filter_map(Value::as_str);
        Some(names.collect::<Vec<_>>().join(", "))
    };
    let what = match line["method"].as_str()? {
        RIGHTS => "Rights changed",
        RIGHTS_FAILED => "Change of rights failed",
        _ => return None,
    };
    let by = match line["peer"].as_str()? {
        "window" => "in the window".to_owned(),
        "command line" => "on the command line".to_owned(),
        other => {
            // A client chooses its name: one line, no control characters.
            let name = other.strip_prefix("mcp:").unwrap_or(other).chars();
            let name: String = name.filter(|c| !c.is_control()).take(60).collect();
            format!("by the agent tool of {name}")
        }
    };
    Some(format!(
        "{what} {by} {when}: {} → {}",
        list("before")?,
        list("after")?
    ))
}

/// The newest `limit` lines of the log in `state`, oldest first, for the device with this
/// fingerprint when one is named. A missing log is empty.
pub fn read_log(state: &Path, fingerprint: Option<&str>, limit: usize) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(state.join("remote/audit.jsonl")) else {
        return Vec::new();
    };
    let wanted = fingerprint.map(|fp| format!("device:{fp}"));
    let mut lines: Vec<Value> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| match &wanted {
            Some(prefix) => {
                v["peer"].as_str().is_some_and(|p| p.starts_with(prefix))
                    || (v["path"].as_str() == fingerprint
                        && matches!(
                            v["method"].as_str(),
                            Some(REVOKED | REVOKE_FAILED | RIGHTS | RIGHTS_FAILED)
                        ))
            }
            None => true,
        })
        .collect();
    let keep = limit.min(MOST);
    if lines.len() > keep {
        lines.drain(..lines.len() - keep);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0321 AK-37: one line for a revocation, however often and by whom it is recorded; after
    /// one that failed, the next is written.
    #[test]
    fn a_revocation_has_one_line() {
        let dir = tempfile::tempdir().unwrap();
        let remote = dir.path().join("remote");
        std::fs::create_dir(&remote).unwrap();
        std::thread::scope(|s| {
            for by in ["window", "command line", "mcp:x"] {
                let remote = &remote;
                s.spawn(move || record_revoked(remote, "aa", by).unwrap());
            }
        });
        record_revoked(&remote, "bb", "window").unwrap();
        assert_eq!(read_log(dir.path(), None, 9).len(), 2);
        let of = |fp| read_log(dir.path(), Some(fp), 9);
        assert_eq!(of("bb").len(), 1);
        assert_eq!(of("bb")[0]["peer"], "window");
        record_revoke_failed(&remote, "bb", "window").unwrap();
        record_revoked(&remote, "bb", "command line").unwrap();
        assert_eq!(of("bb").len(), 3);
        assert_eq!(of("bb")[2]["peer"], "command line");
    }

    #[test]
    fn newest_lines_for_one_device() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("remote")).unwrap();
        let mut body = String::new();
        for i in 0..5 {
            body.push_str(&format!(
                "{{\"peer\":\"device:aa:phone\",\"method\":\"m{i}\"}}\n"
            ));
        }
        body.push_str("{\"peer\":\"local:me\",\"method\":\"x\"}\nnot json\n");
        std::fs::write(dir.path().join("remote/audit.jsonl"), body).unwrap();
        let all = read_log(dir.path(), None, 100);
        assert_eq!(all.len(), 6);
        let one = read_log(dir.path(), Some("aa"), 2);
        assert_eq!(one.len(), 2);
        assert_eq!(one[1]["method"], "m4");
        assert!(read_log(dir.path(), Some("bb"), 10).is_empty());
    }
}
