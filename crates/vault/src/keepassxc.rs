//! KeePassXC as a read-only source through its browser-integration protocol (`SPEC-0353` v10
//! behaviour 16b): a local socket of the running, unlocked KeePassXC, every message after the key
//! exchange sealed with NaCl `crypto_box`. The person unlocks KeePassXC, names the association in
//! its own window and allows the entry there; Ferris IDEA never holds the master password, and no
//! session token goes into an environment or a file. Only `change-public-keys`, `associate`,
//! `test-associate` and `get-logins` are ever sent: nothing is written to KeePassXC.

use data_encoding::BASE64;
use serde::{Deserialize, Deserializer, Serialize};
use zeroize::Zeroizing;

use crate::VaultError;

/// The prefix of a KeePassXC reference; KeePassXC finds an entry by its UUID under this address.
pub(crate) const BY_UUID: &str = "keepassxc://by-uuid/";

/// The fields a reference may name.
pub(crate) const FIELDS: [&str; 2] = ["password", "username"];

/// The association with one KeePassXC database, kept sealed in the entry in place of a value.
#[derive(Serialize, Deserialize)]
pub(crate) struct Sealed {
    reference: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    association: Option<Association>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Association {
    /// The name the person gave it in KeePassXC.
    id: String,
    /// The identification key, base64; a bearer secret towards KeePassXC.
    key: String,
}

/// The crate's own tests only: the stand-in's socket instead of KeePassXC's. No other build has
/// such a switch, so nothing but a test can point the vault at another socket.
#[cfg(all(test, unix))]
static TEST_SOCKET: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// The value of `reference` (`keepassxc://by-uuid/<uuid>/<field>`), and the new sealed state when
/// the association changed. `sealed` is what the entry holds: the bare reference before its first
/// use, then the reference with its association.
pub(crate) fn read(
    reference: &str,
    sealed: &str,
) -> Result<(Zeroizing<String>, Option<Zeroizing<String>>), VaultError> {
    let failed = |why: String| {
        VaultError::Refused(format!(
            "KeePassXC could not give the value: {why}; nothing was used"
        ))
    };
    let state: Sealed = if sealed.starts_with('{') {
        serde_json::from_str(sealed)
            .map_err(|_| failed("the entry's association is unreadable".into()))?
    } else {
        Sealed {
            reference: reference.to_owned(),
            association: None,
        }
    };
    if state.reference != reference {
        return Err(failed(
            "the entry's association is for another reference".into(),
        ));
    }
    let (uuid, field) = reference
        .strip_prefix(BY_UUID)
        .and_then(|r| r.split_once('/'))
        .ok_or_else(|| failed("the reference is not a KeePassXC reference".into()))?;
    let (value, association) = session::read(uuid, field, state.association).map_err(failed)?;
    let changed = association.map(|a| {
        Zeroizing::new(
            serde_json::to_string(&Sealed {
                reference: reference.to_owned(),
                association: Some(a),
            })
            .expect("serialisable"),
        )
    });
    Ok((value, changed))
}

/// A string wiped when dropped, read straight from KeePassXC's answer.
#[derive(Default)]
struct Secret(Zeroizing<String>);

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(|s| Secret(Zeroizing::new(s)))
    }
}

#[derive(Deserialize)]
struct Logins {
    #[serde(default)]
    entries: Vec<Login>,
}

#[derive(Deserialize)]
struct Login {
    #[serde(default)]
    uuid: String,
    #[serde(default)]
    login: Secret,
    #[serde(default)]
    password: Secret,
}

mod session {
    use std::io::{BufReader, Read, Write};
    #[cfg(unix)]
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use zeroize::Zeroizing;

    use super::{Association, BASE64, Logins};
    use crate::channel::Stream;
    use crate::nacl_box::{KeyPair, NONCE, SharedKey, increment, random_nonce};
    use crate::password_manager::READ_SECONDS;
    use crate::{VALUE_BYTES, crypto};

    const SOCKET: &str = "org.keepassxc.KeePassXC.BrowserServer";
    /// The most KeePassXC may send in one conversation.
    const MAX_BYTES: u64 = 4 << 20;
    const DATABASE_NOT_OPENED: &str = "1";
    const CANCELLED_OR_DENIED: &str = "6";
    const ASSOCIATION_FAILED: &str = "8";
    const NO_LOGINS_FOUND: &str = "15";
    const ALL_ENTRIES_DENIED: &str = "19";

