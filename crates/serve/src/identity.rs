//! The identity of `ferris-idea serve` (`SPEC-0385` behaviours 40, 44 and 52): the key provider is
//! opened at the start of a listener, and without one the start is refused with status 78; the
//! keys are looked after at the start and once a day; the backend's audit lines, the MCP tools'
//! records and the device actions of the command line go to the sealed audit log.

use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};

use ferris_idea_identity::audit::{Head, Record};
use ferris_idea_identity::provider::{self, EXIT_NO_KEY_STORE};
use ferris_idea_identity::service::Identity;
use ferris_idea_identity::sessions::Sessions;
use ferris_idea_session::audit_sink::{AuditLine, AuditSink};

/// The identity this process opened; the MCP tools answer from it (behaviour 49).
static OPENED: OnceLock<Arc<Identity>> = OnceLock::new();

/// What the refusal adds: the administrator's way out (behaviour 40 v2).
const KEY_FILE_HINT: &str = "identity and audit need the system key store or a systemd credential; \
     an owner-only key file on the same disk is allowed by --key-file (selfhost: \
     identity.allow_key_file = true)";

/// The refusal of behaviour 40: the reason and the way out, status 78.
pub(crate) fn refusal(e: &str) -> ExitCode {
    eprintln!("error: {e}; {KEY_FILE_HINT}");
    ExitCode::from(EXIT_NO_KEY_STORE as u8)
}

/// Seconds since the Unix epoch.
pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The identity of the state folder `state`, its keys looked after (behaviour 44).
pub fn open(state: &Path, allow_key_file: bool) -> Result<Arc<Identity>, String> {
    let opened = provider::open(state, allow_key_file).map_err(|e| e.to_string())?;
    if let Some(warning) = &opened.warning {
        eprintln!("ferris-idea serve: {warning}");
    }
    let identity = Arc::new(Identity::new(
        &state.join(provider::DIR),
        opened.keys,
        Arc::new(Sessions::default()),
    ));
    upkeep(&identity)?;
    Ok(identity)
}

fn upkeep(identity: &Identity) -> Result<(), String> {
    let done = identity.maintain(now()).map_err(|e| e.to_string())?;
    if done.rotated {
        eprintln!("ferris-idea serve: key version {} in use", done.version);
    }
    if done.waiting_for_key {
        eprintln!(
            "ferris-idea serve: the key is due for rotation; add the next systemd credential"
        );
    }
    Ok(())
}

/// Opens the identity for a listener and keeps it for this process, or ends the start with status
/// 78 naming what is missing (behaviour 40, AK-22). Once a day the keys are looked after again.
pub fn start(state: &Path, allow_key_file: bool) -> Result<Arc<Identity>, ExitCode> {
    let identity = open(state, allow_key_file).map_err(|e| refusal(&e))?;
    crate::rooms::take_over(&identity).map_err(|e| {
        eprintln!("error: the rooms of {}: {e}", state.display());
        ExitCode::FAILURE
    })?;
    let _ = OPENED.set(identity.clone());
    let daily = identity.clone();
    let _ = std::thread::Builder::new()
        .name("identity-upkeep".into())
        .spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(86_400));
                if let Err(e) = upkeep(&daily) {
                    eprintln!("ferris-idea serve: key upkeep failed: {e}");
                }
            }
        });
    Ok(identity)
}

/// The identity a listener of this process opened.
pub fn opened() -> Option<Arc<Identity>> {
    OPENED.get().cloned()
}

/// The actor and address of the audit record for a session peer (behaviour 32): `person:<id>
/// (<name>)`, `device:<fingerprint> (<name>)`, `ssh:<user>` with the address it came from.
pub(crate) fn actor_of(peer: &str) -> (String, String) {
    for kind in ["person:", "device:"] {
        if let Some(rest) = peer.strip_prefix(kind)
            && let Some((id, name)) = rest.split_once(':')
        {
            return (format!("{kind}{id} ({name})"), String::new());
        }
    }
    if let Some(rest) = peer.strip_prefix("ssh:")
        && let Some((user, address)) = rest.split_once('@')
    {
        return (format!("ssh:{user}"), address.to_owned());
    }
    (peer.to_owned(), String::new())
}

