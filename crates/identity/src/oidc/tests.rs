//! `SPEC-0385` AK-1, AK-5, AK-6, AK-7 against a local test issuer (no network, no account).

use serde_json::{Value, json};

use super::*;
use crate::testing::TestKey;

const ISS: &str = "https://issuer.test/realm";
const CLIENT: &str = "ferris-client";
const REDIRECT: &str = "https://ide.test:8443/auth/oidc/callback";
const NOW: u64 = 1_900_000_000;

fn config(auth: ClientAuth) -> ProviderConfig {
    ProviderConfig::new("corp", ISS, CLIENT, auth)
        .checked()
        .unwrap()
}

fn discovery() -> Value {
    json!({
        "issuer": ISS,
        "authorization_endpoint": "https://issuer.test/realm/auth",
        "token_endpoint": "https://issuer.test/realm/token",
        "jwks_uri": "https://issuer.test/realm/certs",
        "response_types_supported": ["code", "id_token"],
        "code_challenge_methods_supported": ["plain", "S256"],
        "id_token_signing_alg_values_supported": ["RS256", "ES256", "HS256"],
        "authorization_response_iss_parameter_supported": true
    })
}

struct Issuer {
    key: TestKey,
    provider: Provider,
}

impl Issuer {
    fn new() -> Self {
        let key = TestKey::es256();
        let cfg = config(ClientAuth::None);
        let meta = parse_discovery(&cfg, discovery().to_string().as_bytes()).unwrap();
        let set = json!({"keys": [key.jwk("k1")]}).to_string();
        let keys = jose::parse_jwks(set.as_bytes()).unwrap();
        Self {
            key,
            provider: Provider {
                config: cfg,
                meta,
                keys,
            },
        }
    }
    fn claims(&self, nonce: &str) -> Value {
        json!({"iss": ISS, "aud": CLIENT, "sub": "248289761001", "exp": NOW + 300, "iat": NOW - 5,
               "nonce": nonce, "name": "Ada", "email": "ada@corp.test", "email_verified": true})
    }
    fn token(&self, claims: &Value) -> String {
        self.key.jws(&json!({"alg": "ES256", "kid": "k1"}), claims)
    }
}

