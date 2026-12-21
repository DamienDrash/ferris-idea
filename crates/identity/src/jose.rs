//! JWS and JWK for ID tokens (`SPEC-0385` behaviours 3 and 8, RFC 7515, RFC 7517, RFC 7518,
//! RFC 8037, RFC 8725): a strict compact-serialization parser, a key set that keeps only public
//! signing keys of the allowed types, and signature checks with `ring`. `none`, every `HS*` and
//! headers that point elsewhere for keys are refused before any key is looked at.

use data_encoding::BASE64URL_NOPAD;
use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use serde_json::{Map, Value};

use crate::IdentityError;

/// The longest token accepted.
pub const MAX_TOKEN: usize = 16 * 1024;
/// The longest key set accepted.
pub const MAX_JWKS: usize = 64 * 1024;
/// The most keys kept from a set.
pub const MAX_KEYS: usize = 32;

/// A signature algorithm an ID token may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Alg {
    /// RSASSA-PKCS1-v1_5 with SHA-256.
    Rs256,
    /// RSASSA-PSS with SHA-256.
    Ps256,
    /// ECDSA P-256 with SHA-256.
    Es256,
    /// Ed25519.
    EdDsa,
}

impl Alg {
    /// Every allowed algorithm.
    pub const ALL: [Alg; 4] = [Alg::Rs256, Alg::Ps256, Alg::Es256, Alg::EdDsa];

    /// Its name in a JOSE header.
    pub fn name(self) -> &'static str {
        match self {
            Alg::Rs256 => "RS256",
            Alg::Ps256 => "PS256",
            Alg::Es256 => "ES256",
            Alg::EdDsa => "EdDSA",
        }
    }

    /// The algorithm called `name`, `None` for everything not allowed (`none`, `HS256`, …).
    pub fn parse(name: &str) -> Option<Alg> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// A public signing key from a key set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublicKey {
    /// RSA modulus and exponent, big endian without leading zeros.
    Rsa {
        /// Modulus.
        n: Vec<u8>,
        /// Exponent.
        e: Vec<u8>,
    },
    /// P-256, the uncompressed point `04 ‖ x ‖ y`.
    P256(Vec<u8>),
    /// Ed25519, 32 bytes.
    Ed25519(Vec<u8>),
}

/// A key with its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jwk {
    /// `kid`, when the set gives one.
    pub kid: Option<String>,
    /// The key.
    pub key: PublicKey,
}

fn refused(what: impl Into<String>) -> IdentityError {
    IdentityError::Refused(what.into())
}

fn b64(v: &Value) -> Option<Vec<u8>> {
    BASE64URL_NOPAD.decode(v.as_str()?.as_bytes()).ok()
}

/// Whether `n` is an RSA modulus of 2048 to 8192 bits without leading zero bytes.
pub(crate) fn rsa_modulus_ok(n: &[u8]) -> bool {
    let Some(first) = n.first().filter(|b| **b != 0) else {
        return false;
    };
    let bits = n.len() * 8 - first.leading_zeros() as usize;
    (2048..=8192).contains(&bits)
}

/// Whether `point` (uncompressed, 65 bytes) is a point on P-256: `ring` checks the peer's point
/// of a key agreement, so one agreement with a throwaway key tells.
pub(crate) fn p256_point_ok(point: &[u8]) -> bool {
    use ring::agreement::{ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey, agree_ephemeral};
    let Ok(mine) = EphemeralPrivateKey::generate(&ECDH_P256, &ring::rand::SystemRandom::new())
    else {
        return false;
    };
    agree_ephemeral(mine, &UnparsedPublicKey::new(&ECDH_P256, point), |_| ()).is_ok()
}

const PRIVATE: [&str; 8] = ["d", "p", "q", "dp", "dq", "qi", "oth", "k"];

fn parse_key(k: &Map<String, Value>) -> Option<Jwk> {
    if k.get("use").is_some_and(|u| u != "sig") {
        return None;
    }
    let key = match k.get("kty")?.as_str()? {
        "RSA" => {
            let n = b64(k.get("n")?)?;
            let e = b64(k.get("e")?)?;
            (rsa_modulus_ok(&n) && e == [1, 0, 1]).then_some(PublicKey::Rsa { n, e })?
        }
        "EC" if k.get("crv")? == "P-256" => {
            let (x, y) = (b64(k.get("x")?)?, b64(k.get("y")?)?);
            let point = [&[4u8][..], &x, &y].concat();
            (x.len() == 32 && y.len() == 32 && p256_point_ok(&point))
                .then_some(PublicKey::P256(point))?
        }
        "OKP" if k.get("crv")? == "Ed25519" => {
            let x = b64(k.get("x")?)?;
            (x.len() == 32).then_some(PublicKey::Ed25519(x))?
        }
        _ => return None,
    };
    let kid = k.get("kid").and_then(Value::as_str).map(str::to_owned);
    Some(Jwk { kid, key })
}

