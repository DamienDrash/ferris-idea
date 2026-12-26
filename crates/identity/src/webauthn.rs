//! Passkeys (`SPEC-0385` behaviours 10–16, W3C Web Authentication Level 3): options with user
//! verification and discoverable credentials, single-use challenges bound to their ceremony and
//! person, attestation `none` only, and the checks of §7.1 and §7.2 over client data,
//! authenticator data and signatures (ES256, EdDSA, RS256 with `ring`).

use std::sync::Mutex;

use data_encoding::BASE64URL_NOPAD;
use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use serde_json::{Value, json};

use crate::cbor::{self, Cbor};
use crate::jose::{p256_point_ok, rsa_modulus_ok};
use crate::sessions::SessionRef;
use crate::{IdentityError, eq_secret, random};

/// How long a challenge lives, in seconds.
pub const CHALLENGE_SECONDS: u64 = 300;
/// The most challenges waiting at once.
pub const MAX_CHALLENGES: usize = 1024;
/// COSE algorithm ids offered, in order of preference.
pub const ALGS: [i64; 3] = [-7, -8, -257];

const UP: u8 = 0x01;
const UV: u8 = 0x04;
const BE: u8 = 0x08;
const BS: u8 = 0x10;
const AT: u8 = 0x40;
const ED: u8 = 0x80;

fn refused(what: impl Into<String>) -> IdentityError {
    IdentityError::Refused(what.into())
}

/// The relying party: the server's host name and its origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelyingParty {
    /// The RP ID.
    pub id: String,
    /// The one origin accepted, `https://<host>[:port]`.
    pub origin: String,
}

impl RelyingParty {
    /// The relying party of `host` served on `port` (behaviour 10).
    pub fn new(host: &str, port: u16) -> Self {
        let origin = if port == 443 {
            format!("https://{host}")
        } else {
            format!("https://{host}:{port}")
        };
        Self {
            id: host.into(),
            origin,
        }
    }
}

/// A stored passkey's public part (behaviour 13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    /// The credential id.
    pub id: Vec<u8>,
    /// The COSE algorithm.
    pub alg: i64,
    /// The key: the uncompressed point for ES256, 32 bytes for EdDSA, `n` for RS256.
    pub key: Vec<u8>,
    /// The signature counter.
    pub counter: u32,
    /// Backup eligible.
    pub backup_eligible: bool,
    /// Backed up.
    pub backed_up: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Ceremony {
    Register(Vec<u8>),
    SignIn,
    /// An admin releases the sign-in `.0` for commands in the room `.1` (`SPEC-0323` behaviour 104).
    Release(String, String),
}

struct Challenge {
    value: Vec<u8>,
    ceremony: Ceremony,
    /// The session that asked for it (behaviour 13); an enrolment and a sign-in have none.
    session: Option<SessionRef>,
    expires: u64,
}

/// The challenges waiting, in memory only.
#[derive(Default)]
pub struct Challenges(Mutex<Vec<Challenge>>);

