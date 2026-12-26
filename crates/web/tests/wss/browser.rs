//! The web client in a real Chromium, driven over DevTools, with DevTools' virtual authenticator as
//! the passkey. Run by hand or by an agent, since a test host may have no browser:
//! `cargo test -p ferris-idea-web --test wss -- --ignored real_browser`
//! (`FERRIS_IDEA_TEST_CHROMIUM` names another browser than the installed one).

use std::process::{Child, Command, Stdio};

use ferris_idea_identity::passkeys::Desk;
use ferris_idea_identity::people::People;
use ferris_idea_identity::service::Identity;
use ferris_idea_identity::sessions::Sessions;
use ferris_idea_identity::webauthn::RelyingParty;
use ferris_idea_identity::{KeyRing, MemoryProvider};
use ferris_idea_web::passkey::Passkeys;
use ferris_idea_web::signed_in::SignedIn;
use futures_util::{SinkExt, StreamExt};
use rcgen::PublicKeyData;
use serde_json::Value;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

use super::*;
use dex::Dex;

#[path = "dex.rs"]
mod dex;
#[path = "sharing.rs"]
mod sharing;
#[path = "two_people.rs"]
mod two_people;
#[path = "workspace.rs"]
mod workspace;

const PATHS: [&str; 5] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/google-chrome",
];

/// One page of a headless browser with its own throwaway profile.
struct Browser {
    child: Child,
    rt: tokio::runtime::Runtime,
    ws: WebSocketStream<TcpStream>,
    session: Option<String>,
    calls: u64,
    _profile: tempfile::TempDir,
}