/// The usable keys of a JWKS document (behaviour 3): a set with any private member is refused as
/// a whole; keys of another use, type, curve, size or exponent are left out.
pub fn parse_jwks(bytes: &[u8]) -> Result<Vec<Jwk>, IdentityError> {
    if bytes.len() > MAX_JWKS {
        return Err(refused("the key set is larger than 64 KiB"));
    }
    let doc: Value =
        serde_json::from_slice(bytes).map_err(|_| refused("the key set is not JSON"))?;
    let keys = doc
        .get("keys")
        .and_then(Value::as_array)
        .ok_or_else(|| refused("the key set has no `keys`"))?;
    let mut out = Vec::new();
    for k in keys {
        let k = k
            .as_object()
            .ok_or_else(|| refused("a key is not an object"))?;
        if PRIVATE.iter().any(|m| k.contains_key(*m)) {
            return Err(refused("the key set holds a private key; it is not used"));
        }
        if let Some(jwk) = parse_key(k) {
            if out.len() == MAX_KEYS {
                return Err(refused("the key set has more than 32 usable keys"));
            }
            out.push(jwk);
        }
    }
    Ok(out)
}

/// A compact JWS whose header passed the checks; its signature is not yet verified.
#[derive(Debug, Clone)]
pub struct Jws {
    /// The algorithm.
    pub alg: Alg,
    /// `kid`, when the header names one.
    pub kid: Option<String>,
    /// The decoded payload.
    pub payload: Vec<u8>,
    signing_input: Vec<u8>,
    signature: Vec<u8>,
}

/// Parses a compact JWS (behaviour 8): three base64url parts without padding, a header object
/// with an allowed `alg`, no `crit`, `jku`, `x5u`, `jwk` or `x5c`, and `typ` `JWT` if any.
pub fn parse(token: &str) -> Result<Jws, IdentityError> {
    if token.len() > MAX_TOKEN {
        return Err(refused("the token is larger than 16 KiB"));
    }
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts[..] else {
        return Err(refused("the token does not have three parts"));
    };
    let decode = |part: &str, what: &str| {
        BASE64URL_NOPAD
            .decode(part.as_bytes())
            .map_err(|_| refused(format!("the token's {what} is not base64url")))
    };
    let header: Map<String, Value> = serde_json::from_slice(&decode(h, "header")?)
        .map_err(|_| refused("the token's header is not a JSON object"))?;
    let alg = header.get("alg").and_then(Value::as_str).unwrap_or("");
    let alg =
        Alg::parse(alg).ok_or_else(|| refused(format!("the algorithm {alg:?} is not accepted")))?;
    for name in ["crit", "jku", "x5u", "jwk", "x5c"] {
        if header.contains_key(name) {
            return Err(refused(format!("the token's header has `{name}`")));
        }
    }
    let typ = header.get("typ").map(|t| t.as_str().unwrap_or(""));
    if typ.is_some_and(|t| !t.eq_ignore_ascii_case("JWT")) {
        return Err(refused("the token's `typ` is not JWT"));
    }
    let kid = match header.get("kid") {
        None => None,
        Some(Value::String(k)) => Some(k.clone()),
        Some(_) => return Err(refused("the token's `kid` is not a string")),
    };
    Ok(Jws {
        alg,
        kid,
        payload: decode(p, "payload")?,
        signing_input: format!("{h}.{p}").into_bytes(),
        signature: decode(s, "signature")?,
    })
}

impl Jws {
    /// The key of `keys` for this token: by `kid`, or the only key of the right type when the
    /// token names none.
    pub fn key<'a>(&self, keys: &'a [Jwk]) -> Result<&'a Jwk, IdentityError> {
        let fits = |k: &&Jwk| self.fits(&k.key);
        match &self.kid {
            Some(kid) => keys
                .iter()
                .find(|k| k.kid.as_deref() == Some(kid))
                .filter(fits)
                .ok_or_else(|| {
                    refused("no key of the provider fits the token's `kid` and algorithm")
                }),
            None => {
                let mut fitting = keys.iter().filter(fits);
                match (fitting.next(), fitting.next()) {
                    (Some(k), None) => Ok(k),
                    _ => Err(refused(
                        "the token names no `kid` and the key is not unique",
                    )),
                }
            }
        }
    }

    fn fits(&self, key: &PublicKey) -> bool {
        matches!(
            (self.alg, key),
            (Alg::Rs256 | Alg::Ps256, PublicKey::Rsa { .. })
                | (Alg::Es256, PublicKey::P256(_))
                | (Alg::EdDsa, PublicKey::Ed25519(_))
        )
    }

    /// Verifies the signature with `key`.
    pub fn verify(&self, key: &PublicKey) -> Result<(), IdentityError> {
        if !self.fits(key) {
            return Err(refused(
                "the key's type does not match the token's algorithm",
            ));
        }
        let (msg, sig) = (&self.signing_input[..], &self.signature[..]);
        let ok = match (self.alg, key) {
            (Alg::Rs256, PublicKey::Rsa { n, e }) => RsaPublicKeyComponents { n, e }.verify(
                &signature::RSA_PKCS1_2048_8192_SHA256,
                msg,
                sig,
            ),
            (Alg::Ps256, PublicKey::Rsa { n, e }) => RsaPublicKeyComponents { n, e }.verify(
                &signature::RSA_PSS_2048_8192_SHA256,
                msg,
                sig,
            ),
            (Alg::Es256, PublicKey::P256(p)) => {
                UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, p).verify(msg, sig)
            }
            (Alg::EdDsa, PublicKey::Ed25519(p)) => {
                UnparsedPublicKey::new(&signature::ED25519, p).verify(msg, sig)
            }
            _ => {
                return Err(refused(
                    "the key's type does not match the token's algorithm",
                ));
            }
        };
        ok.map_err(|_| refused("the token's signature does not verify"))
    }
}

#[cfg(test)]
mod tests;
