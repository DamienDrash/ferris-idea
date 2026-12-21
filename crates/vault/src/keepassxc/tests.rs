//! SPEC-0353 v10 AK-16 against a stand-in for KeePassXC that speaks its browser protocol over a
//! socket in a private test folder; never the user's own KeePassXC or database.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::TEST_SOCKET;
use crate::nacl_box::{KeyPair, NONCE, SharedKey, increment};
use crate::password_manager::{Manager, Source};
use crate::{Agent, Kind, MemoryKeyStore, NewEntry, Scope, Use, UseRequest, Vault, VaultError};

const UUID: &str = "0123456789abcdef0123456789abcdef";
const DENIED_UUID: &str = "ffffffffffffffffffffffffffffffff";
/// Values made for the test, not credentials.
const PASSWORD: &str = "dummy-keepassxc-0123456789";
const USERNAME: &str = "dummy-login-name";

/// What the stand-in remembers across connections, as KeePassXC keeps it in its database.
#[derive(Default)]
struct Database {
    associations: HashMap<String, String>,
    locked: bool,
    actions: Vec<String>,
    connections: usize,
}

fn b64(b: &[u8]) -> String {
    super::BASE64.encode(b)
}

fn nonce(v: &Value) -> [u8; NONCE] {
    super::BASE64
        .decode(v["nonce"].as_str().unwrap().as_bytes())
        .unwrap()
        .try_into()
        .unwrap()
}

/// Serves one connection the way KeePassXC's `BrowserAction` does.
fn serve(stream: UnixStream, db: &Mutex<Database>) {
    let host = KeyPair::generate().unwrap();
    let mut shared = None;
    let mut out = &stream;
    let send = |out: &mut &UnixStream, v: Value| out.write_all(v.to_string().as_bytes()).unwrap();
    for message in serde_json::Deserializer::from_reader(&stream).into_iter::<Value>() {
        let Ok(message) = message else { return };
        let action = message["action"].as_str().unwrap().to_owned();
        db.lock().unwrap().actions.push(action.clone());
        let n = nonce(&message);
        if action == "change-public-keys" {
            let client: [u8; 32] = super::BASE64
                .decode(message["publicKey"].as_str().unwrap().as_bytes())
                .unwrap()
                .try_into()
                .unwrap();
            shared = Some(SharedKey::new(&host, &client).unwrap());
            send(
                &mut out,
                json!({"action": action, "publicKey": b64(&host.public),
                "nonce": b64(&increment(&n)), "version": "2.7.9", "success": "true"}),
            );
            continue;
        }
        assert_eq!(message["triggerUnlock"], "true");
        let key: &SharedKey = shared.as_ref().unwrap();
        let sealed = super::BASE64
            .decode(message["message"].as_str().unwrap().as_bytes())
            .unwrap();
        let inner: Value = serde_json::from_slice(&key.open(&n, &sealed).unwrap()).unwrap();
        let error = |code: &str| json!({"action": action, "errorCode": code, "error": "stand-in"});
        let reply = {
            let mut d = db.lock().unwrap();
            if d.locked {
                // The person unlocks KeePassXC in its own window; it tells every client.
                d.locked = false;
                send(&mut out, error("1"));
                send(&mut out, json!({"action": "database-unlocked"}));
                continue;
            }
            match action.as_str() {
                "associate" => {
                    // The person names the connection in KeePassXC's window.
                    d.associations.insert(
                        "person-named".into(),
                        inner["idKey"].as_str().unwrap().into(),
                    );
                    Ok(json!({"id": "person-named", "hash": "h"}))
                }
                "test-associate" | "get-logins" => {
                    let (id, k) = if action == "get-logins" {
                        (&inner["keys"][0]["id"], &inner["keys"][0]["key"])
                    } else {
                        (&inner["id"], &inner["key"])
                    };
                    let known = d.associations.get(id.as_str().unwrap_or_default());
                    if known.map(String::as_str) != k.as_str() {
                        Err(error("8"))
                    } else if action == "test-associate" {
                        Ok(json!({"id": id, "hash": "h"}))
                    } else if inner["url"] == format!("keepassxc://by-uuid/{UUID}") {
                        Ok(json!({"count": 1, "entries": [
                            {"uuid": UUID, "name": "shop db", "login": USERNAME, "password": PASSWORD}
                        ]}))
                    } else {
                        // The person denies access to the entry in KeePassXC's window.
                        Err(error("6"))
                    }
                }
                _ => Err(error("12")),
            }
        };
        match reply {
            Err(e) => send(&mut out, e),
            Ok(mut params) => {
                let next = increment(&n);
                params["success"] = json!("true");
                params["nonce"] = json!(b64(&next));
                params["version"] = json!("2.7.9");
                let sealed = key.seal(&next, params.to_string().as_bytes());
                send(
                    &mut out,
                    json!({"action": action, "message": b64(&sealed), "nonce": b64(&next)}),
                );
            }
        }
    }
}