impl Drop for Browser {
    fn drop(&mut self) {
        // Asked to close, it ends its helper processes; killed, it leaves them behind.
        let close = json!({"id": 0, "method": "Browser.close"}).to_string();
        let _ = self.rt.block_on(self.ws.send(Message::text(close)));
        let asked = Instant::now();
        while asked.elapsed() < Duration::from_secs(5) && matches!(self.child.try_wait(), Ok(None))
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Browser {
    /// A browser that accepts the certificate of `f`, and only this one, beside the public ones.
    fn start(f: &Fixture) -> Self {
        let named = std::env::var_os("FERRIS_IDEA_TEST_CHROMIUM").map(PathBuf::from);
        let installed = || PATHS.iter().map(PathBuf::from).find(|p| p.exists());
        let program = named.or_else(installed).expect("no Chromium found");
        let key = KeyPair::from_pem(&std::fs::read_to_string(&f.key).unwrap()).unwrap();
        let spki = ring::digest::digest(&ring::digest::SHA256, &key.subject_public_key_info());
        let spki = b64(spki.as_ref()).replace('-', "+").replace('_', "/");
        let profile = tempfile::tempdir().unwrap();
        let child = Command::new(program)
            .args(["--headless=new", "--remote-debugging-port=0"])
            .args(["--no-first-run", "--no-default-browser-check"])
            .args(["--disable-background-networking", "--disable-sync"])
            .args(["--use-mock-keychain", "--password-store=basic"])
            .arg(format!("--ignore-certificate-errors-spki-list={spki}="))
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .args(
                std::env::var("FERRIS_IDEA_TEST_RESOLVE")
                    .map(|r| format!("--host-resolver-rules={r}")),
            )
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let file = profile.path().join("DevToolsActivePort");
        let started = Instant::now();
        let (port, path) = loop {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            if let Some((port, path)) = text.split_once('\n') {
                break (port.parse::<u16>().unwrap(), path.trim().to_owned());
            }
            assert!(started.elapsed() < Duration::from_secs(60), "no DevTools");
            std::thread::sleep(Duration::from_millis(50));
        };
        let rt = rt();
        let ws = rt.block_on(async {
            let tcp = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let url = format!("ws://127.0.0.1:{port}{path}");
            let request = url.into_client_request().unwrap();
            tokio_tungstenite::client_async(request, tcp)
                .await
                .unwrap()
                .0
        });
        let mut browser = Self {
            child,
            rt,
            ws,
            session: None,
            calls: 0,
            _profile: profile,
        };
        let page = browser.call("Target.createTarget", json!({"url": "about:blank"}));
        let to = json!({"targetId": page["targetId"], "flatten": true});
        let attached = browser.call("Target.attachToTarget", to);
        browser.session = Some(attached["sessionId"].as_str().unwrap().to_owned());
        // A passkey needs a page that has the focus.
        browser.call("Page.bringToFront", json!({}));
        browser.call(
            "Emulation.setFocusEmulationEnabled",
            json!({"enabled": true}),
        );
        browser
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        self.calls += 1;
        let id = self.calls;
        let mut message = json!({"id": id, "method": method, "params": params});
        if let Some(session) = &self.session {
            message["sessionId"] = json!(session);
        }
        let ws = &mut self.ws;
        let answer = self.rt.block_on(async {
            ws.send(Message::text(message.to_string())).await.unwrap();
            let answer = async {
                loop {
                    let Message::Text(text) = ws.next().await.unwrap().unwrap() else {
                        continue;
                    };
                    let v: Value = serde_json::from_str(&text).unwrap();
                    if v["id"] == id {
                        return v;
                    }
                }
            };
            let limit = Duration::from_secs(30);
            tokio::time::timeout(limit, answer).await.unwrap()
        });
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer["result"].clone()
    }

    fn eval(&mut self, script: &str) -> Value {
        let params = json!({"expression": script, "awaitPromise": true, "returnByValue": true});
        let got = self.call("Runtime.evaluate", params);
        assert!(got.get("exceptionDetails").is_none(), "{script}: {got}");
        got["result"]["value"].clone()
    }

    /// Waits until `script` is true and answers how long that took.
    fn until(&mut self, script: &str, limit: Duration) -> Duration {
        let started = Instant::now();
        while self.eval(script) != json!(true) {
            let page = "document.body ? document.body.innerText : location.href";
            assert!(started.elapsed() < limit, "{script}: {}", self.eval(page));
            std::thread::sleep(Duration::from_millis(50));
        }
        started.elapsed()
    }

    /// A person's click on the element `id`: an input event the page may trust.
    fn click(&mut self, id: &str) {
        self.click_on(&format!("document.getElementById({id:?})"));
    }

    /// A click in the middle of the element that `script` finds. The page is left as it is: an `id` given
    /// for the click would take away the one by which the page itself finds the element.
    fn click_on(&mut self, script: &str) {
        let at = self.eval(&format!(
            "(() => {{ const e = {script}; \
             e.scrollIntoView({{ block: 'center' }}); const r = e.getBoundingClientRect(); \
             const at = [r.x + r.width / 2, r.y + r.height / 2]; \
             if (!e.contains(document.elementFromPoint(...at))) throw new Error('covered'); \
             return at; }})()"
        ));
        for kind in ["mousePressed", "mouseReleased"] {
            let mouse = json!({"type": kind, "x": at[0], "y": at[1], "button": "left",
                "clickCount": 1});
            self.call("Input.dispatchMouseEvent", mouse);
        }
    }

    fn fill(&mut self, id: &str, text: &str) {
        self.click(id);
        self.call("Input.insertText", json!({"text": text}));
    }
}

const SIGNED_IN: &str = "!document.getElementById('ide').hidden && document.getElementById('tree').innerText.includes('a.txt')";
const SIGNED_OUT: &str = "document.getElementById('ide').hidden && \
     !document.getElementById('signin').hidden && !document.getElementById('tree').innerText";

/// `SPEC-0383` AK-8 and `SPEC-0385` AK-10, AK-32, AK-37, AK-38 in a real browser: a person registers
/// a passkey with their code, signs in with it and sees the project; input keeps the page signed
/// in past the idle limit and its own traffic does not; a passkey removed by another process ends
/// the open page within a second; what is left in the browser opens nothing.
#[test]
#[ignore = "needs an installed Chromium"]
fn a_passkey_in_a_real_browser() {
    // Longer than the ten seconds between two words of the page about input.
    const IDLE: u64 = 12;
    const SOON: Duration = Duration::from_secs(15);
    let f = fixture();
    let dir = f.state.join("identity");
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let store = || People::load(&dir, keys.clone()).unwrap();
    let ada = store().add("Ada", false, now()).unwrap();
    let code = store().create_enrolment(&ada, now()).unwrap().to_string();

    // The origin, with its port, has to be known before the listener is.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = free.local_addr().unwrap();
    drop(free);
    let sessions = Arc::new(Sessions::with_idle(IDLE));
    let rp = RelyingParty::new("localhost", addr.port());
    let desk = Desk::new(rp, &dir, keys.clone(), Arc::clone(&sessions));
    let identity = Identity::new(&dir, keys.clone(), Arc::clone(&sessions));
    let signed_in = SignedIn {
        sessions: Arc::clone(&sessions),
        review: Arc::new(move || identity.review_sessions()),
        names: Arc::new(|_: &str| Some("Ada".to_owned())),
        rights: vec![Right::View, Right::Edit],
        passkeys: Some(Passkeys {
            desk: Arc::new(desk),
            audit: Arc::new(|_: &str, _: &str, _: &str, _: &str, _: &str| true),
        }),
        oidc: None,
    };
    let config = WebConfig {
        addr,
        allow_network: false,
        origins: Vec::new(),
        tls: load_server_config(&f.cert, &f.key).unwrap(),
        owner_rights: vec![Right::View],
        signed_in: Some(signed_in),
        limits: Limits::default(),
    };
    let running = listen(config, backend_for(&f)).unwrap();

    let mut page = Browser::start(&f);
    page.call("WebAuthn.enable", json!({}));
    let authenticator = json!({"protocol": "ctap2", "transport": "internal",
        "hasResidentKey": true, "hasUserVerification": true, "isUserVerified": true,
        "automaticPresenceSimulation": true});
    let options = json!({"options": authenticator});
    page.call("WebAuthn.addVirtualAuthenticator", options);
    page.call("Page.navigate", json!({"url": origin_of(&running)}));
    page.until("Boolean(document.getElementById('enrol'))", SOON);
    page.until("document.readyState === 'complete'", SOON);
    page.fill("enrolment", &code);
    page.fill("passkey-name", "Test key");
    page.eval("document.querySelector('#enrol button').id = 'register'");
    page.click("register");
    let said = "document.getElementById('signin-error').textContent";
    page.until(&format!("{said}.startsWith('Passkey registered')"), SOON);
    assert_eq!(page.eval("document.getElementById('enrolment').value"), "");
    let kept = store().get(&ada).unwrap().passkeys.clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].name, "Test key");

