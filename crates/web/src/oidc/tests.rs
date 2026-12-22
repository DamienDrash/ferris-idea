//! `SPEC-0385` behaviours 1–9, 19 and 28 against a stand-in provider over TLS: a whole sign-in, what
//! is refused, the key set's one new fetch per 5 minutes and the 24 hours of the discovery document.

use std::collections::BTreeMap;
use std::sync::Mutex as StdMutex;

use ferris_idea_identity::oidc::ClientAuth;
use ferris_idea_identity::sessions::Sessions;
use ferris_idea_identity::{KeyRing, MemoryProvider};
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use super::*;
use crate::fetch::tests::{Pki, key, ok, pki, rt};

const NOW: u64 = 1_800_000_000;
const ORIGIN: &str = "https://ide.test:8443";

fn b64(bytes: &[u8]) -> String {
    let text = crate::assets::base64(bytes);
    text.replace('+', "-").replace('/', "_").replace('=', "")
}

/// The provider's side: its signing key and its name, the answers by path, and what was asked.
#[derive(Default)]
struct Fake {
    answers: BTreeMap<&'static str, String>,
    asked: Vec<String>,
}

struct World {
    fake: Arc<StdMutex<Fake>>,
    issuer: String,
    providers: Arc<Providers>,
    pki: Pki,
    records: Arc<StdMutex<Vec<String>>>,
    identity: Arc<Identity>,
    _dir: tempfile::TempDir,
}

struct Signer(&'static str, Ed25519KeyPair);

impl Signer {
    fn new(kid: &'static str) -> Self {
        let random = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&random).unwrap();
        Self(kid, Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap())
    }

    fn key_set(&self) -> String {
        let x = b64(self.1.public_key().as_ref());
        json!({"keys": [{"kty": "OKP", "crv": "Ed25519", "use": "sig", "kid": self.0, "x": x}]})
            .to_string()
    }

    /// The token endpoint's answer with an ID token of `sub` for `nonce`.
    fn token(&self, issuer: &str, sub: &str, nonce: &str, now: u64) -> String {
        let header = json!({"alg": "EdDSA", "kid": self.0}).to_string();
        let claims = json!({"iss": issuer, "aud": "ide", "sub": sub, "name": "Dee",
            "nonce": nonce, "iat": now, "exp": now + 300})
        .to_string();
        let signed = format!("{}.{}", b64(header.as_bytes()), b64(claims.as_bytes()));
        let signature = b64(self.1.sign(signed.as_bytes()).as_ref());
        json!({"token_type": "Bearer", "access_token": "at", "id_token": format!("{signed}.{signature}")})
            .to_string()
    }
}

/// Serves the stand-in provider for the life of the runtime.
async fn serve(p: &Pki, fake: Arc<StdMutex<Fake>>) -> u16 {
    let config = crate::tls::server_config(p.chain.clone(), key(p)).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (tcp, _) = listener.accept().await.unwrap();
            let Ok(mut tls) = TlsAcceptor::from(config.clone()).accept(tcp).await else {
                continue;
            };
            let mut seen = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = tls.read(&mut buf).await.unwrap_or(0);
                seen.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&seen).into_owned();
                let whole = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .map_or(0, |n| n.parse().unwrap());
                    body.len() >= length
                });
                if n == 0 || whole {
                    break;
                }
            }
            let request = String::from_utf8_lossy(&seen).into_owned();
            let path = request.split(' ').nth(1).unwrap_or("").to_owned();
            let answer = {
                let mut fake = fake.lock().unwrap();
                fake.asked.push(request);
                fake.answers.get(path.as_str()).cloned()
            };
            let answer = answer.map_or_else(
                || b"HTTP/1.1 500 No\r\nContent-Length: 0\r\n\r\n".to_vec(),
                |body| ok(&body),
            );
            let _ = tls.write_all(&answer).await;
            let _ = tls.shutdown().await;
        }
    });
    port
}