/// Writes one record; a record that cannot be written is said on standard error and answers
/// `false`.
pub(crate) fn record(
    identity: &Identity,
    peer: &str,
    action: &str,
    target: &str,
    outcome: &str,
) -> bool {
    let (actor, address) = actor_of(peer);
    record_as(identity, &actor, &address, action, target, outcome)
}

/// Writes one record of `actor` from `address`; answers whether it is written, and says on
/// standard error when it is not.
pub(crate) fn record_as(
    identity: &Identity,
    actor: &str,
    address: &str,
    action: &str,
    target: &str,
    outcome: &str,
) -> bool {
    let record = Record {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        outcome: outcome.into(),
        address: address.into(),
        ..Record::default()
    };
    match identity.audit().append(record, now()) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("ferris-idea serve: audit record {action} not written: {e}");
            false
        }
    }
}

/// The backend's audit lines into the sealed audit log (behaviour 52).
pub struct IdentitySink(pub Arc<Identity>);

impl AuditSink for IdentitySink {
    fn record(&self, line: &AuditLine<'_>) -> bool {
        let mut target = Vec::new();
        if let Some(w) = line.workspace {
            target.push(format!("workspace {w}"));
        }
        if let Some(p) = line.path {
            target.push(p.to_owned());
        }
        if let Some(c) = line.capability {
            target.push(format!("capability {c}"));
        }
        record(
            &self.0,
            line.peer,
            line.method,
            &target.join(" "),
            line.outcome,
        )
    }
}

/// Whether a device action of the command line takes access away (always done, recorded when it
/// can be) or gives it (refused when it cannot be recorded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    TakesAway,
    Gives,
}

/// A device action of the command line through the audit log (behaviour 52): an action that gives
/// access runs only when its record can be written; one that takes access away always runs.
pub(crate) fn device_action(
    state: &Path,
    allow_key_file: bool,
    kind: Kind,
    action: &str,
    target: &str,
    run: impl FnOnce() -> ExitCode,
) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(identity) => Some(identity),
        Err(e) if kind == Kind::Gives => return refusal(&e),
        Err(e) => {
            eprintln!("ferris-idea serve: not written to the audit log: {e}");
            None
        }
    };
    let code = run();
    if let Some(identity) = identity {
        let outcome = if code == ExitCode::SUCCESS {
            "ok"
        } else {
            "refused"
        };
        record(&identity, &crate::peer(), action, target, outcome);
    }
    code
}