    pub(super) fn read(
        uuid: &str,
        field: &str,
        association: Option<Association>,
    ) -> Result<(Zeroizing<String>, Option<Association>), String> {
        let stream = open()?;
        let mut talk = Talk::start(&stream)?;
        let (association, changed) = match association {
            Some(a) if talk.test_associate(&a)? => (a, false),
            _ => (talk.associate()?, true),
        };
        let value = talk.get_login(uuid, field, &association)?;
        Ok((value, changed.then_some(association)))
    }

    const NOT_RUNNING: &str = "KeePassXC is not running or its browser integration is off";

    #[cfg(unix)]
    fn open() -> Result<Stream, String> {
        let path = socket()?;
        check_socket(&path)?;
        Stream::connect(&path).map_err(|_| NOT_RUNNING.to_owned())
    }

    /// KeePassXC names its pipe after the user; `connect` refuses one of another user.
    #[cfg(windows)]
    fn open() -> Result<Stream, String> {
        if !crate::channel::OFFERED {
            return Err("KeePassXC's named pipe is not offered on this system".into());
        }
        let user = std::env::var("USERNAME").map_err(|_| NOT_RUNNING.to_owned())?;
        crate::channel::connect(format!("{SOCKET}_{user}").as_ref()).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => {
                "KeePassXC's pipe is refused: it belongs to another user".to_owned()
            }
            _ => NOT_RUNNING.to_owned(),
        })
    }

    #[cfg(unix)]
    fn socket() -> Result<PathBuf, String> {
        #[cfg(test)]
        if let Some(p) = super::TEST_SOCKET
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Ok(p);
        }
        let not_found = || {
            "KeePassXC's socket was not found: start KeePassXC and turn on its browser integration"
                .to_owned()
        };
        if cfg!(target_os = "macos") {
            // KeePassXC asks for the user's temporary folder (`confstr`), as `getconf` does.
            let out = std::process::Command::new("/usr/bin/getconf")
                .arg("DARWIN_USER_TEMP_DIR")
                .env_clear()
                .output()
                .map_err(|_| not_found())?;
            let dir = String::from_utf8(out.stdout).map_err(|_| not_found())?;
            let dir = dir.trim_end().trim_end_matches('/');
            if !out.status.success() || !dir.starts_with('/') {
                return Err(not_found());
            }
            return Ok(Path::new(dir).join(SOCKET));
        }
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
            .ok_or_else(not_found)?;
        let new = runtime.join("app/org.keepassxc.KeePassXC").join(SOCKET);
        Ok(if new.exists() {
            new
        } else {
            runtime.join(SOCKET)
        })
    }

    /// The socket must be one, owned by the user who owns the home folder, in a folder of that
    /// user that nobody else may write to.
    #[cfg(unix)]
    fn check_socket(path: &Path) -> Result<(), String> {
        use std::os::unix::fs::{FileTypeExt, MetadataExt};
        let refused =
            |why: &str| format!("KeePassXC's socket {} is refused: {why}", path.display());
        let real = path.canonicalize().map_err(|_| NOT_RUNNING.to_owned())?;
        let meta = std::fs::metadata(&real).map_err(|e| refused(&e.to_string()))?;
        let folder = real
            .parent()
            .and_then(|p| std::fs::metadata(p).ok())
            .ok_or_else(|| refused("its folder cannot be read"))?;
        let home = std::env::var_os("HOME")
            .and_then(|h| std::fs::metadata(h).ok())
            .ok_or_else(|| refused("the home folder cannot be read"))?;
        if !meta.file_type().is_socket() {
            return Err(refused("it is not a socket"));
        }
        if meta.uid() != home.uid() || folder.uid() != home.uid() {
            return Err(refused("it belongs to another user"));
        }
        if folder.mode() & 0o022 != 0 {
            return Err(refused("its folder can be written by others"));
        }
        Ok(())
    }

    fn b64(bytes: &[u8]) -> String {
        BASE64.encode(bytes)
    }

    fn nonce_of(v: &Value) -> Option<[u8; NONCE]> {
        BASE64
            .decode(v.get("nonce")?.as_str()?.as_bytes())
            .ok()?
            .try_into()
            .ok()
    }

    /// One conversation with KeePassXC over its socket.
    struct Talk<'a> {
        stream: &'a Stream,
        incoming: serde_json::StreamDeserializer<
            'a,
            serde_json::de::IoRead<BufReader<std::io::Take<&'a Stream>>>,
            Value,
        >,
        started: Instant,
        client: KeyPair,
        client_id: String,
        shared: Option<SharedKey>,
    }

    impl<'a> Talk<'a> {
        fn start(stream: &'a Stream) -> Result<Self, String> {
            let incoming =
                serde_json::Deserializer::from_reader(BufReader::new(stream.take(MAX_BYTES)))
                    .into_iter();
            let mut talk = Talk {
                stream,
                incoming,
                started: Instant::now(),
                client: KeyPair::generate()?,
                client_id: b64(&random::<24>()?),
                shared: None,
            };
            let nonce = random_nonce()?;
            talk.send(&json!({
                "action": "change-public-keys",
                "publicKey": b64(&talk.client.public),
                "nonce": b64(&nonce),
                "clientID": talk.client_id,
            }))?;
            let answer = talk.answer("change-public-keys")?;
            error_code(&answer).map_or(Ok(()), |c| Err(format!("KeePassXC answered error {c}")))?;
            if nonce_of(&answer) != Some(increment(&nonce)) {
                return Err("KeePassXC's answer did not match the request".into());
            }
            let host: [u8; 32] = answer
                .get("publicKey")
                .and_then(Value::as_str)
                .and_then(|k| BASE64.decode(k.as_bytes()).ok())
                .and_then(|k| k.try_into().ok())
                .ok_or("KeePassXC sent no public key")?;
            talk.shared = Some(SharedKey::new(&talk.client, &host)?);
            Ok(talk)
        }

        fn shared(&self) -> &SharedKey {
            self.shared.as_ref().expect("keys exchanged in start")
        }

        fn send(&self, message: &Value) -> Result<(), String> {
            let mut stream = self.stream;
            stream
                .write_all(message.to_string().as_bytes())
                .map_err(|_| "the connection to KeePassXC broke".to_owned())
        }

        /// The next message for `action`; notices about locking are skipped, and the time limit
        /// covers the whole conversation, the person's answers in KeePassXC included.
        fn answer(&mut self, action: &str) -> Result<Value, String> {
            loop {
                let left = Duration::from_secs(READ_SECONDS).saturating_sub(self.started.elapsed());
                if left.is_zero() {
                    return Err(format!(
                        "KeePassXC did not answer within {READ_SECONDS} seconds"
                    ));
                }
                self.stream
                    .set_read_timeout(Some(left))
                    .map_err(|e| e.to_string())?;
                let message = match self.incoming.next() {
                    Some(Ok(m)) => m,
                    Some(Err(e)) if e.is_io() => {
                        return Err(format!(
                            "KeePassXC did not answer within {READ_SECONDS} seconds"
                        ));
                    }
                    _ => return Err("KeePassXC's answer was not readable".into()),
                };
                if message.get("action").and_then(Value::as_str) == Some(action) {
                    return Ok(message);
                }
            }
        }

        /// An encrypted request and its decrypted answer. A locked database is unlocked by the
        /// person in KeePassXC's own window; the request is sent again once KeePassXC says so.
        fn request(
            &mut self,
            action: &str,
            mut inner: Value,
        ) -> Result<Zeroizing<Vec<u8>>, String> {
            inner["action"] = json!(action);
            let mut waited = false;
            loop {
                let nonce = random_nonce()?;
                let plain = Zeroizing::new(inner.to_string());
                let sealed = self.shared().seal(&nonce, plain.as_bytes());
                self.send(&json!({
                    "action": action,
                    "message": b64(&sealed),
                    "nonce": b64(&nonce),
                    "clientID": self.client_id,
                    "triggerUnlock": "true",
                }))?;
                let answer = self.answer(action)?;
                match error_code(&answer) {
                    Some(c) if c == DATABASE_NOT_OPENED && !waited => {
                        waited = true;
                        self.answer("database-unlocked")?;
                        continue;
                    }
                    Some(c) if c == DATABASE_NOT_OPENED => return Err("KeePassXC is locked".into()),
                    Some(c) => return Err(c),
                    None => {}
                }
                let expected = increment(&nonce);
                let sealed = answer
                    .get("message")
                    .and_then(Value::as_str)
                    .and_then(|m| BASE64.decode(m.as_bytes()).ok());
                let opened = match (nonce_of(&answer), sealed) {
                    (Some(n), Some(s)) if n == expected => self.shared().open(&expected, &s),
                    _ => None,
                }
                .ok_or("KeePassXC's answer did not match the request")?;
                let head: Value = serde_json::from_slice(&opened).unwrap_or(Value::Null);
                let ok = head.get("success").and_then(Value::as_str) == Some("true")
                    && nonce_of(&head) == Some(expected);
                return if ok {
                    Ok(opened)
                } else {
                    Err("KeePassXC's answer did not match the request".into())
                };
            }
        }

        fn test_associate(&mut self, a: &Association) -> Result<bool, String> {
            match self.request("test-associate", json!({"id": a.id, "key": a.key})) {
                Ok(_) => Ok(true),
                Err(c) if c == ASSOCIATION_FAILED => Ok(false),
                Err(e) => Err(reason(e)),
            }
        }

        /// A new association: KeePassXC asks the person to name it.
        fn associate(&mut self) -> Result<Association, String> {
            let key = b64(&random::<32>()?);
            let answer = self
                .request(
                    "associate",
                    json!({"key": b64(&self.client.public), "idKey": key}),
                )
                .map_err(|e| match e.as_str() {
                    CANCELLED_OR_DENIED => {
                        "the person did not allow the connection in KeePassXC".to_owned()
                    }
                    _ => reason(e),
                })?;
            let head: Value = serde_json::from_slice(&answer).unwrap_or(Value::Null);
            let id = head
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .ok_or("KeePassXC named no association")?;
            Ok(Association {
                id: id.to_owned(),
                key,
            })
        }

        fn get_login(
            &mut self,
            uuid: &str,
            field: &str,
            a: &Association,
        ) -> Result<Zeroizing<String>, String> {
            let answer = self
                .request(
                    "get-logins",
                    json!({
                        "url": format!("{}{uuid}", super::BY_UUID),
                        "keys": [{"id": a.id, "key": a.key}],
                    }),
                )
                .map_err(|e| match e.as_str() {
                    NO_LOGINS_FOUND | ALL_ENTRIES_DENIED | CANCELLED_OR_DENIED => {
                        "the entry does not exist or the person did not allow it in KeePassXC"
                            .to_owned()
                    }
                    _ => reason(e),
                })?;
            let logins: Logins = serde_json::from_slice(&answer)
                .map_err(|_| "KeePassXC's answer was not readable".to_owned())?;
            let mut found = logins.entries.into_iter().filter(|e| e.uuid == uuid);
            let (Some(mut entry), None) = (found.next(), found.next()) else {
                return Err("KeePassXC gave not exactly the one entry".into());
            };
            let value = match field {
                "username" => std::mem::take(&mut entry.login.0),
                _ => std::mem::take(&mut entry.password.0),
            };
            let (min, max) = VALUE_BYTES;
            if value.len() < min || value.len() > max || value.contains('\0') {
                return Err(format!(
                    "the value has not {min} to {max} bytes of text (shorter values cannot be redacted reliably)"
                ));
            }
            Ok(value)
        }
    }

    fn error_code(answer: &Value) -> Option<String> {
        answer.get("errorCode").map(|c| match c {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
    }

    /// The person-facing reason of an error code; KeePassXC's own text stays inside.
    fn reason(e: String) -> String {
        if e.chars().all(|c| c.is_ascii_digit()) {
            format!("KeePassXC answered error {e}")
        } else {
            e
        }
    }

    fn random<const N: usize>() -> Result<[u8; N], String> {
        crypto::random::<N>().map_err(|e| e.to_string())
    }
}

#[cfg(all(test, unix))]
mod tests;