impl Challenges {
    fn issue(
        &self,
        ceremony: Ceremony,
        session: Option<SessionRef>,
        now: u64,
    ) -> Result<String, IdentityError> {
        let value = random::<32>()?.to_vec();
        let text = BASE64URL_NOPAD.encode(&value);
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|c| c.expires > now);
        if all.len() >= MAX_CHALLENGES {
            all.remove(0);
        }
        all.push(Challenge {
            value,
            ceremony,
            session,
            expires: now + CHALLENGE_SECONDS,
        });
        Ok(text)
    }

    /// Takes the challenge out, whatever happens next (single use), and checks its ceremony;
    /// answers the session that asked for it.
    fn take(
        &self,
        value: &[u8],
        ceremony: &Ceremony,
        now: u64,
    ) -> Result<Option<SessionRef>, IdentityError> {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let at = all.iter().position(|c| eq_secret(&c.value, value));
        let c = at
            .map(|i| all.remove(i))
            .ok_or_else(|| refused("the challenge is unknown or was used"))?;
        if c.expires <= now {
            return Err(refused("the challenge expired"));
        }
        if c.ceremony != *ceremony {
            return Err(refused(
                "the challenge belongs to another ceremony or person",
            ));
        }
        Ok(c.session)
    }

    /// Registration options for the person with `user_handle` (behaviour 11), asked for by
    /// `session` or with an enrolment code.
    pub fn registration_options(
        &self,
        rp: &RelyingParty,
        user_handle: &[u8],
        user_name: &str,
        exclude: &[Vec<u8>],
        session: Option<SessionRef>,
        now: u64,
    ) -> Result<Value, IdentityError> {
        let challenge = self.issue(Ceremony::Register(user_handle.to_vec()), session, now)?;
        let handle = BASE64URL_NOPAD.encode(user_handle);
        Ok(json!({
            "challenge": challenge,
            "rp": {"id": rp.id, "name": rp.id},
            "user": {"id": handle, "name": user_name, "displayName": user_name},
            "pubKeyCredParams": ALGS.iter().map(|a| json!({"type": "public-key", "alg": a})).collect::<Vec<_>>(),
            "authenticatorSelection": {"residentKey": "required", "requireResidentKey": true, "userVerification": "required"},
            "attestation": "none",
            "excludeCredentials": exclude.iter().map(|id| json!({"type": "public-key", "id": BASE64URL_NOPAD.encode(id)})).collect::<Vec<_>>(),
            "timeout": CHALLENGE_SECONDS * 1000,
        }))
    }

    /// Sign-in options (behaviour 14).
    pub fn sign_in_options(&self, rp: &RelyingParty, now: u64) -> Result<Value, IdentityError> {
        self.assertion_options(rp, Ceremony::SignIn, now)
    }

    /// Options of the check that releases `sign_in` for commands in `room` (`SPEC-0323` behaviour
    /// 104).
    pub fn release_options(
        &self,
        rp: &RelyingParty,
        sign_in: &SessionRef,
        room: &str,
        now: u64,
    ) -> Result<Value, IdentityError> {
        let ceremony = Ceremony::Release(sign_in.id().to_owned(), room.to_owned());
        self.assertion_options(rp, ceremony, now)
    }

    fn assertion_options(
        &self,
        rp: &RelyingParty,
        ceremony: Ceremony,
        now: u64,
    ) -> Result<Value, IdentityError> {
        let challenge = self.issue(ceremony, None, now)?;
        Ok(
            json!({"challenge": challenge, "rpId": rp.id, "userVerification": "required",
                  "timeout": CHALLENGE_SECONDS * 1000}),
        )
    }
}

/// Checks the client data JSON and takes its challenge (behaviours 13, 15); answers the session
/// that asked for the challenge.
fn client_data(
    rp: &RelyingParty,
    challenges: &Challenges,
    json: &[u8],
    kind: &str,
    ceremony: &Ceremony,
    now: u64,
) -> Result<Option<SessionRef>, IdentityError> {
    let cd: Value =
        serde_json::from_slice(json).map_err(|_| refused("the client data is not JSON"))?;
    let challenge = cd
        .get("challenge")
        .and_then(Value::as_str)
        .and_then(|c| BASE64URL_NOPAD.decode(c.as_bytes()).ok())
        .ok_or_else(|| refused("the client data has no challenge"))?;
    let session = challenges.take(&challenge, ceremony, now)?;
    if cd.get("type").and_then(Value::as_str) != Some(kind) {
        return Err(refused(format!("the client data's type is not {kind}")));
    }
    if cd.get("origin").and_then(Value::as_str) != Some(rp.origin.as_str()) {
        return Err(refused("the client data's origin is not this server"));
    }
    if cd.get("crossOrigin").and_then(Value::as_bool) == Some(true) || cd.get("topOrigin").is_some()
    {
        return Err(refused("the ceremony ran in a frame of another origin"));
    }
    Ok(session)
}

struct AuthData<'a> {
    flags: u8,
    counter: u32,
    attested: &'a [u8],
}

fn auth_data<'a>(
    rp: &RelyingParty,
    data: &'a [u8],
    attested: bool,
) -> Result<AuthData<'a>, IdentityError> {
    if data.len() < 37 {
        return Err(refused("the authenticator data is too short"));
    }
    let rp_hash = ring::digest::digest(&ring::digest::SHA256, rp.id.as_bytes());
    if data[..32] != *rp_hash.as_ref() {
        return Err(refused(
            "the authenticator data is for another relying party",
        ));
    }
    let flags = data[32];
    if flags & UP == 0 || flags & UV == 0 {
        return Err(refused(
            "the authenticator did not check presence and verification of the person",
        ));
    }
    if flags & ED != 0 {
        return Err(refused("authenticator extensions are not accepted"));
    }
    if flags & BS != 0 && flags & BE == 0 {
        return Err(refused(
            "the authenticator data's backup flags are inconsistent",
        ));
    }
    if (flags & AT != 0) != attested {
        return Err(refused(
            "the authenticator data's credential flag is wrong for this ceremony",
        ));
    }
    let counter = u32::from_be_bytes([data[33], data[34], data[35], data[36]]);
    let rest = &data[37..];
    if !attested && !rest.is_empty() {
        return Err(refused("bytes follow the authenticator data"));
    }
    Ok(AuthData {
        flags,
        counter,
        attested: rest,
    })
}