async fn world(signer: &Signer, auth: ClientAuth) -> World {
    let p = pki();
    let fake = Arc::new(StdMutex::new(Fake::default()));
    let issuer = format!("https://localhost:{}", serve(&p, fake.clone()).await);
    let discovery = json!({
        "issuer": issuer, "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"), "jwks_uri": format!("{issuer}/jwks"),
        "response_types_supported": ["code"], "id_token_signing_alg_values_supported": ["EdDSA"],
    });
    {
        let mut fake = fake.lock().unwrap();
        let path = "/.well-known/openid-configuration";
        fake.answers.insert(path, discovery.to_string());
        fake.answers.insert("/jwks", signer.key_set());
    }
    let dir = tempfile::tempdir().unwrap();
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let identity = Arc::new(Identity::new(
        dir.path(),
        keys,
        Arc::new(Sessions::default()),
    ));
    let records = Arc::new(StdMutex::new(Vec::new()));
    let kept = records.clone();
    let settings = Settings {
        config: ProviderConfig::new("corp", &issuer, "ide", auth),
        rules: vec![Rule::Subjects(vec!["42".into()])],
    };
    let providers = Providers::new(
        identity.clone(),
        Arc::new(
            move |who: &str, action: &str, target: &str, outcome: &str, from: &str| {
                let name = who.split(' ').next_back().unwrap_or("");
                let line = format!("{name} {action} {target} {outcome} {from}");
                kept.lock().unwrap().push(line);
                true
            },
        ),
        Arc::new(|item: &str| match item {
            "file:/oidc" => Ok(Zeroizing::new("s3/cret".to_owned())),
            _ => Err("no such secret".into()),
        }),
        ORIGIN,
        vec![settings],
        &p.roots,
    )
    .unwrap();
    World {
        fake,
        issuer,
        providers: Arc::new(providers),
        pki: p,
        records,
        identity,
        _dir: dir,
    }
}

/// A started sign-in: the state, the nonce and the binding cookie.
struct Started {
    state: String,
    nonce: String,
    cookie: String,
}

