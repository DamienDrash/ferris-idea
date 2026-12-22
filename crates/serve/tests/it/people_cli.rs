//! `SPEC-0385` AK-33 (behaviour 53): the first person of a server from its own command line, beside
//! the running server.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::json;

use crate::wss_serve::{certs, start};

fn serve(state: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .args(["serve", "--state-dir"])
        .arg(state)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn said(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn the_owner_adds_a_person_whose_code_the_running_server_takes_once() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    let state = dir.path().join("state");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    let c = certs(dir.path());
    let server = start(&project, &state, &c, &[]);

    let added = serve(&state, &["--add-person", "Ada Lovelace"]);
    assert!(added.status.success(), "{}", said(&added));
    let ada = String::from_utf8(added.stdout).unwrap().trim().to_owned();
    assert!(ada.starts_with("prs_"), "{ada}");
    let listed = said(&serve(&state, &["--people"]));
    assert!(
        listed.contains(&format!("{ada}  0 passkeys  Ada Lovelace")),
        "{listed}"
    );

    // Standard error is no terminal here: without a file there is no code at all.
    let refused = serve(&state, &["--enrol", &ada]);
    assert_eq!(refused.status.code(), Some(2), "{}", said(&refused));
    assert!(
        said(&refused).contains("--enrol-file"),
        "{}",
        said(&refused)
    );
    let file = dir.path().join("code");
    let path = file.to_str().unwrap();
    let unknown = serve(&state, &["--enrol", "prs_nobody", "--enrol-file", path]);
    assert!(!unknown.status.success());
    assert!(!file.exists(), "no empty file stays behind");

    let made = serve(
        &state,
        &[
            "--enrol",
            &ada,
            "--enrol-minutes",
            "5",
            "--enrol-file",
            path,
        ],
    );
    assert!(made.status.success(), "{}", said(&made));
    let code = std::fs::read_to_string(&file).unwrap().trim().to_owned();
    assert_eq!(code.len(), 43);
    assert!(!said(&made).contains(&code), "only the file has the code");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let origin = format!("https://localhost:{}", server.addr.port());
    let ask = || {
        ferris_idea_web::client::post(
            server.addr,
            "localhost",
            &c.ca,
            &origin,
            "/auth/passkey/register/options",
            &json!({"enrolment": code}),
        )
        .unwrap()
    };
    let (status, body) = ask();
    assert!(status.starts_with("HTTP/1.1 200"), "{status} {body}");
    assert_eq!(body["user"]["name"], "Ada Lovelace");
    let (status, _) = ask();
    assert!(status.starts_with("HTTP/1.1 401"), "{status}");
    drop(server);

    let audit = crate::sealed_audit(&state);
    let target = format!("person:{ada} (Ada Lovelace)");
    for action in ["person.add", "enrolment.create"] {
        let line = audit.lines().find(|l| l.contains(action)).unwrap();
        assert!(line.contains(&target), "{line}");
    }
    assert_eq!(audit.matches("enrolment.create").count(), 1);
    assert!(!audit.contains(&code), "the code is in no record");
}

#[test]
fn a_missing_folder_a_bad_name_and_stray_options_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("typo");
    let out = serve(&missing, &["--add-person", "Ada"]);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(!missing.exists(), "no new state folder is made");
    let out = serve(dir.path(), &["--add-person", " "]);
    assert!(!out.status.success());
    for args in [
        &["--enrol-minutes", "5"][..],
        &["--enrol", "prs_a", "--enrol-minutes", "0"],
        &["--enrol", "prs_a", "--enrol-minutes", "1441"],
    ] {
        let out = serve(dir.path(), args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", said(&out));
    }
}

/// Without a usable key store there is no audit entry, so nobody is added (exit 78).
#[cfg(unix)]
#[test]
fn nobody_is_added_without_the_audit_log() {
    use std::os::unix::fs::PermissionsExt;
    let state = tempfile::tempdir().unwrap();
    let keys = state.path().join("identity-keys");
    std::fs::create_dir(&keys).unwrap();
    std::fs::set_permissions(&keys, std::fs::Permissions::from_mode(0o755)).unwrap();
    for args in [["--add-person", "Ada"], ["--make-admin", "prs_ada"]] {
        let out = serve(state.path(), &args);
        assert_eq!(out.status.code(), Some(78), "{}", said(&out));
    }
    assert!(!state.path().join("identity/people.bin").exists());
}

/// AK-40: the passkey of a lost device is found by its name and last use and removed, the only one
/// not by accident; a person is removed; each with its audit entry.
#[test]
fn the_owner_removes_a_lost_passkey_and_a_person() {
    use ferris_idea_identity::people::Passkey;
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path();
    let added = serve(state, &["--add-person", "Ada"]);
    let ada = String::from_utf8(added.stdout).unwrap().trim().to_owned();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    {
        let identity = ferris_idea_serve::identity::open(state, false).unwrap();
        let mut people = identity.people().unwrap();
        for (id, name, used) in [
            ("01", "Phone\u{1b}[2J", now - 3 * 86400),
            ("02", "Laptop", now),
        ] {
            let key = json!({"id": id.repeat(16), "alg": -7, "key": "", "counter": 0,
                "backup": [false, false], "name": name, "created": 0, "last_used": used,
                "cloned": false});
            let key: Passkey = serde_json::from_value(key).unwrap();
            people.add_passkey(&ada, key, now).unwrap();
        }
    }
    // The list alone: a debug build also warns about its key file on standard error.
    let list = || String::from_utf8(serve(state, &["--passkeys", &ada]).stdout).unwrap();
    let listed = list();
    let label = |name: &str| {
        let line = listed.lines().find(|l| l.contains(name)).unwrap();
        line.split_whitespace().next().unwrap().to_owned()
    };
    let (phone, laptop) = (
        label("used 3 days ago  Phone?[2J"),
        label("used today  Laptop"),
    );
    let remove = |label: &str, more: &[&str]| {
        serve(state, &[&["--remove-passkey", &ada, label], more].concat())
    };
    let out = remove(&phone, &[]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(!said(&out).contains("--enrol"), "{}", said(&out));
    let out = remove(&laptop, &[]);
    assert!(!out.status.success());
    assert!(said(&out).contains("--last-passkey"), "{}", said(&out));
    assert!(list().contains(&laptop));
    let out = remove(&laptop, &["--last-passkey"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains(&format!("--enrol {ada}")),
        "{}",
        said(&out)
    );
    assert_eq!(list(), "");

    let out = serve(state, &["--remove-person", &ada]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(!said(&serve(state, &["--people"])).contains(&ada));
    assert!(
        !serve(state, &["--enrol", &ada, "--enrol-file", "x"])
            .status
            .success()
    );
    let stray = serve(state, &["--last-passkey"]);
    assert_eq!(stray.status.code(), Some(2));

    let audit = crate::sealed_audit(state);
    for (action, target) in [
        ("passkey.remove", phone.as_str()),
        ("passkey.remove", &laptop),
        ("person.remove", "(Ada)"),
    ] {
        let found = audit
            .lines()
            .any(|l| l.contains(action) && l.contains(target));
        assert!(found, "{action} {target}: {audit}");
    }
    assert_eq!(audit.matches("passkey.remove").count(), 2);
}

/// AK-46: the owner names administrators; the last one is neither revoked nor removed; without the
/// audit log nobody becomes one; each change is one record.
#[test]
fn the_owner_names_administrators_and_the_last_one_stays() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path();
    let add = |name: &str| {
        let added = serve(state, &["--add-person", name]);
        String::from_utf8(added.stdout).unwrap().trim().to_owned()
    };
    let (ada, bob) = (add("Ada"), add("Bob"));
    let done = |args: &[&str]| {
        let out = serve(state, args);
        assert!(out.status.success(), "{args:?}: {}", said(&out));
        said(&out)
    };
    let last = |args: &[&str]| {
        let out = serve(state, args);
        assert!(!out.status.success(), "{args:?}: {}", said(&out));
        assert!(said(&out).contains("last administrator"), "{}", said(&out));
        assert!(said(&out).contains("--make-admin"), "{}", said(&out));
    };
    assert!(!done(&["--people"]).contains("administrator"));
    done(&["--make-admin", &ada]);
    done(&["--make-admin", &ada]);
    assert!(done(&["--people"]).contains("Ada  administrator"));
    last(&["--revoke-admin", &ada]);
    last(&["--remove-person", &ada]);
    done(&["--make-admin", &bob]);
    done(&["--revoke-admin", &ada]);
    let people = done(&["--people"]);
    assert!(people.contains("Bob  administrator") && !people.contains("Ada  administrator"));
    last(&["--remove-person", &bob]);
    done(&["--remove-person", &ada]);
    for who in [ada.as_str(), "prs_nobody"] {
        assert!(!serve(state, &["--make-admin", who]).status.success());
    }
    let missing = state.join("missing");
    assert!(!serve(&missing, &["--make-admin", &bob]).status.success());
    assert!(!missing.exists());

    let audit = crate::sealed_audit(state);
    let count = |action: &str| audit.matches(&format!("\"action\":\"{action}\"")).count();
    assert_eq!(count("person.admin"), 2, "{audit}");
    assert_eq!(count("person.admin_revoke"), 1, "{audit}");
    assert_eq!(count("person.remove"), 1, "{audit}");
}