    page.click("passkey-signin");
    page.until(SIGNED_IN, SOON);
    assert_eq!(
        page.eval("document.cookie"),
        "",
        "no script sees the cookie"
    );
    // Input keeps it: well past the idle limit, with a key every second.
    page.click("doc");
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(IDLE + 8) {
        let key = json!({"type": "keyDown", "key": "Shift", "code": "ShiftLeft"});
        page.call("Input.dispatchKeyEvent", key);
        assert_eq!(page.eval(SIGNED_IN), true, "{:?}", since.elapsed());
        std::thread::sleep(Duration::from_secs(1));
    }
    // Nobody there: the page goes on by itself and is signed out all the same.
    page.until(SIGNED_OUT, Duration::from_secs(IDLE + 2));

    page.click("passkey-signin");
    page.until(SIGNED_IN, SOON);
    let mut credential = Vec::new();
    for pair in kept[0].id.as_bytes().chunks(2) {
        let pair = std::str::from_utf8(pair).unwrap();
        credential.push(u8::from_str_radix(pair, 16).unwrap());
    }
    store().remove_passkey(&ada, &credential, now()).unwrap();
    let took = page.until(SIGNED_OUT, Duration::from_secs(5));
    assert!(took < Duration::from_secs(1), "{took:?}");
    page.click("passkey-signin");
    page.until(&format!("{said}.startsWith('Not signed in')"), SOON);
    assert_eq!(page.eval(SIGNED_OUT), true);
}

fn free_port() -> u16 {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().port()
}

/// A throwaway password or client secret of one run.
fn throwaway() -> String {
    let random = ring::rand::generate::<[u8; 24]>(&ring::rand::SystemRandom::new());
    b64(&random.unwrap().expose())
}