impl World {
    async fn start(&self, now: u64) -> Result<Started, String> {
        let answer = self
            .providers
            .start(br#"{"provider": "corp"}"#, "192.0.2.1", now)
            .await?;
        let Answer::Cookie(body, cookie) = answer else {
            panic!("no cookie");
        };
        let url = body["url"].as_str().unwrap();
        assert!(
            url.starts_with(&format!("{}/authorize?", self.issuer)),
            "{url}"
        );
        let params = parse_query(url.split_once('?').unwrap().1).unwrap();
        let get = |k: &str| params.iter().find(|(n, _)| n == k).unwrap().1.clone();
        assert_eq!(get("redirect_uri"), format!("{ORIGIN}{CALLBACK}"));
        for part in ["; Secure", "; HttpOnly", "; SameSite=Lax", "; Path=/;"] {
            assert!(cookie.contains(part), "{}", *cookie);
        }
        Ok(Started {
            state: get("state"),
            nonce: get("nonce"),
            cookie: cookie.split(';').next().unwrap().to_owned(),
        })
    }

    async fn back(&self, s: &Started, now: u64) -> Result<Zeroizing<String>, Refusal> {
        let query = format!("code=c%2B1&state={}", s.state);
        self.providers
            .callback(&query, Some(&s.cookie), "192.0.2.1", now)
            .await
    }

    /// Starts a sign-in whose token is `signer`'s for `sub`, and answers its callback.
    async fn sign_in(
        &self,
        signer: &Signer,
        sub: &str,
        now: u64,
    ) -> Result<Zeroizing<String>, Refusal> {
        let started = self.start(now).await.unwrap();
        self.token(signer.token(&self.issuer, sub, &started.nonce, now));
        self.back(&started, now).await
    }

    fn token(&self, answer: String) {
        let mut fake = self.fake.lock().unwrap();
        fake.answers.insert("/token", answer);
    }

    fn asked(&self, path: &str) -> usize {
        let fake = self.fake.lock().unwrap();
        fake.asked.iter().filter(|r| r.contains(path)).count()
    }
}

#[test]
fn a_member_signs_in_and_the_secret_goes_only_to_the_token_endpoint() {
    let signer = Signer::new("k1");
    rt().block_on(async {
        let auth = ClientAuth::SecretBasic {
            item: "file:/oidc".into(),
        };
        let w = world(&signer, auth).await;
        let set = w.sign_in(&signer, "42", NOW).await.ok().unwrap();
        assert!(set.contains("; SameSite=Strict"), "{}", *set);
        let cookie = crate::signed_in::session_cookie(&set).unwrap();
        let session = w.identity.sessions().check(cookie, NOW).unwrap();
        assert_eq!(w.identity.person_name(&session.person).unwrap(), "Dee");
        assert_eq!(
            *w.records.lock().unwrap(),
            [
                "(Dee) person.add provider corp ok 192.0.2.1",
                "(Dee) signin.oidc provider corp ok 192.0.2.1",
            ]
        );
        let fake = w.fake.lock().unwrap();
        let (token, others): (Vec<_>, Vec<_>) = fake
            .asked
            .iter()
            .partition(|r| r.starts_with("POST /token "));
        let basic = crate::assets::base64(b"ide:s3%2Fcret");
        assert_eq!(token.len(), 1);
        assert!(token[0].contains(&format!("Authorization: Basic {basic}\r\n")));
        assert!(token[0].contains("code=c%2B1&") && !token[0].contains("client_id="));
        assert!(others.iter().all(|r| !r.contains("Authorization")));
    });
}

#[test]
fn what_does_not_prove_a_member_signs_nobody_in() {
    let (signer, stranger) = (Signer::new("k1"), Signer::new("k1"));
    rt().block_on(async {
        let w = world(&signer, ClientAuth::None).await;
        let reason = |r: Result<Zeroizing<String>, Refusal>| r.err().unwrap().reason;

        let r = reason(w.sign_in(&signer, "43", NOW).await);
        assert!(r.contains("no membership rule"), "{r}");
        let r = reason(w.sign_in(&stranger, "42", NOW).await);
        assert!(r.contains("provider `corp`"), "{r}");

        // The callback works once and only in the browser that started it.
        let started = w.start(NOW).await.unwrap();
        w.token(signer.token(&w.issuer, "42", &started.nonce, NOW));
        let query = format!("code=c&state={}", started.state);
        for cookie in [None, Some("__Host-ferris-oidc=other")] {
            let asked = w.asked("POST /token");
            let r = w.providers.callback(&query, cookie, "", NOW).await;
            assert!(r.is_err());
            assert_eq!(w.asked("POST /token"), asked, "no code leaves");
        }
        assert!(w.back(&started, NOW).await.is_err(), "used up");

        // An answer for another sign-in, and the provider's own refusal.
        let started = w.start(NOW).await.unwrap();
        w.token(signer.token(&w.issuer, "42", "another", NOW));
        assert!(reason(w.back(&started, NOW).await).contains("nonce"));
        let started = w.start(NOW).await.unwrap();
        let query = format!("error=access_denied%3Cb%3E&state={}", started.state);
        let r = w.providers.callback(&query, Some(&started.cookie), "", NOW);
        let code = r.await.err().unwrap().code.unwrap();
        assert_eq!(code, "access_deniedb");
        assert!(refusal_page(Some(&code)).contains("<code>access_deniedb</code>"));

        assert!(w.identity.people().unwrap().people.is_empty());
        assert!(w.records.lock().unwrap().is_empty());
        let unknown = w.providers.start(br#"{"provider": "x"}"#, "", NOW).await;
        assert!(matches!(unknown, Ok(Answer::Refused(_))));
    });
}

#[test]
fn an_unknown_key_is_looked_up_once_in_five_minutes() {
    let (old, new, next) = (Signer::new("k1"), Signer::new("k2"), Signer::new("k3"));
    rt().block_on(async {
        let w = world(&old, ClientAuth::None).await;
        let keys = |s: &Signer| {
            let mut fake = w.fake.lock().unwrap();
            fake.answers.insert("/jwks", s.key_set());
        };
        assert!(w.sign_in(&old, "42", NOW).await.is_ok());
        keys(&new);
        assert!(w.sign_in(&new, "42", NOW + KEYS_AGAIN - 1).await.is_err());
        assert_eq!(w.asked("/jwks"), 1);
        assert!(w.sign_in(&new, "42", NOW + KEYS_AGAIN).await.is_ok());
        assert_eq!(w.asked("/jwks"), 2);
        keys(&next);
        assert!(w.sign_in(&next, "42", NOW + KEYS_AGAIN + 1).await.is_err());
        assert_eq!((w.asked("/jwks"), w.asked("/.well-known")), (2, 1));

        assert!(w.sign_in(&next, "42", NOW + KEEP).await.is_ok());
        assert_eq!((w.asked("/jwks"), w.asked("/.well-known")), (3, 2));
    });
}

#[test]
fn a_provider_that_names_another_issuer_is_refused_and_not_asked_at_once_again() {
    let signer = Signer::new("k1");
    rt().block_on(async {
        let w = world(&signer, ClientAuth::None).await;
        let path = "/.well-known/openid-configuration";
        let good = w.fake.lock().unwrap().answers[path].clone();
        let other = good.replace(
            &format!("\"issuer\":\"{}\"", w.issuer),
            "\"issuer\":\"https://other.test\"",
        );
        assert_ne!(good, other);
        w.fake.lock().unwrap().answers.insert(path, other);
        let reason = w.start(NOW).await.err().unwrap();
        assert!(
            reason.contains("provider `corp`") && reason.contains("issuer"),
            "{reason}"
        );
        w.fake.lock().unwrap().answers.insert(path, good);
        assert!(w.start(NOW + PAUSE - 1).await.is_err());
        assert_eq!(w.asked(path), 1);
        assert!(w.start(NOW + PAUSE).await.is_ok());
    });
}

#[test]
fn a_query_is_decoded_or_refused() {
    let pairs = parse_query("a=1%2B&b=x+y&c").unwrap();
    let expected = [("a", "1+"), ("b", "x y"), ("c", "")];
    assert!(
        pairs
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .eq(expected)
    );
    for bad in ["a=%", "a=%2", "a=%zz", "a=%ff", "a=%+1"] {
        assert!(parse_query(bad).is_none(), "{bad}");
    }
}

/// Sends one request to the endpoint on `port` and answers all of its answer.
async fn send(w: &World, port: u16, method: &str, path: &str, fields: &str, body: &str) -> String {
    let config = fetch::client(w.pki.roots.clone(), false).unwrap();
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
    let mut tls = tokio_rustls::TlsConnector::from(config)
        .connect(name, tcp)
        .await
        .unwrap();
    let length = match method {
        "POST" => format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ),
        _ => String::new(),
    };
    let request =
        format!("{method} {path} HTTP/1.1\r\nHost: localhost:{port}\r\n{fields}{length}\r\n{body}");
    tls.write_all(request.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    let _ = tls.read_to_end(&mut out).await;
    String::from_utf8(out).unwrap()
}

/// SPEC-0385 behaviours 5, 6, 19, 23 and 52 over the wire: the page learns the providers, a start
/// from another origin is refused, the callback sets the session cookie and leads back to the page,
/// a refused one sets none, and a server without providers has none of the routes.
#[test]
fn the_routes_sign_in_over_the_wire() {
    use crate::{Limits, WebConfig, listen, signed_in::SignedIn};
    use ferris_idea_session::{Backend, BackendConfig, Right};
    let signer = Signer::new("k1");
    let rt = rt();
    let w = rt.block_on(world(&signer, ClientAuth::None));
    let folder = tempfile::tempdir().unwrap();
    let serve = |oidc: Option<Arc<Providers>>| {
        let identity = w.identity.clone();
        let config = WebConfig {
            addr: ([127, 0, 0, 1], 0).into(),
            allow_network: false,
            origins: Vec::new(),
            tls: crate::tls::server_config(w.pki.chain.clone(), key(&w.pki)).unwrap(),
            owner_rights: vec![Right::View],
            signed_in: Some(SignedIn {
                sessions: w.identity.sessions(),
                review: Arc::new(|| {}),
                names: Arc::new(move |id: &str| identity.person_name(id)),
                rights: vec![Right::View, Right::Run],
                passkeys: None,
                oidc,
            }),
            limits: Limits::default(),
        };
        let backend = Backend::new(BackendConfig {
            folder: Some(folder.path().canonicalize().unwrap()),
            ..BackendConfig::default()
        });
        listen(config, backend).unwrap()
    };
    // The listener has a runtime of its own, so it starts and ends outside of this one.
    let running = serve(Some(w.providers.clone()));
    let without = serve(None);
    rt.block_on(async {
        let port = running.addr().port();
        let origin = format!("Origin: https://localhost:{port}\r\n");
        let json_of = |answer: &str| -> Value {
            serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
        };

        let status = send(&w, port, "POST", STATUS, &origin, "{}").await;
        let expected = json!({"providers": ["corp"], "signed_in": false});
        assert_eq!(json_of(&status), expected);
        let body = r#"{"provider": "corp"}"#;
        let foreign = "Origin: https://evil.test\r\n";
        let refused = send(&w, port, "POST", START, foreign, body).await;
        assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");

        let started = send(&w, port, "POST", START, &origin, body).await;
        assert!(started.starts_with("HTTP/1.1 200"), "{started}");
        let url = json_of(&started)["url"].as_str().unwrap().to_owned();
        let params = parse_query(url.split_once('?').unwrap().1).unwrap();
        let get = |k: &str| params.iter().find(|(n, _)| n == k).unwrap().1.clone();
        let set_cookies = |answer: &str| -> Vec<String> {
            let head = answer.split("\r\n\r\n").next().unwrap();
            let lines = head.lines().filter_map(|l| l.strip_prefix("Set-Cookie: "));
            lines
                .map(|l| l.split(';').next().unwrap().to_owned())
                .collect()
        };
        let binding = format!("Cookie: {}\r\n", set_cookies(&started)[0]);
        w.token(signer.token(&w.issuer, "42", &get("nonce"), crate::server::unix_now()));
        let path = format!("{CALLBACK}?code=c&state={}", get("state"));
        let done = send(&w, port, "GET", &path, &binding, "").await;
        assert!(done.starts_with("HTTP/1.1 303"), "{done}");
        assert!(done.contains("\r\nLocation: /\r\n"), "{done}");
        let cookies = set_cookies(&done);
        assert!(cookies[0].starts_with("__Host-ferris-sid="), "{cookies:?}");
        assert_eq!(cookies[1], "__Host-ferris-oidc=");

        let session = format!("{origin}Cookie: {}\r\n", cookies[0]);
        let status = send(&w, port, "POST", STATUS, &session, "{}").await;
        assert_eq!(json_of(&status)["signed_in"], true);
        let ticket = send(&w, port, "POST", "/ticket", &session, "{}").await;
        assert_eq!(json_of(&ticket)["as"], "person");

        let again = send(&w, port, "GET", &path, &binding, "").await;
        assert!(again.starts_with("HTTP/1.1 401"), "{again}");
        assert_eq!(set_cookies(&again), ["__Host-ferris-oidc="]);
        // Both refusals have their reason in the audit log, and none of what was sent.
        let records = w.records.lock().unwrap().join("\n");
        let refused: Vec<&str> = records
            .lines()
            .filter(|r| r.starts_with("system signin.oidc") && r.contains(" refused"))
            .collect();
        assert_eq!(refused.len(), 2, "{records}");
        assert!(refused[0].contains("another origin"), "{records}");
        assert!(!records.contains(&get("state")), "{records}");

        let port = without.addr().port();
        let origin = format!("Origin: https://localhost:{port}\r\n");
        for (method, path) in [("POST", START), ("GET", path.as_str())] {
            let answer = send(
                &w,
                port,
                method,
                path,
                &origin,
                if method == "POST" { body } else { "" },
            )
            .await;
            assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        }
    });
}
