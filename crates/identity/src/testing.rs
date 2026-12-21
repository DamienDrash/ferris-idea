//! A local test issuer for the tests (`SPEC-0385` AK-3): ES256 and Ed25519 keys made by `ring`
//! at run time, their JWKs, and compact JWS signed with them. No key is stored anywhere.

use data_encoding::BASE64URL_NOPAD;
use ring::rand::SystemRandom;
use ring::signature::{self, EcdsaKeyPair, Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};

/// A signing key of the test issuer.
pub(crate) enum TestKey {
    Es256(EcdsaKeyPair),
    EdDsa(Ed25519KeyPair),
}

pub(crate) fn b64(bytes: &[u8]) -> String {
    BASE64URL_NOPAD.encode(bytes)
}

impl TestKey {
    pub(crate) fn es256() -> Self {
        let rng = SystemRandom::new();
        let alg = &signature::ECDSA_P256_SHA256_FIXED_SIGNING;
        let doc = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
        Self::Es256(EcdsaKeyPair::from_pkcs8(alg, doc.as_ref(), &rng).unwrap())
    }

    pub(crate) fn eddsa() -> Self {
        let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Self::EdDsa(Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap())
    }

    pub(crate) fn alg(&self) -> &'static str {
        match self {
            Self::Es256(_) => "ES256",
            Self::EdDsa(_) => "EdDSA",
        }
    }

    /// The public JWK with `kid`.
    pub(crate) fn jwk(&self, kid: &str) -> Value {
        match self {
            Self::Es256(k) => {
                let p = k.public_key().as_ref();
                json!({"kty":"EC","crv":"P-256","kid":kid,"use":"sig","x":b64(&p[1..33]),"y":b64(&p[33..65])})
            }
            Self::EdDsa(k) => {
                json!({"kty":"OKP","crv":"Ed25519","kid":kid,"x":b64(k.public_key().as_ref())})
            }
        }
    }

    /// `msg` signed in the form the algorithm uses (fixed `r ‖ s` for ECDSA).
    pub(crate) fn sign(&self, msg: &[u8]) -> Vec<u8> {
        match self {
            Self::Es256(k) => k.sign(&SystemRandom::new(), msg).unwrap().as_ref().to_vec(),
            Self::EdDsa(k) => k.sign(msg).as_ref().to_vec(),
        }
    }

    /// A compact JWS of `claims` with `header`.
    pub(crate) fn jws(&self, header: &Value, claims: &Value) -> String {
        let input = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        format!("{input}.{}", b64(&self.sign(input.as_bytes())))
    }
}
