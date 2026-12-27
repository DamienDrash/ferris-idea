//! Short-lived OIDC credentials for workspaces (`SPEC-0387` behaviours 24–26): the server is an
//! OIDC issuer whose ES256 tokens a cloud's workload identity federation exchanges for its own
//! short-lived credentials, so no workspace holds a static key.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use data_encoding::BASE64URL_NOPAD;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Longest token life, in seconds.
pub const MAX_LIFETIME: u64 = 15 * 60;
/// Default token life, in seconds.
pub const DEFAULT_LIFETIME: u64 = 5 * 60;
/// How long the previous key stays in the JWKS after a rotation, in seconds.
pub const OVERLAP: u64 = 24 * 60 * 60;
/// How long a key signs before [`Issuer::rotate_when_old`] makes the next one, in seconds.
pub const KEY_AGE: u64 = 90 * 24 * 60 * 60;
/// The key file in the server's `keys/` folder.
pub const KEY_FILE: &str = "oidc-signing.json";

/// Why the issuer refused.
#[derive(Debug, thiserror::Error)]
pub enum OidcError {
    /// The audience is not in the organisation's list.
    #[error("the audience `{0}` is not in the organisation's list")]
    Audience(String),
    /// A lifetime of 0 or above 15 minutes.
    #[error("a token lives 1 second to 15 minutes")]
    Lifetime,
    /// The key file or folder is not owner-only, or cannot be read or written.
    #[error("{0}")]
    KeyFile(String),
    /// A part of the workload is empty or holds other characters than `[A-Za-z0-9._-]`, which
    /// could make two workloads share a `sub`.
    #[error("the {0} `{1}` must be 1 to 64 of `A`–`Z`, `a`–`z`, `0`–`9`, `.`, `_`, `-`")]
    Workload(&'static str, String),
    /// The system's random generator failed.
    #[error("no random bytes")]
    Random,
}

/// What a token is about (behaviour 25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workload {
    /// The organisation.
    pub organisation: String,
    /// The project.
    pub project: String,
    /// The workspace id.
    pub workspace: String,
}

#[derive(Serialize, Deserialize)]
struct StoredKey {
    pkcs8: String,
    created: u64,
    /// When it stopped signing; `None` for the current key.
    retired: Option<u64>,
}

struct SigningKey {
    kid: String,
    pair: EcdsaKeyPair,
    stored: StoredKey,
}

/// The issuer of one server.
pub struct Issuer {
    issuer: String,
    audiences: Vec<String>,
    path: PathBuf,
    /// The current key first, then retired keys still published.
    keys: Vec<SigningKey>,
    rng: SystemRandom,
}

impl Workload {
    fn check(&self) -> Result<(), OidcError> {
        for (what, v) in [
            ("organisation", &self.organisation),
            ("project", &self.project),
            ("workspace", &self.workspace),
        ] {
            let ok = (1..=64).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
            if !ok {
                return Err(OidcError::Workload(what, v.clone()));
            }
        }
        Ok(())
    }
}

fn b64(bytes: &[u8]) -> String {
    BASE64URL_NOPAD.encode(bytes)
}

/// `x` and `y` of an uncompressed P-256 point.
fn coordinates(public: &[u8]) -> (String, String) {
    (b64(&public[1..33]), b64(&public[33..65]))
}

/// The RFC 7638 thumbprint of a P-256 public key.
fn thumbprint(public: &[u8]) -> String {
    let (x, y) = coordinates(public);
    let canonical = format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#);
    b64(digest(&SHA256, canonical.as_bytes()).as_ref())
}