/// `SPEC-0385` AK-35, AK-36 and `SPEC-0383` AK-9 against a real provider in a real browser: the page
/// offers the provider, its own sign-in page takes the password, the callback leads back into the
/// project; signed out, someone the rules do not admit is refused although the provider knows them.
#[test]
#[ignore = "needs an installed Chromium and a container engine; pulls the Dex image"]
fn a_real_provider_in_a_real_browser() {
    use ferris_idea_identity::oidc::{ClientAuth, ProviderConfig};
    use ferris_idea_identity::people::Rule;
    use ferris_idea_web::oidc::{CALLBACK, Providers, Settings};
    use rustls::pki_types::{CertificateDer, pem::PemObject};
    const SOON: Duration = Duration::from_secs(20);
    let f = fixture();
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_file(&f.ca).unwrap())
        .unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], free_port()));
    let origin = format!("https://localhost:{}", addr.port());
    let port = free_port();
    let (password, secret) = (throwaway(), throwaway());
    let dex = Dex::start(
        (&f.cert, &f.key),
        port,
        &format!("{origin}{CALLBACK}"),
        &password,
        &secret,
    );

    let records = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = Arc::clone(&records);
    let audit: ferris_idea_web::passkey::Audit = Arc::new(
        move |who: &str, action: &str, target: &str, outcome: &str, _: &str| {
            let line = format!("{who} {action} {target} {outcome}");
            kept.lock().unwrap().push(line);
            true
        },
    );
    // Both providers are the same Dex; only the first one's rules admit its user.
    let settings = |id: &str, domain: &str| Settings {
        config: ProviderConfig::new(
            id,
            &format!("https://localhost:{port}/dex"),
            "ide",
            ClientAuth::SecretBasic {
                item: "file:/client".into(),
            },
        ),
        rules: vec![Rule::EmailDomains {
            domains: vec![domain.to_owned()],
            tenant: None,
        }],
    };
    let sessions = Arc::new(Sessions::default());
    let state = f.state.join("identity");
    let identity = Arc::new(Identity::new(&state, keys, Arc::clone(&sessions)));
    let client_secret = secret.clone();
    let providers = Providers::new(
        Arc::clone(&identity),
        audit.clone(),
        Arc::new(move |_: &str| Ok(zeroize::Zeroizing::new(client_secret.clone()))),
        &origin,
        vec![
            settings("dex", "kilgore.trout"),
            settings("strict", "example.test"),
        ],
        &roots,
    )
    .unwrap();
    let (review, names) = (Arc::clone(&identity), Arc::clone(&identity));
    let signed_in = SignedIn {
        sessions: Arc::clone(&sessions),
        review: Arc::new(move || review.review_sessions()),
        names: Arc::new(move |id: &str| names.person_name(id)),
        rights: vec![Right::View, Right::Run],
        passkeys: Some(Passkeys {
            desk: Arc::new(identity.desk(RelyingParty::new("localhost", addr.port()))),
            audit: audit.clone(),
        }),
        oidc: Some(Arc::new(providers)),
    };
    let config = WebConfig {
        addr,
        allow_network: false,
        origins: Vec::new(),
        tls: load_server_config(&f.cert, &f.key).unwrap(),
        owner_rights: vec![Right::View],
        signed_in: Some(signed_in),
        limits: Limits::default(),
    };
    let _running = listen(config, backend_for(&f)).unwrap();

    let started = Instant::now();
    while !dex.log().contains("listening on") {
        assert!(started.elapsed() < SOON, "{}", dex.log());
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut page = Browser::start(&f);
    page.call("Page.navigate", json!({"url": origin}));
    // The button of the provider `at`, then the provider's own page.
    let sign_in = |page: &mut Browser, at: usize| {
        page.until(
            "document.querySelectorAll('#providers button').length === 2",
            SOON,
        );
        page.eval(&format!(
            "document.querySelectorAll('#providers button')[{at}].id = 'provider'"
        ));
        page.click("provider");
        let form =
            format!("location.port === '{port}' && Boolean(document.getElementById('login'))");
        page.until(&form, SOON);
        page.fill("login", "user");
        page.fill("password", &password);
        page.click("submit-login");
    };
    sign_in(&mut page, 0);
    page.until(
        &format!(
            "location.port === '{}' && Boolean(document.getElementById('ide')) && {SIGNED_IN}",
            addr.port()
        ),
        SOON,
    );
    assert_eq!(page.eval("location.href"), json!(format!("{origin}/")));
    assert_eq!(
        page.eval("document.cookie"),
        "",
        "no script sees the cookie"
    );
    let people = identity.people().unwrap().people;
    assert_eq!(people.len(), 1, "the first sign-in made the person");
    let reloaded = "location.reload()";
    page.eval(reloaded);
    page.until(
        &format!("Boolean(document.getElementById('ide')) && {SIGNED_IN}"),
        SOON,
    );

    page.click("signout");
    page.until(SIGNED_OUT, Duration::from_secs(5));
    page.call("Page.navigate", json!({"url": origin}));
    sign_in(&mut page, 1);
    let refused =
        format!("location.pathname === '{CALLBACK}' && document.title === 'Not signed in'");
    page.until(&refused, SOON);
    assert_eq!(identity.people().unwrap().people.len(), 1);
    assert!(sessions.counts(now()).values().all(|n| *n == 0));

    let records = records.lock().unwrap().join("\n");
    assert_eq!(
        records.matches("signin.oidc provider dex ok").count(),
        1,
        "{records}"
    );
    assert!(
        records.contains("system signin.oidc provider `strict`"),
        "{records}"
    );
    for hidden in [&password, &secret] {
        assert!(!records.contains(hidden.as_str()), "a secret in the audit");
    }
}