fn stand_in(dir: &std::path::Path) -> (std::path::PathBuf, Arc<Mutex<Database>>) {
    // Short: a socket path has at most 104 bytes on macOS.
    let socket = dir.join("k").join("s");
    std::fs::create_dir(socket.parent().unwrap()).unwrap();
    std::fs::set_permissions(
        socket.parent().unwrap(),
        std::fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let listener = UnixListener::bind(&socket).unwrap();
    let db = Arc::new(Mutex::new(Database::default()));
    let shared = db.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            shared.lock().unwrap().connections += 1;
            serve(stream.unwrap(), &shared);
        }
    });
    (socket, db)
}

fn entry(name: &str) -> NewEntry {
    NewEntry {
        name: name.into(),
        kind: Kind::Password,
        scope: Scope {
            projects: vec!["/work/shop".into()],
            uses: vec![Use::Database],
            hosts: vec!["127.0.0.1:5432".into()],
        },
        created_by: Agent {
            session: "s1".into(),
            client: "test-client".into(),
        },
        expires_in_days: None,
    }
}

fn db_use() -> UseRequest {
    UseRequest {
        project: "/work/shop".into(),
        form: Use::Database,
        destination: Some("127.0.0.1:5432".into()),
    }
}

fn reference(uuid: &str, field: &str) -> Source {
    Source::new(
        Manager::KeePassXC,
        &format!("keepassxc://by-uuid/{uuid}/{field}"),
    )
    .unwrap()
}