fn param(url: &str, name: &str) -> String {
    let q = url.split_once('?').unwrap().1;
    q.split('&')
        .find_map(|kv| kv.strip_prefix(&format!("{name}=")))
        .unwrap()
        .to_owned()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn the_discovery_document_is_checked_field_by_field() {
    let cfg = config(ClientAuth::None);
    let meta = parse_discovery(&cfg, discovery().to_string().as_bytes()).unwrap();
    assert_eq!(meta.algs, [Alg::Rs256, Alg::Es256], "HS256 is dropped");
    assert!(meta.iss_parameter);
    for (field, value, why) in [
        (
            "issuer",
            json!("https://issuer.test/realm/"),
            "another `issuer`",
        ),
        (
            "issuer",
            json!("https://evil.test/realm"),
            "another `issuer`",
        ),
        ("token_endpoint", json!("http://issuer.test/token"), "https"),
        (
            "jwks_uri",
            json!("https://user@issuer.test/certs"),
            "plain https",
        ),
        (
            "authorization_endpoint",
            json!("https://issuer.test/a#x"),
            "plain https",
        ),
        ("response_types_supported", json!(["id_token"]), "`code`"),
        ("code_challenge_methods_supported", json!(["plain"]), "S256"),
        (
            "id_token_signing_alg_values_supported",
            json!(["HS256", "none"]),
            "none of",
        ),
    ] {
        let mut doc = discovery();
        doc[field] = value;
        let err = parse_discovery(&cfg, doc.to_string().as_bytes()).unwrap_err();
        assert!(err.to_string().contains(why), "{field}: {err}");
    }
    let mut doc = discovery();
    doc.as_object_mut().unwrap().remove("jwks_uri");
    assert!(parse_discovery(&cfg, doc.to_string().as_bytes()).is_err());
    assert!(parse_discovery(&cfg, &vec![b' '; MAX_DOCUMENT + 1]).is_err());
    for issuer in [
        "http://issuer.test",
        "https://issuer.test?x=1",
        "https://",
        "https://a b",
    ] {
        let bad = ProviderConfig {
            issuer: issuer.into(),
            ..cfg.clone()
        };
        assert!(bad.checked().is_err(), "{issuer}");
    }
    assert_eq!(
        config(ClientAuth::None).discovery_url(),
        "https://issuer.test/realm/.well-known/openid-configuration"
    );
}

#[test]
fn a_sign_in_carries_pkce_and_the_token_request_its_verifier() {
    let i = Issuer::new();
    let sign_ins = SignIns::default();
    let start = sign_ins.start(&i.provider, REDIRECT, NOW).unwrap();
    assert!(
        start
            .url
            .starts_with("https://issuer.test/realm/auth?response_type=code&")
    );
    assert_eq!(param(&start.url, "client_id"), CLIENT);
    assert_eq!(param(&start.url, "redirect_uri"), form_encode(REDIRECT));
    assert_eq!(param(&start.url, "scope"), "openid%20email%20profile");
    assert_eq!(param(&start.url, "code_challenge_method"), "S256");
    let state = param(&start.url, "state");
    let nonce = param(&start.url, "nonce");
    let challenge = param(&start.url, "code_challenge");
    assert_eq!([state.len(), nonce.len(), challenge.len()], [43, 43, 43]);

    let cb = pairs(&[("code", "abc/123"), ("state", &state), ("iss", ISS)]);
    let req = sign_ins
        .callback(
            &cb,
            Some(&start.binding),
            |id| (id == "corp").then_some(&i.provider),
            NOW + 1,
        )
        .unwrap();
    assert_eq!(req.url, "https://issuer.test/realm/token");
    assert_eq!(*req.nonce, nonce);
    assert!(req.basic_secret_item.is_none());
    let body = req.body.as_str();
    assert!(
        body.contains("grant_type=authorization_code&code=abc%2F123&"),
        "{body}"
    );
    assert!(body.contains(&format!("redirect_uri={}", form_encode(REDIRECT))));
    assert!(body.ends_with(&format!("client_id={CLIENT}")));
    let verifier = body
        .split("code_verifier=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    let digest = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
    assert_eq!(BASE64URL_NOPAD.encode(digest.as_ref()), challenge);
    assert_eq!(sign_ins.waiting(), 0);

    // A confidential client names its key store item, never a secret.
    let mut secret = Issuer::new();
    secret.provider.config = config(ClientAuth::SecretBasic {
        item: "oidc-corp".into(),
    });
    let start = sign_ins.start(&secret.provider, REDIRECT, NOW).unwrap();
    let cb = pairs(&[
        ("code", "c"),
        ("state", &param(&start.url, "state")),
        ("iss", ISS),
    ]);
    let req = sign_ins
        .callback(&cb, Some(&start.binding), |_| Some(&secret.provider), NOW)
        .unwrap();
    assert_eq!(req.basic_secret_item.as_deref(), Some("oidc-corp"));
    assert!(!req.body.contains("client_id"));

    let response = json!({"token_type": "bearer", "id_token": "x.y.z",
                          "access_token": "AT", "refresh_token": "RT"});
    assert_eq!(
        *id_token_of(response.to_string().as_bytes()).unwrap(),
        "x.y.z"
    );
    assert!(id_token_of(br#"{"token_type":"mac","id_token":"x"}"#).is_err());
    assert!(id_token_of(br#"{"token_type":"Bearer"}"#).is_err());
}

#[test]
fn a_callback_is_refused_unless_it_belongs_to_a_live_sign_in_of_this_browser() {
    let i = Issuer::new();
    let sign_ins = SignIns::default();
    let find = |id: &str| (id == "corp").then_some(&i.provider);
    let begin = || {
        let s = sign_ins.start(&i.provider, REDIRECT, NOW).unwrap();
        (param(&s.url, "state"), s.binding)
    };
    let run = |extra: &[(&str, &str)], state: &str, binding: Option<&str>, at: u64| {
        let mut cb = pairs(extra);
        cb.push(("state".into(), state.into()));
        sign_ins.callback(&cb, binding, find, at).map(|_| ())
    };
    let ok = [("code", "c"), ("iss", ISS)];

    let (state, binding) = begin();
    run(&ok, &state, Some(&binding), NOW).unwrap();
    let used = run(&ok, &state, Some(&binding), NOW).unwrap_err();
    assert!(used.to_string().contains("unknown or was used"), "{used}");
    assert!(run(&ok, "made-up", Some(&binding), NOW).is_err());

    for (extra, binding_ok, at, why) in [
        (&ok[..], false, NOW, "another browser"),
        (&ok[..], true, NOW + PENDING_SECONDS, "expired"),
        (&[("code", "c")][..], true, NOW, "no `iss`"),
        (
            &[("code", "c"), ("iss", "https://evil.test")][..],
            true,
            NOW,
            "another provider",
        ),
        (
            &[("error", "access_denied<script>"), ("iss", ISS)][..],
            true,
            NOW,
            "`access_deniedscript`",
        ),
        (&[("iss", ISS)][..], true, NOW, "no `code`"),
        (
            &[("code", "a"), ("code", "b"), ("iss", ISS)][..],
            true,
            NOW,
            "twice",
        ),
    ] {
        let (state, binding) = begin();
        let other = "another-browsers-cookie".to_string();
        let b = if binding_ok { &binding } else { &other };
        let err = run(extra, &state, Some(b), at).unwrap_err();
        assert!(err.to_string().contains(why), "{why}: {err}");
        assert!(
            run(&ok, &state, Some(&binding), NOW).is_err(),
            "single use after `{why}`"
        );
    }
    let (state, _) = begin();
    assert!(run(&ok, &state, None, NOW).is_err(), "no binding cookie");
}

#[test]
fn at_most_256_sign_ins_wait() {
    let i = Issuer::new();
    let sign_ins = SignIns::default();
    let first = sign_ins.start(&i.provider, REDIRECT, NOW).unwrap();
    for _ in 0..MAX_PENDING {
        sign_ins.start(&i.provider, REDIRECT, NOW).unwrap();
    }
    assert_eq!(sign_ins.waiting(), MAX_PENDING);
    let cb = pairs(&[
        ("code", "c"),
        ("state", &param(&first.url, "state")),
        ("iss", ISS),
    ]);
    assert!(
        sign_ins
            .callback(&cb, Some(&first.binding), |_| Some(&i.provider), NOW)
            .is_err()
    );
}

#[test]
fn the_id_token_checks_refuse_each_counter_example() {
    let i = Issuer::new();
    let good = i.claims("n-1");
    let id = verify_id_token(&i.provider, &i.token(&good), "n-1", NOW).unwrap();
    assert_eq!((id.iss.as_str(), id.sub.as_str()), (ISS, "248289761001"));
    assert_eq!(
        (id.email.as_deref(), id.email_verified),
        (Some("ada@corp.test"), true)
    );

    let with = |k: &str, v: Value| {
        let mut c = good.clone();
        c[k] = v;
        c
    };
    let without = |k: &str| {
        let mut c = good.clone();
        c.as_object_mut().unwrap().remove(k);
        c
    };
    for (claims, why) in [
        (with("iss", json!("https://issuer.test/other")), "`iss`"),
        (with("aud", json!([CLIENT, "other-client"])), "`aud`"),
        (with("aud", json!("other-client")), "`aud`"),
        (with("azp", json!("other-client")), "`azp`"),
        (with("exp", json!(NOW - SKEW)), "expired"),
        (without("exp"), "expired"),
        (with("iat", json!(NOW + SKEW + 1)), "`iat`"),
        (with("iat", json!(NOW - MAX_AGE - 1)), "`iat`"),
        (with("nbf", json!(NOW + SKEW + 1)), "`nbf`"),
        (with("nonce", json!("n-2")), "`nonce`"),
        (without("nonce"), "`nonce`"),
        (without("sub"), "`sub`"),
        (with("sub", json!("x".repeat(256))), "`sub`"),
    ] {
        let err = verify_id_token(&i.provider, &i.token(&claims), "n-1", NOW).unwrap_err();
        assert!(err.to_string().contains(why), "{why}: {err}");
    }
    // Within the skew the token is accepted.
    for c in [
        with("exp", json!(NOW - SKEW + 1)),
        with("iat", json!(NOW + SKEW)),
        with("nbf", json!(NOW + SKEW)),
        with("aud", json!([CLIENT])),
        with("azp", json!(CLIENT)),
    ] {
        verify_id_token(&i.provider, &i.token(&c), "n-1", NOW).unwrap();
    }
    // A key the provider does not have, and an algorithm it does not advertise.
    let stranger = TestKey::es256().jws(&json!({"alg": "ES256", "kid": "k1"}), &good);
    assert!(verify_id_token(&i.provider, &stranger, "n-1", NOW).is_err());
    let ed = TestKey::eddsa().jws(&json!({"alg": "EdDSA", "kid": "k1"}), &good);
    let err = verify_id_token(&i.provider, &ed, "n-1", NOW).unwrap_err();
    assert!(
        err.to_string().contains("does not sign with EdDSA"),
        "{err}"
    );
    // No refusal repeats the token.
    let token = i.token(&with("nonce", json!("n-2")));
    let err = verify_id_token(&i.provider, &token, "n-1", NOW).unwrap_err();
    assert!(!err.to_string().contains(&token[..20]));
}

/// AK-25: `allow_classic_tls` is off unless set, and when set it is visible.
#[test]
fn classic_tls_is_a_named_key_off_by_default() {
    let strict = config(ClientAuth::None);
    assert!(!strict.allow_classic_tls);
    assert_eq!(strict.transport(), Transport::HybridPostQuantum);
    assert_eq!(strict.start_warning(), None);
    assert_eq!(strict.audit_action(), "signin.oidc");

    let loose = ProviderConfig {
        allow_classic_tls: true,
        ..strict.clone()
    }
    .checked()
    .unwrap();
    assert_eq!(loose.transport(), Transport::ClassicTls13Allowed);
    let warning = loose.start_warning().unwrap();
    assert!(
        warning.contains("`corp`") && warning.contains("allow_classic_tls"),
        "{warning}"
    );
    assert_eq!(loose.audit_action(), "signin.oidc.classic_tls");
    // The key belongs to one provider: another one keeps the hybrid group.
    let other = ProviderConfig::new("other", "https://other.test", CLIENT, ClientAuth::None);
    assert_eq!(other.transport(), Transport::HybridPostQuantum);
}