#[cfg(unix)]
fn owner_only(path: &Path, max_mode: u32) -> Result<(), OidcError> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let meta = fs::symlink_metadata(path)
        .map_err(|e| OidcError::KeyFile(format!("{}: {}", path.display(), e.kind())))?;
    let mode = meta.permissions().mode() & 0o777;
    if meta.file_type().is_symlink()
        || meta.uid() != nix::unistd::getuid().as_raw()
        || mode & !max_mode != 0
    {
        return Err(OidcError::KeyFile(format!(
            "{} must be owned by this user with no access for group or others (mode {mode:o}); the issuer does not start",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(not(unix))]
fn owner_only(path: &Path, _max_mode: u32) -> Result<(), OidcError> {
    Err(OidcError::KeyFile(format!(
        "{}: owner-only key files are checked on Unix only; the issuer does not start here",
        path.display()
    )))
}

impl Issuer {
    /// Opens the issuer for `origin` (the server's `https://` origin) with the organisation's
    /// `audiences`, reading the keys from `keys_dir` (0700) or creating the first one there
    /// (behaviour 26).
    pub fn open(
        origin: &str,
        audiences: Vec<String>,
        keys_dir: &Path,
        now: u64,
    ) -> Result<Self, OidcError> {
        // Off Unix `owner_only` always refuses: here before the folder is made.
        if cfg!(not(unix)) {
            owner_only(keys_dir, 0o700)?;
        }
        if !keys_dir.exists() {
            let mut b = fs::DirBuilder::new();
            b.recursive(true);
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
            b.create(keys_dir)
                .map_err(|e| OidcError::KeyFile(format!("{}: {}", keys_dir.display(), e.kind())))?;
        }
        owner_only(keys_dir, 0o700)?;
        let path = keys_dir.join(KEY_FILE);
        let rng = SystemRandom::new();
        let stored: Vec<StoredKey> = if path.exists() {
            owner_only(&path, 0o600)?;
            let text = fs::read(&path).map_err(|e| OidcError::KeyFile(e.kind().to_string()))?;
            serde_json::from_slice(&text)
                .map_err(|_| OidcError::KeyFile("the key file is damaged".into()))?
        } else {
            Vec::new()
        };
        let mut issuer = Self {
            issuer: format!("{}/oidc", origin.trim_end_matches('/')),
            audiences,
            path,
            keys: Vec::new(),
            rng,
        };
        for s in stored {
            issuer.keys.push(issuer.load(s)?);
        }
        if issuer.keys.is_empty() {
            issuer.rotate(now)?;
        }
        Ok(issuer)
    }

    fn load(&self, stored: StoredKey) -> Result<SigningKey, OidcError> {
        let der = BASE64URL_NOPAD
            .decode(stored.pkcs8.as_bytes())
            .map_err(|_| OidcError::KeyFile("the key file is damaged".into()))?;
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der, &self.rng)
            .map_err(|_| OidcError::KeyFile("the key file is damaged".into()))?;
        let kid = thumbprint(pair.public_key().as_ref());
        Ok(SigningKey { kid, pair, stored })
    }

    /// Rotates when the current key signed for [`KEY_AGE`]; answers whether it did (behaviour 26).
    pub fn rotate_when_old(&mut self, now: u64) -> Result<bool, OidcError> {
        let old = now >= self.keys[0].stored.created.saturating_add(KEY_AGE);
        if old {
            self.rotate(now)?;
        }
        Ok(old)
    }

    /// A new current key; the previous one stays published for [`OVERLAP`] (behaviour 26). When the
    /// new one cannot be written, the previous one goes on signing.
    pub fn rotate(&mut self, now: u64) -> Result<(), OidcError> {
        let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &self.rng)
            .map_err(|_| OidcError::KeyFile("no key could be made".into()))?;
        let key = self.load(StoredKey {
            pkcs8: b64(doc.as_ref()),
            created: now,
            retired: None,
        })?;
        for k in &mut self.keys {
            k.stored.retired.get_or_insert(now);
        }
        self.keys
            .retain(|k| k.stored.retired.is_none_or(|r| now < r + OVERLAP));
        self.keys.insert(0, key);
        self.save().inspect_err(|_| {
            // A key that is on no disk must sign nothing: after a restart nobody could verify it.
            self.keys.remove(0);
            if let Some(k) = self.keys.first_mut() {
                k.stored.retired = None;
            }
        })
    }

    fn save(&self) -> Result<(), OidcError> {
        // Off Unix `owner_only` always refuses: no signing key is written unprotected.
        if cfg!(not(unix)) {
            owner_only(&self.path, 0o600)?;
        }
        let stored: Vec<&StoredKey> = self.keys.iter().map(|k| &k.stored).collect();
        let text = serde_json::to_vec(&stored).expect("keys serialise");
        let tmp = self.path.with_extension("tmp");
        let _ = fs::remove_file(&tmp);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let write =
            |e: std::io::Error| OidcError::KeyFile(format!("writing the key file: {}", e.kind()));
        let mut f = options.open(&tmp).map_err(write)?;
        f.write_all(&text)
            .and_then(|()| f.sync_all())
            .map_err(write)?;
        fs::rename(&tmp, &self.path).map_err(write)
    }

    /// The issuer URL.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The `kid` that signs now.
    pub fn current_kid(&self) -> &str {
        &self.keys[0].kid
    }

    /// `/oidc/.well-known/openid-configuration` (behaviour 24).
    pub fn discovery(&self) -> Value {
        json!({
            "issuer": self.issuer,
            "jwks_uri": format!("{}/jwks", self.issuer),
            "response_types_supported": ["id_token"],
            "subject_types_supported": ["public"],
            "id_token_signing_alg_values_supported": ["ES256"],
            "claims_supported": ["iss", "sub", "aud", "iat", "nbf", "exp", "jti", "organisation", "project", "workspace"]
        })
    }

    /// `/oidc/jwks`: the current key and retired keys within their overlap (behaviour 26).
    pub fn jwks(&self, now: u64) -> Value {
        let keys: Vec<Value> = self
            .keys
            .iter()
            .filter(|k| k.stored.retired.is_none_or(|r| now < r + OVERLAP))
            .map(|k| {
                let (x, y) = coordinates(k.pair.public_key().as_ref());
                json!({"kty": "EC", "crv": "P-256", "x": x, "y": y, "kid": k.kid, "use": "sig", "alg": "ES256"})
            })
            .collect();
        json!({ "keys": keys })
    }

    /// A token for `workload` and `audience`, living `lifetime` seconds from `now` (behaviour 25).
    pub fn token(
        &self,
        workload: &Workload,
        audience: &str,
        lifetime: u64,
        now: u64,
    ) -> Result<String, OidcError> {
        if audience.is_empty() || !self.audiences.iter().any(|a| a == audience) {
            return Err(OidcError::Audience(audience.to_string()));
        }
        if lifetime == 0 || lifetime > MAX_LIFETIME {
            return Err(OidcError::Lifetime);
        }
        workload.check()?;
        let key = &self.keys[0];
        let mut jti = [0u8; 16];
        self.rng.fill(&mut jti).map_err(|_| OidcError::Random)?;
        let header = json!({"alg": "ES256", "typ": "JWT", "kid": key.kid});
        let claims = json!({
            "iss": self.issuer,
            "sub": format!("org:{}:project:{}:workspace:{}", workload.organisation, workload.project, workload.workspace),
            "aud": audience,
            "iat": now,
            "nbf": now,
            "exp": now + lifetime,
            "jti": b64(&jti),
            "organisation": workload.organisation,
            "project": workload.project,
            "workspace": workload.workspace,
        });
        let input = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        let sig = key
            .pair
            .sign(&self.rng, input.as_bytes())
            .map_err(|_| OidcError::KeyFile("signing failed".into()))?;
        Ok(format!("{input}.{}", b64(sig.as_ref())))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
    use std::os::unix::fs::PermissionsExt;

    fn keys_dir() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::set_permissions(d.path(), fs::Permissions::from_mode(0o700)).unwrap();
        d
    }

    fn ws() -> Workload {
        Workload {
            organisation: "acme".into(),
            project: "shop".into(),
            workspace: "k3x9q2m7ab".into(),
        }
    }

    /// Verifies `token` with the JWKS key of its `kid`; answers the claims.
    fn verify(token: &str, jwks: &Value) -> Value {
        let parts: Vec<&str> = token.split('.').collect();
        let header: Value =
            serde_json::from_slice(&BASE64URL_NOPAD.decode(parts[0].as_bytes()).unwrap()).unwrap();
        assert_eq!(header["alg"], "ES256");
        assert_eq!(header["typ"], "JWT");
        let jwk = jwks["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["kid"] == header["kid"])
            .expect("kid in JWKS");
        let mut point = vec![4u8];
        for c in ["x", "y"] {
            point.extend(
                BASE64URL_NOPAD
                    .decode(jwk[c].as_str().unwrap().as_bytes())
                    .unwrap(),
            );
        }
        let sig = BASE64URL_NOPAD.decode(parts[2].as_bytes()).unwrap();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &point)
            .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig)
            .expect("signature");
        serde_json::from_slice(&BASE64URL_NOPAD.decode(parts[1].as_bytes()).unwrap()).unwrap()
    }

    /// SPEC-0387 AK-10.
    #[test]
    fn tokens_verify_with_the_jwks_and_live_minutes() {
        let dir = keys_dir();
        let auds = vec!["sts.amazonaws.com".to_string()];
        let issuer =
            Issuer::open("https://ide.example.org/", auds.clone(), dir.path(), 1000).unwrap();
        let mode = fs::metadata(dir.path().join(KEY_FILE))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let d = issuer.discovery();
        assert_eq!(d["issuer"], "https://ide.example.org/oidc");
        assert_eq!(d["jwks_uri"], "https://ide.example.org/oidc/jwks");
        assert_eq!(d["id_token_signing_alg_values_supported"], json!(["ES256"]));
        let t = issuer
            .token(&ws(), "sts.amazonaws.com", DEFAULT_LIFETIME, 1000)
            .unwrap();
        let c = verify(&t, &issuer.jwks(1000));
        assert_eq!(c["iss"], "https://ide.example.org/oidc");
        assert_eq!(c["sub"], "org:acme:project:shop:workspace:k3x9q2m7ab");
        assert_eq!(c["aud"], "sts.amazonaws.com");
        assert_eq!(
            (c["iat"].as_u64(), c["nbf"].as_u64(), c["exp"].as_u64()),
            (Some(1000), Some(1000), Some(1300))
        );
        assert_eq!(c["jti"].as_str().unwrap().len(), 22);
        assert!(c.get("email").is_none() && c.get("name").is_none());
        assert!(matches!(
            issuer.token(&ws(), "other", 60, 1000),
            Err(OidcError::Audience(_))
        ));
        assert!(matches!(
            issuer.token(&ws(), "", 60, 1000),
            Err(OidcError::Audience(_))
        ));
        assert!(matches!(
            issuer.token(&ws(), "sts.amazonaws.com", MAX_LIFETIME + 1, 1000),
            Err(OidcError::Lifetime)
        ));
        // A workload part with `:` could make two workloads share a `sub`.
        let tricky = Workload {
            organisation: "acme:project:x".into(),
            ..ws()
        };
        assert!(matches!(
            issuer.token(&tricky, "sts.amazonaws.com", 60, 1000),
            Err(OidcError::Workload("organisation", _))
        ));

        // The key survives a restart; a rotation publishes both keys, new tokens use the new one.
        let old_kid = issuer.current_kid().to_string();
        drop(issuer);
        let mut issuer = Issuer::open("https://ide.example.org", auds, dir.path(), 2000).unwrap();
        assert_eq!(issuer.current_kid(), old_kid);
        issuer.rotate(2000).unwrap();
        assert_ne!(issuer.current_kid(), old_kid);
        let jwks = issuer.jwks(2000);
        assert_eq!(jwks["keys"].as_array().unwrap().len(), 2);
        verify(&t, &jwks);
        let t2 = issuer.token(&ws(), "sts.amazonaws.com", 60, 2000).unwrap();
        verify(&t2, &jwks);
        assert_eq!(
            issuer.jwks(2000 + OVERLAP)["keys"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    /// SPEC-0387 AK-21: a key signs for 90 days, and goes on when the next one cannot be written.
    #[test]
    fn an_old_key_is_replaced_or_goes_on_signing() {
        let dir = keys_dir();
        let auds = vec!["aws".to_string()];
        let mut issuer =
            Issuer::open("https://ide.example.org", auds.clone(), dir.path(), 1000).unwrap();
        let first = issuer.current_kid().to_string();
        let late = 1000 + KEY_AGE;
        assert!(!issuer.rotate_when_old(late - 1).unwrap());
        // A folder in the way of the new file.
        let way = dir.path().join(KEY_FILE).with_extension("tmp");
        fs::create_dir(&way).unwrap();
        assert!(issuer.rotate_when_old(late).is_err());
        assert_eq!(issuer.current_kid(), first);
        // It still signs, stays published beyond the overlap of a retired key, and is the stored one.
        let later = late + 2 * OVERLAP;
        let t = issuer.token(&ws(), "aws", 60, later).unwrap();
        verify(&t, &issuer.jwks(later));
        let stored = Issuer::open("https://ide.example.org", auds, dir.path(), later).unwrap();
        assert_eq!(stored.current_kid(), first);
        fs::remove_dir(&way).unwrap();
        assert!(issuer.rotate_when_old(late).unwrap());
        assert_ne!(issuer.current_kid(), first);
        assert!(!issuer.rotate_when_old(late).unwrap());
        verify(&t, &issuer.jwks(late));
    }

    /// SPEC-0387 AK-10: a key file or folder others can read is refused; a missing folder is made 0700.
    #[test]
    fn a_key_file_others_can_read_is_refused() {
        let parent = keys_dir();
        let made = parent.path().join("keys");
        Issuer::open("https://ide.example.org", vec![], &made, 0).unwrap();
        assert_eq!(
            fs::metadata(&made).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let dir = keys_dir();
        Issuer::open("https://ide.example.org", vec![], dir.path(), 0).unwrap();
        let file = dir.path().join(KEY_FILE);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let err = Issuer::open("https://ide.example.org", vec![], dir.path(), 0)
            .err()
            .unwrap();
        assert!(err.to_string().contains("mode 644"), "{err}");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(Issuer::open("https://ide.example.org", vec![], dir.path(), 0).is_err());
    }
}