fn bytes_of(v: Option<&Cbor>) -> Option<&[u8]> {
    match v {
        Some(Cbor::Bytes(b)) => Some(b),
        _ => None,
    }
}

/// The algorithm and key of a COSE key (behaviour 13).
fn cose_key(key: &Cbor) -> Result<(i64, Vec<u8>), IdentityError> {
    let int = |k| match key.int_key(k) {
        Some(Cbor::Int(i)) => Some(*i),
        _ => None,
    };
    let bad = || refused("the public key is not an accepted COSE key");
    match (int(1), int(3)) {
        (Some(2), Some(-7)) if int(-1) == Some(1) => {
            let (x, y) = (
                bytes_of(key.int_key(-2)).ok_or_else(bad)?,
                bytes_of(key.int_key(-3)).ok_or_else(bad)?,
            );
            let point = [&[4u8][..], x, y].concat();
            (x.len() == 32 && y.len() == 32 && p256_point_ok(&point))
                .then_some((-7, point))
                .ok_or_else(bad)
        }
        (Some(1), Some(-8)) if int(-1) == Some(6) => {
            let x = bytes_of(key.int_key(-2)).ok_or_else(bad)?;
            (x.len() == 32).then(|| (-8, x.to_vec())).ok_or_else(bad)
        }
        (Some(3), Some(-257)) => {
            let n = bytes_of(key.int_key(-1)).ok_or_else(bad)?;
            let e = bytes_of(key.int_key(-2)).ok_or_else(bad)?;
            (rsa_modulus_ok(n) && e == [1, 0, 1])
                .then(|| (-257, n.to_vec()))
                .ok_or_else(bad)
        }
        _ => Err(bad()),
    }
}

/// Checks a registration (behaviour 13) of the person with `user_handle`; `taken` tells whether
/// a credential id is registered to anyone already, `live` whether the session that asked for the
/// options still is.
#[allow(clippy::too_many_arguments)]
pub fn verify_registration(
    rp: &RelyingParty,
    challenges: &Challenges,
    user_handle: &[u8],
    client_data_json: &[u8],
    attestation_object: &[u8],
    taken: impl Fn(&[u8]) -> bool,
    live: impl Fn(&SessionRef) -> bool,
    now: u64,
) -> Result<Credential, IdentityError> {
    let ceremony = Ceremony::Register(user_handle.to_vec());
    let session = client_data(
        rp,
        challenges,
        client_data_json,
        "webauthn.create",
        &ceremony,
        now,
    )?;
    let att = cbor::decode(attestation_object)?;
    if att.text_key("fmt") != Some(&Cbor::Text("none".into())) {
        return Err(refused("only attestation `none` is accepted"));
    }
    if att.text_key("attStmt") != Some(&Cbor::Map(Vec::new())) {
        return Err(refused("attestation `none` must have an empty statement"));
    }
    let Cbor::Map(m) = &att else {
        return Err(refused("the attestation is not a map"));
    };
    if m.len() != 3 {
        return Err(refused("the attestation has other members"));
    }
    let data = bytes_of(att.text_key("authData"))
        .ok_or_else(|| refused("the attestation has no authData"))?;
    let ad = auth_data(rp, data, true)?;
    let rest = ad.attested;
    if rest.len() < 18 {
        return Err(refused("the credential data is too short"));
    }
    let id_len = usize::from(u16::from_be_bytes([rest[16], rest[17]]));
    if !(16..=1023).contains(&id_len) || rest.len() < 18 + id_len {
        return Err(refused("the credential id has a wrong length"));
    }
    let id = rest[18..18 + id_len].to_vec();
    let (key, used) = cbor::decode_prefix(&rest[18 + id_len..])?;
    if 18 + id_len + used != rest.len() {
        return Err(refused("bytes follow the credential's public key"));
    }
    let (alg, key) = cose_key(&key)?;
    if taken(&id) {
        return Err(refused("the credential is registered already"));
    }
    // Last, so that nothing lies between this look and the caller's record.
    if session.is_some_and(|s| !live(&s)) {
        return Err(refused(
            "the session that started this registration is over; sign in again",
        ));
    }
    Ok(Credential {
        id,
        alg,
        key,
        counter: ad.counter,
        backup_eligible: ad.flags & BE != 0,
        backed_up: ad.flags & BS != 0,
    })
}

