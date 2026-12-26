//! `SPEC-0385` AK-24: a whole run (OIDC sign-in, admission, session, audit records, rotation)
//! leaves no code, verifier, state, nonce, ID token, cookie or KEK in the state folder, in the
//! decrypted audit log or in an error message.

use std::path::Path;
use std::sync::Arc;

use data_encoding::{BASE64, BASE64URL_NOPAD, HEXLOWER};
use serde_json::json;

use crate::audit::{AuditLog, Record};
use crate::jose::parse_jwks;
use crate::oidc::{
    ClientAuth, Provider, ProviderConfig, SignIns, parse_discovery, verify_id_token,
};
use crate::people::{People, Rule};
use crate::sessions::{Method, Sessions};
use crate::testing::TestKey;
use crate::{KeyProvider, KeyRing, MemoryProvider, at_rest};

const ISS: &str = "https://issuer.test";
const NOW: u64 = 1_900_000_000;

fn files(dir: &Path, out: &mut Vec<Vec<u8>>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(std::fs::read(&p).unwrap());
        }
    }
}

fn forms(secret: &[u8]) -> Vec<Vec<u8>> {
    vec![
        secret.to_vec(),
        HEXLOWER.encode(secret).into_bytes(),
        BASE64.encode(secret).into_bytes(),
        BASE64URL_NOPAD.encode(secret).into_bytes(),
    ]
}

#[test]
fn no_secret_leaves_a_whole_run() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(MemoryProvider::default());
    let keys = KeyRing::new(store.clone());
    let key = TestKey::es256();
    let config = ProviderConfig::new("corp", ISS, "ferris", ClientAuth::None)
        .checked()
        .unwrap();
    let doc = json!({"issuer": ISS, "authorization_endpoint": "https://issuer.test/auth",
        "token_endpoint": "https://issuer.test/token", "jwks_uri": "https://issuer.test/jwks",
        "response_types_supported": ["code"], "code_challenge_methods_supported": ["S256"],
        "id_token_signing_alg_values_supported": ["ES256"],
        "authorization_response_iss_parameter_supported": true});
    let meta = parse_discovery(&config, doc.to_string().as_bytes()).unwrap();
    let jwks = json!({"keys": [key.jwk("k")]}).to_string();
    let provider = Provider {
        config,
        meta,
        keys: parse_jwks(jwks.as_bytes()).unwrap(),
    };

    let mut secrets: Vec<Vec<u8>> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let sign_ins = SignIns::default();
    let start = sign_ins
        .start(&provider, "https://ide.test/cb", NOW)
        .unwrap();
    let param = |name: &str| {
        let q = start.url.split_once('?').unwrap().1;
        q.split('&')
            .find_map(|kv| kv.strip_prefix(&format!("{name}=")))
            .unwrap()
            .to_owned()
    };
    let (state, nonce) = (param("state"), param("nonce"));
    let cb = vec![
        (
            "code".to_string(),
            "the-authorization-code-0123456789".to_string(),
        ),
        ("state".to_string(), state.clone()),
        ("iss".to_string(), ISS.to_string()),
    ];
    let req = sign_ins
        .callback(&cb, Some(&start.binding), |_| Some(&provider), NOW)
        .unwrap();
    let verifier = req
        .body
        .split("code_verifier=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    let claims = json!({"iss": ISS, "aud": "ferris", "sub": "sub-1", "exp": NOW + 60,
        "iat": NOW, "nonce": nonce, "email": "ada@corp.test", "email_verified": true});
    let token = key.jws(&json!({"alg": "ES256", "kid": "k"}), &claims);
    let id = verify_id_token(&provider, &token, &req.nonce, NOW).unwrap();
    errors.push(
        verify_id_token(&provider, &token, "other-nonce", NOW)
            .unwrap_err()
            .to_string(),
    );
    errors.push(
        sign_ins
            .callback(&cb, Some(&start.binding), |_| Some(&provider), NOW)
            .err()
            .unwrap()
            .to_string(),
    );

    let mut people = People::load(&dir.path().join("identity"), keys.clone()).unwrap();
    let person = people
        .admit(&id, &[Rule::Subjects(vec!["sub-1".into()])], NOW)
        .unwrap();
    let sessions = Sessions::default();
    let cookie = sessions
        .create(&person, Method::Oidc("corp".into()), NOW)
        .unwrap();

    let log = AuditLog::new(dir.path().join("audit"), keys.clone());
    for action in ["signin.oidc", "session.create", "person.admit"] {
        let r = Record {
            actor: format!("person:{person}"),
            action: action.into(),
            target: "corp".into(),
            outcome: "ok".into(),
            address: "192.0.2.9".into(),
            ..Record::default()
        };
        log.append(r, NOW).unwrap();
    }
    secrets.extend(forms(keys.kek(1).unwrap().as_ref()));
    at_rest::rotate(&keys, dir.path(), &[]).unwrap();
    secrets.extend(forms(keys.kek(2).unwrap().as_ref()));
    log.anchor().unwrap();

    for s in [
        state.as_str(),
        nonce.as_str(),
        start.binding.as_str(),
        cookie.as_str(),
        verifier,
        token.as_str(),
        "the-authorization-code-0123456789",
    ] {
        secrets.push(s.as_bytes().to_vec());
    }
    let mut haystack: Vec<Vec<u8>> = Vec::new();
    files(dir.path(), &mut haystack);
    haystack.push(serde_json::to_vec(&log.records().unwrap()).unwrap());
    haystack.extend(errors.iter().map(|e| e.as_bytes().to_vec()));
    for item in store.items().iter().filter(|i| !i.starts_with("kek-")) {
        haystack.push(store.get(item).unwrap().unwrap().to_vec());
    }
    assert!(haystack.len() >= 8, "the run wrote its files");
    let control = b"signin.oidc";
    assert!(
        haystack
            .iter()
            .any(|h| h.windows(control.len()).any(|w| w == control)),
        "the search sees the decrypted audit records"
    );
    for (i, s) in secrets.iter().enumerate() {
        assert!(s.len() >= 16, "secret {i} is long enough to search for");
        for h in &haystack {
            assert!(
                !h.windows(s.len()).any(|w| w == &s[..]),
                "secret {i} appears in the state, the audit log or a message"
            );
        }
    }
}