/// `--audit-head`: the newest record's sequence number and hash, for keeping elsewhere
/// (behaviour 37); after a check of the whole log.
pub fn print_head(state: &Path, allow_key_file: bool) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(i) => i,
        Err(e) => return refusal(&e),
    };
    match identity.verify(None, now()) {
        Ok(v) if v.intact => {
            match v.head {
                Some(Head { seq, hash, .. }) => println!("{seq} {hash}"),
                None => println!("0 (empty)"),
            }
            ExitCode::SUCCESS
        }
        Ok(v) => {
            if let Some(f) = v.finding {
                eprintln!(
                    "error: the audit log is changed: segment {}, record {}: {}",
                    f.segment, f.seq, f.what
                );
            }
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_identity::service::Query;

    fn records(identity: &Identity) -> Vec<Record> {
        identity.query(&Query::default()).unwrap()
    }

    #[test]
    fn peers_become_actors_with_their_address_apart() {
        assert_eq!(
            actor_of("person:prs_ab:Ada Lovelace"),
            ("person:prs_ab (Ada Lovelace)".into(), String::new())
        );
        assert_eq!(
            actor_of("device:ab12cd:phone"),
            ("device:ab12cd (phone)".into(), String::new())
        );
        assert_eq!(
            actor_of("ssh:ada@192.0.2.7"),
            ("ssh:ada".into(), "192.0.2.7".into())
        );
        assert_eq!(actor_of("local:ada"), ("local:ada".into(), String::new()));
    }

    /// `SPEC-0385` AK-22: a key store that cannot be used ends the start with status 78 and says
    /// what is missing; nothing is listened on.
    #[cfg(unix)]
    #[test]
    fn a_key_store_that_cannot_be_used_ends_the_start_with_78() {
        use std::os::unix::fs::PermissionsExt;
        let state = tempfile::tempdir().unwrap();
        let keys = state.path().join("identity-keys");
        std::fs::create_dir(&keys).unwrap();
        std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o755)).unwrap();
        let e = open(state.path(), true).err().unwrap();
        assert!(e.contains("open to others"), "{e}");
        assert_eq!(start(state.path(), true).err(), Some(ExitCode::from(78)));
        assert!(opened().is_none());
    }

    /// `SPEC-0385` behaviour 52: the backend's audit lines reach the sealed log with the actor and
    /// target of behaviour 32.
    #[test]
    fn the_sink_writes_the_backend_lines_to_the_sealed_log() {
        let state = tempfile::tempdir().unwrap();
        let identity = open(state.path(), false).unwrap();
        IdentitySink(identity.clone()).record(&AuditLine {
            peer: "person:prs_ab:Ada",
            method: "fs.write",
            path: Some("src/main.rs"),
            outcome: "ok",
            workspace: Some("w2"),
            capability: None,
        });
        let r = &records(&identity)[0];
        assert_eq!(r.actor, "person:prs_ab (Ada)");
        assert_eq!((r.action.as_str(), r.outcome.as_str()), ("fs.write", "ok"));
        assert_eq!(r.target, "workspace w2 src/main.rs");
        // Nothing of it in plain text in the state folder.
        let plain = state.path().join("remote/audit.jsonl");
        assert!(!plain.exists());
    }

    /// `SPEC-0385` behaviour 52: a device action of the command line is a record; one that gives
    /// access does not run when it cannot be recorded, one that takes access away always runs.
    #[cfg(unix)]
    #[test]
    fn device_actions_are_recorded_and_only_taking_away_runs_unrecorded() {
        use std::cell::Cell;
        use std::os::unix::fs::PermissionsExt;
        let state = tempfile::tempdir().unwrap();
        let ran = Cell::new(0);
        let run = || {
            ran.set(ran.get() + 1);
            ExitCode::SUCCESS
        };
        let code = device_action(
            state.path(),
            false,
            Kind::Gives,
            "device.rights",
            "ab12 rights view,edit",
            run,
        );
        assert_eq!((code, ran.get()), (ExitCode::SUCCESS, 1));
        let identity = open(state.path(), false).unwrap();
        let r = &records(&identity)[0];
        assert_eq!(r.action, "device.rights");
        assert_eq!(
            (r.target.as_str(), r.outcome.as_str()),
            ("ab12 rights view,edit", "ok")
        );
        assert!(
            r.actor.starts_with("ssh:") || r.actor.starts_with("local:"),
            "{}",
            r.actor
        );
        // The key store is no longer usable: giving is refused, taking away still runs.
        let keys = state.path().join("identity-keys");
        std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o755)).unwrap();
        let code = device_action(
            state.path(),
            false,
            Kind::Gives,
            "device.rights",
            "ab12",
            run,
        );
        assert_eq!((code, ran.get()), (ExitCode::from(78), 1));
        let code = device_action(
            state.path(),
            false,
            Kind::TakesAway,
            "device.revoke",
            "ab12",
            run,
        );
        assert_eq!((code, ran.get()), (ExitCode::SUCCESS, 2));
    }
}