/// Why a sign-in failed: `cloned` when the counter did not increase (behaviour 16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInRefused {
    /// The reason.
    pub error: IdentityError,
    /// The passkey must be marked as possibly cloned.
    pub cloned: bool,
}

impl From<IdentityError> for SignInRefused {
    fn from(error: IdentityError) -> Self {
        Self {
            error,
            cloned: false,
        }
    }
}

/// Checks a sign-in with `credential` of the person with `owner_handle` (behaviours 15, 16) and
/// answers the new counter.
#[allow(clippy::too_many_arguments)]
pub fn verify_sign_in(
    rp: &RelyingParty,
    challenges: &Challenges,
    credential: &Credential,
    owner_handle: &[u8],
    client_data_json: &[u8],
    authenticator_data: &[u8],
    sig: &[u8],
    user_handle: Option<&[u8]>,
    now: u64,
) -> Result<u32, SignInRefused> {
    let a = Assertion {
        client_data_json,
        authenticator_data,
        signature: sig,
        user_handle,
    };
    verify_assertion(
        rp,
        challenges,
        credential,
        owner_handle,
        &a,
        &Ceremony::SignIn,
        now,
    )
}

/// [`verify_sign_in`] for the options [`Challenges::release_options`] made for `sign_in` and `room`:
/// any other challenge is refused.
#[allow(clippy::too_many_arguments)]
pub(crate) fn verify_release(
    rp: &RelyingParty,
    challenges: &Challenges,
    credential: &Credential,
    owner_handle: &[u8],
    a: &Assertion<'_>,
    sign_in: &SessionRef,
    room: &str,
    now: u64,
) -> Result<u32, SignInRefused> {
    let ceremony = Ceremony::Release(sign_in.id().to_owned(), room.to_owned());
    verify_assertion(rp, challenges, credential, owner_handle, a, &ceremony, now)
}

/// What the browser hands over of a passkey check, beside the credential id.
pub(crate) struct Assertion<'a> {
    pub(crate) client_data_json: &'a [u8],
    pub(crate) authenticator_data: &'a [u8],
    pub(crate) signature: &'a [u8],
    pub(crate) user_handle: Option<&'a [u8]>,
}

fn verify_assertion(
    rp: &RelyingParty,
    challenges: &Challenges,
    credential: &Credential,
    owner_handle: &[u8],
    a: &Assertion<'_>,
    ceremony: &Ceremony,
    now: u64,
) -> Result<u32, SignInRefused> {
    let (client_data_json, authenticator_data, sig) =
        (a.client_data_json, a.authenticator_data, a.signature);
    client_data(
        rp,
        challenges,
        client_data_json,
        "webauthn.get",
        ceremony,
        now,
    )?;
    let ad = auth_data(rp, authenticator_data, false)?;
    if a.user_handle.is_some_and(|h| !eq_secret(h, owner_handle)) {
        return Err(refused("the passkey belongs to another person").into());
    }
    let cd_hash = ring::digest::digest(&ring::digest::SHA256, client_data_json);
    let msg = [authenticator_data, cd_hash.as_ref()].concat();
    let key = &credential.key;
    let ok = match credential.alg {
        -7 => UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, key).verify(&msg, sig),
        -8 => UnparsedPublicKey::new(&signature::ED25519, key).verify(&msg, sig),
        -257 => RsaPublicKeyComponents {
            n: &key[..],
            e: &[1u8, 0, 1][..],
        }
        .verify(&signature::RSA_PKCS1_2048_8192_SHA256, &msg, sig),
        _ => return Err(refused("the passkey's algorithm is not accepted").into()),
    };
    ok.map_err(|_| refused("the passkey's signature does not verify"))?;
    if (credential.counter != 0 || ad.counter != 0) && ad.counter <= credential.counter {
        return Err(SignInRefused {
            error: refused("the passkey's counter did not increase: it may have been copied"),
            cloned: true,
        });
    }
    Ok(ad.counter)
}

#[cfg(test)]
mod tests;