#[test]
fn keepassxc_gives_the_value_after_the_persons_steps_and_is_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let (socket, db) = stand_in(dir.path());
    *TEST_SOCKET.lock().unwrap() = Some(socket.clone());
    let vault = Vault::new(
        dir.path().join("vault"),
        Arc::new(MemoryKeyStore::default()),
    );
    let file = dir.path().join("vault").join("vault.json");

    let meta = vault
        .put_reference(entry("shop-db"), reference(UUID, "password"), 1)
        .unwrap();
    assert!(!meta.seen_by_agent);
    assert_eq!(db.lock().unwrap().connections, 0, "adding runs nothing");

    // First use: KeePassXC is locked, the person unlocks it and names the association.
    db.lock().unwrap().locked = true;
    let (_, value) = vault.value_for_use(&meta.handle, &db_use(), 2).unwrap();
    assert_eq!(value.as_str(), PASSWORD);
    let id_key = db.lock().unwrap().associations["person-named"].clone();
    let stored = std::fs::read_to_string(&file).unwrap();
    assert!(!stored.contains(PASSWORD) && !stored.contains(&id_key));
    assert_eq!(
        db.lock().unwrap().actions,
        ["change-public-keys", "associate", "associate", "get-logins"]
    );

    // Each later use reads again with the kept association and asks for no new one.
    db.lock().unwrap().actions.clear();
    let (_, again) = vault.value_for_use(&meta.handle, &db_use(), 3).unwrap();
    assert_eq!(again.as_str(), PASSWORD);
    assert_eq!(
        db.lock().unwrap().actions,
        ["change-public-keys", "test-associate", "get-logins"]
    );

    // The person removed the association in KeePassXC: the next use asks for a new one.
    db.lock().unwrap().associations.clear();
    vault.value_for_use(&meta.handle, &db_use(), 4).unwrap();
    assert_eq!(db.lock().unwrap().associations.len(), 1);

    let user = vault
        .put_reference(entry("shop-user"), reference(UUID, "username"), 5)
        .unwrap();
    let (_, name) = vault.value_for_use(&user.handle, &db_use(), 6).unwrap();
    assert_eq!(name.as_str(), USERNAME);

    let denied = vault
        .put_reference(entry("other"), reference(DENIED_UUID, "password"), 7)
        .unwrap();
    let e = vault
        .value_for_use(&denied.handle, &db_use(), 8)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("did not allow it in KeePassXC") && e.contains("nothing was used"),
        "{e}"
    );
    assert!(
        !e.contains("stand-in"),
        "KeePassXC's own text stays inside: {e}"
    );

    // Out of scope: nothing is asked of KeePassXC.
    let before = db.lock().unwrap().connections;
    let mut outside = db_use();
    outside.destination = Some("db.example.test:5432".into());
    assert!(matches!(
        vault.value_for_use(&meta.handle, &outside, 9),
        Err(VaultError::Refused(_))
    ));
    assert_eq!(db.lock().unwrap().connections, before);

    // Read-only: nothing but the key exchange, the association and reading was ever sent.
    let d = db.lock().unwrap();
    assert!(d.actions.iter().all(|a| {
        [
            "change-public-keys",
            "associate",
            "test-associate",
            "get-logins",
        ]
        .contains(&a.as_str())
    }));
    drop(d);

    // A socket in a folder others may write to is refused before anything is sent.
    std::fs::set_permissions(
        socket.parent().unwrap(),
        std::fs::Permissions::from_mode(0o777),
    )
    .unwrap();
    let e = vault
        .value_for_use(&meta.handle, &db_use(), 10)
        .unwrap_err()
        .to_string();
    assert!(e.contains("can be written by others"), "{e}");
    *TEST_SOCKET.lock().unwrap() = Some(dir.path().join("none"));
    let e = vault
        .value_for_use(&meta.handle, &db_use(), 11)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("not running or its browser integration is off"),
        "{e}"
    );
    *TEST_SOCKET.lock().unwrap() = None;
}

#[test]
fn only_a_reference_to_one_field_of_one_entry_is_taken() {
    for good in ["password", "username"] {
        assert!(
            Source::new(
                Manager::KeePassXC,
                &format!("keepassxc://by-uuid/{UUID}/{good}")
            )
            .is_ok()
        );
    }
    for bad in [
        format!("keepassxc://by-uuid/{UUID}"),
        format!("keepassxc://by-uuid/{UUID}/notes"),
        format!("keepassxc://by-uuid/{}/password", UUID.to_uppercase()),
        format!("keepassxc://by-uuid/{UUID}0/password"),
        format!("keepassxc://by-uuid/{UUID}/password/x"),
        "https://example.test/x".into(),
        format!("op://Work/{UUID}/password"),
    ] {
        let e = Source::new(Manager::KeePassXC, &bad)
            .unwrap_err()
            .to_string();
        assert!(e.contains("not a KeePassXC reference"), "{bad}: {e}");
    }
    assert_eq!(Manager::from_name("keepassxc"), Some(Manager::KeePassXC));
    let sealed = Zeroizing::new(String::from(
        "{\"reference\":\"keepassxc://by-uuid/x/password\"}",
    ));
    let e = super::read(&format!("keepassxc://by-uuid/{UUID}/password"), &sealed);
    assert!(e.unwrap_err().to_string().contains("for another reference"));
}
